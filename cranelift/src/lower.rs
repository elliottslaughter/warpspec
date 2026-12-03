//! The translation of a model function to Cranelift IR
//!
//! Every call is inlined: the generated models mark their functions `#[inline(always)]` and
//! none recurses, so a reference parameter becomes an alias of the caller's place rather than
//! a pointer. A local lives in Cranelift variables, one per scalar leaf, which
//! cranelift-frontend's SSA construction keeps in registers. Only a local written through an
//! index not known at compile time, or read through one over a large array (here or in a
//! callee that takes it by reference), lives in a stack slot instead; a small array read
//! through such an index picks the element with selects. An aggregate constant folds where its
//! indices are constants and is read from read-only data elsewhere
//!
//! Integer operations keep Rust's release semantics: Cranelift's arithmetic wraps and its
//! shifts mask the amount to the width as Rust's do, division traps where Rust panics, and
//! 128-bit division calls a Rust helper. A bool is an `i8` holding 0 or 1. Control flow maps
//! one to one onto blocks; after a jump the translation continues in a fresh unreachable block,
//! which Cranelift drops, so an expression may diverge part way

use std::collections::{HashMap, HashSet};

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    self, AbiParam, InstBuilder, MemFlagsData, Signature, StackSlotData, StackSlotKind, TrapCode,
    Type, Value, types,
};
use cranelift_frontend::{FunctionBuilder, Switch, Variable};
use cranelift_jit::JITModule;
use cranelift_module::{DataId, Module as _};
use warpspec_lir::ir::{
    Arg, BinOp, Block as LBlock, Const, ConstVal, Expr, ExprKind, Func, HostFn, Int, Intrinsic,
    Local, Module, Pass, Place, SinkCall, Stmt, Ty, UnOp,
};

use crate::sink_layout;

type R<T> = Result<T, String>;

/// Elements times leaves up to which an array read through an unknown index stays in variables
/// and is picked with selects
const PICK_LIMIT: u64 = 16;

/// The trap for code Rust would have rejected or that cannot run
fn unreachable_trap() -> TrapCode {
    TrapCode::user(1).expect("a user trap code")
}

pub(crate) fn int_type(i: Int) -> Type {
    match i.bits() {
        8 => types::I8,
        16 => types::I16,
        32 => types::I32,
        64 => types::I64,
        _ => types::I128,
    }
}

/// The Cranelift type of a scalar: a bool is an `i8` holding 0 or 1
pub(crate) fn scalar_type(t: &Ty) -> Option<Type> {
    match t {
        Ty::Bool => Some(types::I8),
        Ty::Int(i) => Some(int_type(*i)),
        _ => None,
    }
}

/// Size and alignment in memory, laid out as C lays out the same structs and arrays
pub(crate) fn size_align(t: &Ty) -> R<(u32, u32)> {
    let fit = |n: u64| -> R<u32> {
        u32::try_from(n)
            .ok()
            .filter(|&n| n <= i32::MAX as u32)
            .ok_or_else(|| format!("a value of {n} bytes"))
    };
    Ok(match t {
        Ty::Bool => (1, 1),
        Ty::Int(i) => (i.bits() / 8, i.bits() / 8),
        Ty::Unit => (0, 1),
        Ty::Array(e, n) => {
            let (s, a) = size_align(e)?;
            (fit(u64::from(s) * n)?, a)
        }
        Ty::Tuple(ts) => {
            let (mut off, mut al) = (0u64, 1u32);
            for t in ts {
                let (s, a) = size_align(t)?;
                off = off.next_multiple_of(u64::from(a)) + u64::from(s);
                al = al.max(a);
            }
            (fit(off.next_multiple_of(u64::from(al)))?, al)
        }
    })
}

/// The offset of field `j` of a tuple of `ts`
pub(crate) fn field_offset(ts: &[Ty], j: usize) -> R<u32> {
    let mut off = 0u32;
    for (k, t) in ts.iter().enumerate() {
        let (s, a) = size_align(t)?;
        off = off.next_multiple_of(a);
        if k == j {
            return Ok(off);
        }
        off += s;
    }
    Err(format!("field {j} of a {}-tuple", ts.len()))
}

/// Scalar leaves in a value of type `t`
fn leaf_count(t: &Ty) -> u64 {
    match t {
        Ty::Bool | Ty::Int(_) => 1,
        Ty::Unit => 0,
        Ty::Array(e, n) => leaf_count(e).saturating_mul(*n),
        Ty::Tuple(ts) => ts.iter().map(leaf_count).sum(),
    }
}

/// Each scalar leaf's integer type, in memory order; `None` for a bool
fn leaf_ints(t: &Ty, out: &mut Vec<Option<Int>>) {
    match t {
        Ty::Bool => out.push(None),
        Ty::Int(i) => out.push(Some(*i)),
        Ty::Unit => {}
        Ty::Array(e, n) => {
            for _ in 0..*n {
                leaf_ints(e, out);
            }
        }
        Ty::Tuple(ts) => ts.iter().for_each(|t| leaf_ints(t, out)),
    }
}

/// What every function's translation shares: the model, its constants' data and where each
/// local lives
pub(crate) struct ModuleCx<'m> {
    funcs: HashMap<&'m str, &'m Func>,
    consts: HashMap<&'m str, &'m Const>,
    data: HashMap<String, DataId>,
    /// Per function, per local: whether it lives in a stack slot
    mem: HashMap<&'m str, Vec<bool>>,
    /// Words per state, the width of every emitted state
    words: usize,
    /// The checker's runtime, for a model that calls it
    runtime: Option<crate::Runtime>,
}

impl<'m> ModuleCx<'m> {
    /// Errors are (item, reason)
    pub(crate) fn new(
        m: &'m Module,
        data: HashMap<String, DataId>,
        runtime: Option<crate::Runtime>,
    ) -> Result<Self, (String, String)> {
        let funcs: HashMap<&str, &Func> = m.funcs.iter().map(|f| (f.name.as_str(), f)).collect();
        let consts = m.consts.iter().map(|c| (c.name.as_str(), c)).collect();
        for f in &m.funcs {
            for p in &f.params {
                if f.locals.get(p.local.0 as usize).is_none() {
                    return Err((
                        f.name.clone(),
                        format!("parameter local {} undeclared", p.local.0),
                    ));
                }
            }
        }
        let mem = analyze(m, &funcs);
        Ok(ModuleCx {
            funcs,
            consts,
            data,
            mem,
            words: usize::try_from(m.meta.words)
                .map_err(|_| ("module".to_string(), "too many words per state".to_string()))?,
            runtime,
        })
    }
}

/// Finds the locals that must live in memory, through calls to a fixed point: a local is in
/// memory when a place rooted at it has an index not known at compile time, or an expression
/// reads it through one over an array too large to pick from with selects, or it is passed by
/// reference to a parameter that is in memory
fn analyze<'m>(m: &'m Module, funcs: &HashMap<&'m str, &'m Func>) -> HashMap<&'m str, Vec<bool>> {
    let mut mem: HashMap<&str, Vec<bool>> = m
        .funcs
        .iter()
        .map(|f| (f.name.as_str(), vec![false; f.locals.len()]))
        .collect();
    loop {
        let mut changed = false;
        for f in &m.funcs {
            let cur = mem[f.name.as_str()].clone();
            let mut a = Analysis {
                all: &mem,
                funcs,
                f,
                alias: (0..f.locals.len()).collect(),
                cur,
            };
            a.block(&f.body);
            if a.cur != mem[f.name.as_str()] {
                let cur = a.cur;
                mem.insert(f.name.as_str(), cur);
                changed = true;
            }
        }
        if !changed {
            return mem;
        }
    }
}

struct Analysis<'a, 'm> {
    all: &'a HashMap<&'m str, Vec<bool>>,
    funcs: &'a HashMap<&'m str, &'m Func>,
    f: &'m Func,
    /// The local each reference local names, itself for the rest
    alias: Vec<usize>,
    cur: Vec<bool>,
}

fn is_const_index(e: &Expr) -> bool {
    matches!(e.kind, ExprKind::Int(_))
}

impl Analysis<'_, '_> {
    fn root(&self, l: Local) -> usize {
        let mut x = l.0 as usize;
        while let Some(&a) = self.alias.get(x) {
            if a == x {
                break;
            }
            x = a;
        }
        x
    }

    fn mark(&mut self, l: Local) {
        let r = self.root(l);
        if let Some(c) = self.cur.get_mut(r) {
            *c = true;
        }
    }

    /// The place's root local, marked when an index on the way is not a constant
    fn place(&mut self, p: &Place) -> Local {
        let (root, dynamic) = self.place_root(p);
        if dynamic {
            self.mark(root);
        }
        root
    }

    fn place_root(&mut self, p: &Place) -> (Local, bool) {
        match p {
            Place::Local(l) => (*l, false),
            Place::Index(b, i) => {
                self.expr(i);
                let (r, d) = self.place_root(b);
                (r, d || !is_const_index(i))
            }
            Place::Field(b, _) => self.place_root(b),
        }
    }

    /// The root local of a place-like expression, and whether it reads through an unknown
    /// index over a large array
    fn expr_root(e: &Expr) -> Option<(Local, bool)> {
        match &e.kind {
            ExprKind::Local(l) => Some((*l, false)),
            ExprKind::Index(a, i) => {
                let (r, d) = Self::expr_root(a)?;
                let big = !is_const_index(i) && leaf_count(&a.ty) > PICK_LIMIT;
                Some((r, d || big))
            }
            ExprKind::Field(b, _) => Self::expr_root(b),
            _ => None,
        }
    }

    fn block(&mut self, b: &LBlock) {
        b.stmts.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { init, .. } => self.expr(init),
            Stmt::LetRef { local, place, .. } => {
                let r = self.place(place);
                let root = self.root(r);
                if let Some(a) = self.alias.get_mut(local.0 as usize) {
                    *a = root;
                }
            }
            Stmt::Assign { place, value } => {
                self.expr(value);
                self.place(place);
            }
            Stmt::Expr(e) => self.expr(e),
            Stmt::If { cond, then, els } => {
                self.expr(cond);
                self.block(then);
                if let Some(e) = els {
                    self.block(e);
                }
            }
            Stmt::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::Loop { body } | Stmt::Labeled { body, .. } | Stmt::Block(body) => {
                self.block(body)
            }
            Stmt::Break | Stmt::Continue => {}
            Stmt::Return(v) | Stmt::Exit { value: v, .. } => {
                if let Some(v) = v {
                    self.expr(v);
                }
            }
            Stmt::Switch { scrutinee, arms } => {
                self.expr(scrutinee);
                arms.iter().for_each(|a| self.block(&a.body));
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::Local(_) | ExprKind::Const(_) => {}
            ExprKind::Index(a, i) => {
                if let Some((r, true)) = Self::expr_root(e) {
                    self.mark(r);
                }
                self.expr(a);
                self.expr(i);
            }
            ExprKind::Field(b, _) => self.expr(b),
            ExprKind::Unary(_, x) | ExprKind::Cast(x) | ExprKind::Fill(x) => self.expr(x),
            ExprKind::Binary(_, l, r) => {
                self.expr(l);
                self.expr(r);
            }
            ExprKind::Intrinsic(_, xs)
            | ExprKind::Array(xs)
            | ExprKind::Tuple(xs)
            | ExprKind::Host(_, xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Select(c, a, b) => {
                self.expr(c);
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Sink(SinkCall::Emit(x)) => self.expr(x),
            ExprKind::Sink(_) => {}
            ExprKind::Block { body, .. } => self.block(body),
            ExprKind::Call { func, args, .. } => {
                let callee = self.funcs.get(func.as_str()).copied();
                for (k, a) in args.iter().enumerate() {
                    match a {
                        Arg::Value(x) => self.expr(x),
                        Arg::Place(p) => {
                            let r = self.place(p);
                            let param_mem = callee.and_then(|c| {
                                let p = c.params.get(k)?;
                                let m = self.all.get(c.name.as_str())?;
                                Some(p.pass != Pass::Value && m[p.local.0 as usize])
                            });
                            if param_mem == Some(true) {
                                self.mark(r);
                            }
                        }
                    }
                }
            }
        }
        let _ = self.f;
    }
}

/// A value: a scalar, an aggregate's parts, or nothing
#[derive(Clone, Debug)]
enum Val {
    S(Value),
    Agg(Vec<Val>),
    Unit,
}

impl Val {
    fn s(&self) -> R<Value> {
        match self {
            Val::S(v) => Ok(*v),
            _ => Err("an aggregate where a scalar is expected".into()),
        }
    }

    fn parts(&self) -> R<&[Val]> {
        match self {
            Val::Agg(p) => Ok(p),
            _ => Err("a scalar where an aggregate is expected".into()),
        }
    }

    fn leaves(&self, out: &mut Vec<Value>) {
        match self {
            Val::S(v) => out.push(*v),
            Val::Agg(p) => p.iter().for_each(|v| v.leaves(out)),
            Val::Unit => {}
        }
    }
}

/// A local's variables, one per scalar leaf
#[derive(Clone, Debug)]
enum Vars {
    Leaf(Variable),
    Node(Vec<Vars>),
    Unit,
}

#[derive(Clone, Copy, Debug)]
enum Base {
    Slot(ir::StackSlot),
    Ptr(Value),
}

/// A place in memory: base, a byte offset known only at run time, and a constant one
#[derive(Clone, Copy, Debug)]
struct Mem {
    base: Base,
    dynoff: Option<Value>,
    off: i32,
    flags: MemFlagsData,
}

impl Mem {
    fn at(self, off: u64) -> R<Mem> {
        let off = i64::from(self.off) + i64::try_from(off).map_err(|_| "offset overflow")?;
        Ok(Mem {
            off: i32::try_from(off).map_err(|_| "a place beyond 2 GiB")?,
            ..self
        })
    }
}

/// Where a local or a place is
#[derive(Clone, Debug)]
enum Loc {
    Vars(Vars),
    Mem(Mem),
}

/// What a place-like expression reads
#[derive(Clone, Debug)]
enum Src<'m> {
    Loc(Loc),
    /// Part of a constant, `off` bytes into it
    Const {
        name: &'m str,
        val: &'m ConstVal,
        off: u64,
    },
    /// A value already computed
    Val(Val),
}

/// One function being translated, the exported one or one inlined into it
struct Frame<'m> {
    f: &'m Func,
    mem: &'m [bool],
    locals: Vec<Option<Loc>>,
    /// Per local, whether it names a place behind a shared reference, which nothing may write
    shared: Vec<bool>,
    labels: HashMap<u32, (ir::Block, Option<Vars>)>,
    /// (continue, break) of each enclosing loop
    loops: Vec<(ir::Block, ir::Block)>,
    ret: ir::Block,
    ret_vars: Option<Vars>,
}

struct Tr<'a, 'b> {
    cx: &'a ModuleCx<'a>,
    module: &'a mut JITModule,
    b: FunctionBuilder<'b>,
    frames: Vec<Frame<'a>>,
    /// Whether the current block is reachable; when not, it is a fresh unreachable block
    live: bool,
    /// Instructions when the current unreachable block was opened
    dead_mark: usize,
    /// Blocks some branch targets
    reached: HashSet<ir::Block>,
    sink: Option<Value>,
    gvs: HashMap<String, ir::GlobalValue>,
    grow_sig: Option<ir::SigRef>,
    i128_sig: Option<ir::SigRef>,
}

/// Translates `f`, which `b` builds, every call inlined
pub(crate) fn translate<'a>(
    cx: &'a ModuleCx<'a>,
    module: &'a mut JITModule,
    b: FunctionBuilder<'_>,
    f: &'a Func,
) -> R<()> {
    let config = module.isa().frontend_config();
    let mut t = Tr {
        cx,
        module,
        b,
        frames: Vec::new(),
        live: true,
        dead_mark: 0,
        reached: HashSet::new(),
        sink: None,
        gvs: HashMap::new(),
        grow_sig: None,
        i128_sig: None,
    };
    t.entry(f)?;
    t.b.seal_all_blocks();
    t.b.finalize(config);
    Ok(())
}

impl<'a> Tr<'a, '_> {
    fn entry(&mut self, f: &'a Func) -> R<()> {
        let entry = self.b.create_block();
        self.b.append_block_params_for_function_params(entry);
        self.b.switch_to_block(entry);
        self.b.seal_block(entry);
        let params = self.b.block_params(entry).to_vec();
        let ret = self.b.create_block();
        let ret_vars = self.declare_ret(&f.ret)?;
        self.push_frame(f, ret, ret_vars.clone())?;
        for (p, &v) in f.params.iter().zip(&params) {
            let ty = &f.locals[p.local.0 as usize].ty;
            let loc = match p.pass {
                Pass::Value => {
                    let loc = self.new_local(p.local, ty)?;
                    self.write(&loc, ty, Val::S(v))?;
                    loc
                }
                Pass::Ref | Pass::RefMut => {
                    // Read in place through plain loads, neither copied into variables at
                    // entry nor marked readonly or movable: either would let the egraph hoist
                    // every switch arm's work on the state out of the successor loop,
                    // computing all of it for every state. Alias analysis still merges
                    // repeated loads of a word between the sink's stores
                    let flags = MemFlagsData::trusted();
                    Loc::Mem(Mem {
                        base: Base::Ptr(v),
                        dynoff: None,
                        off: 0,
                        flags,
                    })
                }
            };
            self.frame_mut().locals[p.local.0 as usize] = Some(loc);
        }
        if f.sink {
            self.sink = Some(params[f.params.len()]);
        }
        self.block(&f.body)?;
        self.fall_off(f)?;
        self.frames.pop();
        self.open_if_reached(ret);
        if self.live {
            match &ret_vars {
                Some(v) => {
                    let val = self.read_vars(v);
                    let mut leaves = Vec::new();
                    val.leaves(&mut leaves);
                    self.b.ins().return_(&leaves);
                }
                None => {
                    self.b.ins().return_(&[]);
                }
            }
            self.terminate();
        }
        Ok(())
    }

    fn push_frame(&mut self, f: &'a Func, ret: ir::Block, ret_vars: Option<Vars>) -> R<()> {
        let mem = self
            .cx
            .mem
            .get(f.name.as_str())
            .ok_or_else(|| format!("{}: not analyzed", f.name))?;
        self.frames.push(Frame {
            f,
            mem,
            locals: vec![None; f.locals.len()],
            shared: shared_params(f),
            labels: HashMap::new(),
            loops: Vec::new(),
            ret,
            ret_vars,
        });
        Ok(())
    }

    /// The end of a function's body: a unit function returns, any other cannot get there
    fn fall_off(&mut self, f: &Func) -> R<()> {
        if !self.live {
            return Ok(());
        }
        if f.ret == Ty::Unit {
            let ret = self.frame().ret;
            self.goto(ret);
        } else {
            self.trap();
        }
        Ok(())
    }

    fn frame(&self) -> &Frame<'a> {
        self.frames.last().expect("a frame")
    }

    fn frame_mut(&mut self) -> &mut Frame<'a> {
        self.frames.last_mut().expect("a frame")
    }

    /// Whether `p` lies behind a shared reference
    fn is_shared(&self, p: &Place) -> bool {
        self.frame().shared[place_root(p).0 as usize]
    }

    /// Refuses a write to `p`, or a mutable borrow of it, when it lies behind a shared
    /// reference: the caller's state is `&` and must come back unchanged
    fn writable(&self, p: &Place) -> R<()> {
        if self.is_shared(p) {
            let l = place_root(p);
            let name = &self.frame().f.locals[l.0 as usize].name;
            return Err(format!("a write through the shared reference {name}"));
        }
        Ok(())
    }

    fn declare_ret(&mut self, t: &Ty) -> R<Option<Vars>> {
        Ok(match t {
            Ty::Unit => None,
            t => Some(self.declare(t)?),
        })
    }

    // ---- blocks and reachability

    /// After a terminator: continue in a fresh block no branch reaches
    fn terminate(&mut self) {
        self.live = false;
        let d = self.b.create_block();
        self.b.switch_to_block(d);
        self.b.seal_block(d);
        self.dead_mark = self.b.func.dfg.num_insts();
    }

    /// Moves to `blk` from an unreachable block, filling that block if anything went in it
    fn switch_to(&mut self, blk: ir::Block) {
        debug_assert!(!self.live, "switch from a live block");
        if self.b.func.dfg.num_insts() != self.dead_mark {
            self.b.ins().trap(unreachable_trap());
        }
        self.b.switch_to_block(blk);
        self.live = true;
    }

    /// Opens `blk`, whose predecessors are all known
    fn open(&mut self, blk: ir::Block) {
        self.switch_to(blk);
        self.b.seal_block(blk);
    }

    fn open_if_reached(&mut self, blk: ir::Block) {
        if self.reached.contains(&blk) {
            self.open(blk);
        }
    }

    fn goto(&mut self, blk: ir::Block) {
        if self.live {
            self.b.ins().jump(blk, &[]);
            self.reached.insert(blk);
            self.terminate();
        }
    }

    fn branch(&mut self, c: Value, yes: ir::Block, no: ir::Block) {
        if self.live {
            self.b.ins().brif(c, yes, &[], no, &[]);
            self.reached.insert(yes);
            self.reached.insert(no);
            self.terminate();
        }
    }

    fn trap(&mut self) {
        if self.live {
            self.b.ins().trap(unreachable_trap());
            self.terminate();
        }
    }

    // ---- storage

    fn declare(&mut self, t: &Ty) -> R<Vars> {
        Ok(match t {
            Ty::Bool | Ty::Int(_) => Vars::Leaf(self.b.declare_var(scalar_type(t).unwrap())),
            Ty::Unit => Vars::Unit,
            Ty::Array(e, n) => {
                if leaf_count(t) > 1 << 16 {
                    return Err(format!("a local of {} scalars", leaf_count(t)));
                }
                Vars::Node((0..*n).map(|_| self.declare(e)).collect::<R<_>>()?)
            }
            Ty::Tuple(ts) => Vars::Node(ts.iter().map(|t| self.declare(t)).collect::<R<_>>()?),
        })
    }

    fn slot(&mut self, t: &Ty) -> R<Mem> {
        let (size, align) = size_align(t)?;
        let slot = self.b.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            size.max(1),
            align.trailing_zeros() as u8,
        ));
        Ok(Mem {
            base: Base::Slot(slot),
            dynoff: None,
            off: 0,
            flags: MemFlagsData::trusted(),
        })
    }

    /// The storage of local `l` of the current frame, made on its first declaration
    fn new_local(&mut self, l: Local, t: &Ty) -> R<Loc> {
        let i = l.0 as usize;
        if let Some(loc) = self.frame().locals.get(i).ok_or("an undeclared local")? {
            return Ok(loc.clone());
        }
        let in_mem = self.frame().mem[i] && scalar_type(t).is_none() && leaf_count(t) > 0;
        let loc = if in_mem {
            Loc::Mem(self.slot(t)?)
        } else {
            Loc::Vars(self.declare(t)?)
        };
        self.frame_mut().locals[i] = Some(loc.clone());
        Ok(loc)
    }

    fn local(&self, l: Local) -> R<Loc> {
        let f = self.frame();
        f.locals
            .get(l.0 as usize)
            .cloned()
            .flatten()
            .ok_or_else(|| format!("local {} used before its declaration", self.local_name(l)))
    }

    fn local_name(&self, l: Local) -> String {
        self.frame()
            .f
            .locals
            .get(l.0 as usize)
            .map_or_else(|| format!("#{}", l.0), |d| d.name.clone())
    }

    fn local_ty(&self, l: Local) -> R<&'a Ty> {
        let f: &'a Func = self.frame().f;
        f.locals
            .get(l.0 as usize)
            .map(|d| &d.ty)
            .ok_or_else(|| format!("unknown local {}", l.0))
    }

    fn read_vars(&mut self, v: &Vars) -> Val {
        match v {
            Vars::Leaf(x) => Val::S(self.b.use_var(*x)),
            Vars::Node(ch) => Val::Agg(ch.iter().map(|c| self.read_vars(c)).collect()),
            Vars::Unit => Val::Unit,
        }
    }

    fn write_vars(&mut self, v: &Vars, val: Val) -> R<()> {
        match (v, val) {
            (Vars::Leaf(x), Val::S(s)) => {
                self.b.def_var(*x, s);
                Ok(())
            }
            (Vars::Node(ch), Val::Agg(parts)) if ch.len() == parts.len() => {
                for (c, p) in ch.iter().zip(parts) {
                    self.write_vars(c, p)?;
                }
                Ok(())
            }
            (Vars::Unit, _) => Ok(()),
            _ => Err("a value that does not fit its place".into()),
        }
    }

    fn read(&mut self, loc: &Loc, t: &Ty) -> R<Val> {
        match loc {
            Loc::Vars(v) => Ok(self.read_vars(v)),
            Loc::Mem(m) => self.load(*m, t),
        }
    }

    fn write(&mut self, loc: &Loc, t: &Ty, v: Val) -> R<()> {
        match loc {
            Loc::Vars(vars) => self.write_vars(vars, v),
            Loc::Mem(m) => self.store(*m, t, v),
        }
    }

    fn addr(&mut self, m: &Mem) -> Value {
        let p = match m.base {
            Base::Slot(s) => self.b.ins().stack_addr(types::I64, s, 0),
            Base::Ptr(p) => p,
        };
        match m.dynoff {
            Some(d) => self.b.ins().iadd(p, d),
            None => p,
        }
    }

    fn load(&mut self, m: Mem, t: &Ty) -> R<Val> {
        Ok(match t {
            Ty::Bool | Ty::Int(_) => {
                let ty = scalar_type(t).unwrap();
                Val::S(match (m.base, m.dynoff) {
                    (Base::Slot(s), None) => self.b.ins().stack_load(types::I64, ty, s, m.off),
                    _ => {
                        let a = self.addr(&m);
                        self.b.ins().load(ty, m.flags, a, m.off)
                    }
                })
            }
            Ty::Unit => Val::Unit,
            Ty::Array(e, n) => {
                let (stride, _) = size_align(e)?;
                let mut parts = Vec::new();
                for k in 0..*n {
                    parts.push(self.load(m.at(u64::from(stride) * k)?, e)?);
                }
                Val::Agg(parts)
            }
            Ty::Tuple(ts) => {
                let mut parts = Vec::new();
                for (j, t) in ts.iter().enumerate() {
                    parts.push(self.load(m.at(u64::from(field_offset(ts, j)?))?, t)?);
                }
                Val::Agg(parts)
            }
        })
    }

    fn store(&mut self, m: Mem, t: &Ty, v: Val) -> R<()> {
        match (t, v) {
            (Ty::Bool | Ty::Int(_), Val::S(x)) => {
                match (m.base, m.dynoff) {
                    (Base::Slot(s), None) => {
                        self.b.ins().stack_store(types::I64, x, s, m.off);
                    }
                    _ => {
                        let a = self.addr(&m);
                        self.b.ins().store(m.flags, x, a, m.off);
                    }
                }
                Ok(())
            }
            (Ty::Unit, _) => Ok(()),
            (Ty::Array(e, n), Val::Agg(parts)) if parts.len() as u64 == *n => {
                let (stride, _) = size_align(e)?;
                for (k, p) in parts.into_iter().enumerate() {
                    self.store(m.at(u64::from(stride) * k as u64)?, e, p)?;
                }
                Ok(())
            }
            (Ty::Tuple(ts), Val::Agg(parts)) if parts.len() == ts.len() => {
                for (j, (t, p)) in ts.iter().zip(parts).enumerate() {
                    self.store(m.at(u64::from(field_offset(ts, j)?))?, t, p)?;
                }
                Ok(())
            }
            _ => Err(format!("a value that is not a {t:?}")),
        }
    }

    /// A constant's read-only data, `off` bytes in
    fn const_mem(&mut self, name: &str, off: u64) -> R<Mem> {
        let gv = match self.gvs.get(name) {
            Some(gv) => *gv,
            None => {
                let id = *self
                    .cx
                    .data
                    .get(name)
                    .ok_or_else(|| format!("constant {name} has no data"))?;
                let gv = self.module.declare_data_in_func(id, self.b.func);
                self.gvs.insert(name.to_string(), gv);
                gv
            }
        };
        let p = self.b.ins().symbol_value(types::I64, gv);
        Mem {
            base: Base::Ptr(p),
            dynoff: None,
            off: 0,
            // readonly, so repeated reads merge, but not movable: a read at a computed index
            // must stay behind the bounds check and any branch that guards it
            flags: MemFlagsData::trusted().with_readonly(true),
        }
        .at(off)
    }

    // ---- constants

    fn int_const(&mut self, i: Int, v: i128) -> Value {
        let bits = i.bits();
        if bits == 128 {
            let lo = self.b.ins().iconst(types::I64, v as u64 as i64);
            let hi = self.b.ins().iconst(types::I64, (v >> 64) as u64 as i64);
            self.b.ins().iconcat(lo, hi)
        } else {
            let mask = if bits == 64 {
                u64::MAX
            } else {
                (1u64 << bits) - 1
            };
            self.b.ins().iconst(int_type(i), ((v as u64) & mask) as i64)
        }
    }

    fn bool_const(&mut self, b: bool) -> Value {
        self.b.ins().iconst(types::I8, i64::from(b))
    }

    fn const_val(&mut self, v: &ConstVal, t: &Ty) -> R<Val> {
        Ok(match (v, t) {
            (ConstVal::Int(x), Ty::Int(i)) => Val::S(self.int_const(*i, *x)),
            (ConstVal::Bool(b), Ty::Bool) => Val::S(self.bool_const(*b)),
            (ConstVal::Array(vs), Ty::Array(e, n)) if vs.len() as u64 == *n => {
                Val::Agg(vs.iter().map(|v| self.const_val(v, e)).collect::<R<_>>()?)
            }
            (ConstVal::Tuple(vs), Ty::Tuple(ts)) if vs.len() == ts.len() => Val::Agg(
                vs.iter()
                    .zip(ts)
                    .map(|(v, t)| self.const_val(v, t))
                    .collect::<R<_>>()?,
            ),
            _ => return Err(format!("a constant value that is not a {t:?}")),
        })
    }

    // ---- statements

    fn block(&mut self, b: &'a LBlock) -> R<()> {
        for s in &b.stmts {
            if !self.live {
                break;
            }
            self.stmt(s)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &'a Stmt) -> R<()> {
        match s {
            Stmt::Let { local, init } => {
                let v = self.eval(init)?;
                let t = self.local_ty(*local)?;
                let loc = self.new_local(*local, t)?;
                self.write(&loc, t, v)?;
            }
            Stmt::LetRef {
                local,
                place,
                mutable,
            } => {
                if *mutable {
                    self.writable(place)?;
                }
                let shared = !*mutable || self.is_shared(place);
                let (loc, _) = self.place(place)?;
                let fr = self.frame_mut();
                let slot = fr
                    .locals
                    .get_mut(local.0 as usize)
                    .ok_or("an undeclared reference local")?;
                *slot = Some(loc);
                fr.shared[local.0 as usize] = shared;
            }
            Stmt::Assign { place, value } => {
                self.writable(place)?;
                let v = self.eval(value)?;
                let (loc, t) = self.place(place)?;
                self.write(&loc, &t, v)?;
            }
            Stmt::Expr(e) => {
                self.eval(e)?;
            }
            Stmt::If { cond, then, els } => {
                let c = self.eval_scalar(cond)?;
                let tb = self.b.create_block();
                let merge = self.b.create_block();
                let eb = if els.is_some() {
                    self.b.create_block()
                } else {
                    merge
                };
                self.branch(c, tb, eb);
                self.open(tb);
                self.block(then)?;
                self.goto(merge);
                if let Some(els) = els {
                    self.open(eb);
                    self.block(els)?;
                    self.goto(merge);
                }
                self.open_if_reached(merge);
            }
            Stmt::While { cond, body } => {
                let header = self.b.create_block();
                let bodyb = self.b.create_block();
                let exit = self.b.create_block();
                self.goto(header);
                self.switch_to(header);
                let c = self.eval_scalar(cond)?;
                self.branch(c, bodyb, exit);
                self.open(bodyb);
                self.frame_mut().loops.push((header, exit));
                let r = self.block(body);
                self.frame_mut().loops.pop();
                r?;
                self.goto(header);
                self.b.seal_block(header);
                self.open_if_reached(exit);
            }
            Stmt::Loop { body } => {
                let header = self.b.create_block();
                let exit = self.b.create_block();
                self.goto(header);
                self.switch_to(header);
                self.frame_mut().loops.push((header, exit));
                let r = self.block(body);
                self.frame_mut().loops.pop();
                r?;
                self.goto(header);
                self.b.seal_block(header);
                self.open_if_reached(exit);
            }
            Stmt::Break => {
                let (_, exit) = *self.frame().loops.last().ok_or("break outside a loop")?;
                self.goto(exit);
            }
            Stmt::Continue => {
                let (header, _) = *self.frame().loops.last().ok_or("continue outside a loop")?;
                self.goto(header);
            }
            Stmt::Return(v) => {
                if let Some(v) = v {
                    let val = self.eval(v)?;
                    let vars = self
                        .frame()
                        .ret_vars
                        .clone()
                        .ok_or("a value returned from a unit function")?;
                    self.write_vars(&vars, val)?;
                }
                let ret = self.frame().ret;
                self.goto(ret);
            }
            Stmt::Labeled { label, body } => {
                let exit = self.b.create_block();
                self.frame_mut().labels.insert(label.0, (exit, None));
                let r = self.block(body);
                self.frame_mut().labels.remove(&label.0);
                r?;
                self.goto(exit);
                self.open_if_reached(exit);
            }
            Stmt::Exit { label, value } => {
                let (blk, vars) = self
                    .frame()
                    .labels
                    .get(&label.0)
                    .cloned()
                    .ok_or_else(|| format!("an exit to label {} outside it", label.0))?;
                match (value, vars) {
                    (Some(v), Some(vars)) => {
                        let val = self.eval(v)?;
                        self.write_vars(&vars, val)?;
                    }
                    (None, None) => {}
                    (Some(v), None) => {
                        // a statement block's exit with a unit value
                        self.eval(v)?;
                    }
                    (None, Some(_)) => return Err("an exit without the block's value".into()),
                }
                self.goto(blk);
            }
            Stmt::Block(b) => self.block(b)?,
            Stmt::Switch { scrutinee, arms } => self.switch(scrutinee, arms)?,
        }
        Ok(())
    }

    fn switch(&mut self, scrutinee: &'a Expr, arms: &'a [warpspec_lir::ir::Arm]) -> R<()> {
        let it = scrutinee.ty.int().ok_or("a switch on a non-integer")?;
        if it.bits() == 128 {
            return Err("a switch on a 128-bit integer".into());
        }
        let v = self.eval_scalar(scrutinee)?;
        if !self.live {
            return Ok(());
        }
        let merge = self.b.create_block();
        let mut sw = Switch::new();
        let mut seen = HashSet::new();
        let mut default = None;
        let mut blocks = Vec::new();
        let mask = (1u128 << it.bits()) - 1;
        for arm in arms {
            let blk = self.b.create_block();
            for &c in &arm.cases {
                let key = (c as u128) & mask;
                // a value an earlier arm takes never reaches this one, as in Rust
                if seen.insert(key) {
                    sw.set_entry(key, blk);
                }
            }
            if arm.default && default.is_none() {
                default = Some(blk);
            }
            blocks.push(blk);
        }
        let default = match default {
            Some(d) => d,
            None => {
                let d = self.b.create_block();
                blocks.push(d);
                d
            }
        };
        sw.emit(&mut self.b, v, default);
        self.terminate();
        for (arm, &blk) in arms
            .iter()
            .map(Some)
            .chain(std::iter::once(None))
            .zip(&blocks)
        {
            self.open(blk);
            match arm {
                Some(arm) => {
                    self.block(&arm.body)?;
                    self.goto(merge);
                }
                None => self.trap(),
            }
        }
        self.open_if_reached(merge);
        Ok(())
    }

    // ---- places

    /// Where `p` is and its type, for a write or a reference
    fn place(&mut self, p: &'a Place) -> R<(Loc, Ty)> {
        match p {
            Place::Local(l) => Ok((self.local(*l)?, self.local_ty(*l)?.clone())),
            Place::Index(b, i) => {
                let (loc, t) = self.place(b)?;
                let (et, n) = t.array().ok_or("an index into a non-array")?;
                let et = et.clone();
                match self.index_src(Src::Loc(loc), &et, n, i, true)? {
                    Src::Loc(l) => Ok((l, et)),
                    _ => Err("an indexed place that is not a place".into()),
                }
            }
            Place::Field(b, j) => {
                let (loc, t) = self.place(b)?;
                let Ty::Tuple(ts) = &t else {
                    return Err("a field of a non-tuple".into());
                };
                let ft = ts.get(*j as usize).ok_or("a field out of range")?.clone();
                match self.field_src(Src::Loc(loc), ts, *j as usize)? {
                    Src::Loc(l) => Ok((l, ft)),
                    _ => Err("a field place that is not a place".into()),
                }
            }
        }
    }

    /// An index expression as a 64-bit index, trapping when out of `n`, as Rust panics
    fn index_value(&mut self, i: &'a Expr, n: u64) -> R<Value> {
        let v = self.eval_scalar(i)?;
        let it = i.ty.int().ok_or("an index that is not an integer")?;
        let v = match it.bits() {
            64 => v,
            128 => {
                // an index past u64 is out of bounds too, which truncating would hide
                let (lo, hi) = self.b.ins().isplit(v);
                self.b.ins().trapnz(hi, TrapCode::HEAP_OUT_OF_BOUNDS);
                lo
            }
            _ if it.signed() => self.b.ins().sextend(types::I64, v),
            _ => self.b.ins().uextend(types::I64, v),
        };
        let n = i64::try_from(n).map_err(|_| "an array too long")?;
        let oob = self
            .b
            .ins()
            .icmp_imm_s(IntCC::UnsignedGreaterThanOrEqual, v, n);
        self.b.ins().trapnz(oob, TrapCode::HEAP_OUT_OF_BOUNDS);
        Ok(v)
    }

    /// Element `i` of the array `s` (of `n` elements of type `et`); `write` when the result
    /// must stay a place
    fn index_src(&mut self, s: Src<'a>, et: &Ty, n: u64, i: &'a Expr, write: bool) -> R<Src<'a>> {
        let (stride, _) = size_align(et)?;
        let stride = u64::from(stride);
        if let ExprKind::Int(c) = i.kind {
            let k = u64::try_from(c)
                .ok()
                .filter(|&k| k < n)
                .ok_or_else(|| format!("index {c} out of bounds of an array of {n}"))?;
            return Ok(match s {
                Src::Loc(Loc::Vars(Vars::Node(ch))) => Src::Loc(Loc::Vars(ch[k as usize].clone())),
                Src::Loc(Loc::Mem(m)) => Src::Loc(Loc::Mem(m.at(stride * k)?)),
                Src::Const {
                    name,
                    val: ConstVal::Array(vs),
                    off,
                } => Src::Const {
                    name,
                    val: &vs[k as usize],
                    off: off + stride * k,
                },
                Src::Val(Val::Agg(parts)) => Src::Val(parts[k as usize].clone()),
                _ => return Err("an index into a non-array".into()),
            });
        }
        let idx = self.index_value(i, n)?;
        let arr = Ty::Array(Box::new(et.clone()), n);
        let small = leaf_count(&arr) <= PICK_LIMIT;
        Ok(match s {
            Src::Loc(Loc::Mem(m)) => Src::Loc(Loc::Mem(self.offset(m, idx, stride))),
            Src::Const { name, off, .. } => {
                let m = self.const_mem(name, off)?;
                Src::Loc(Loc::Mem(self.offset(m, idx, stride)))
            }
            Src::Loc(Loc::Vars(_)) if write => {
                return Err("an index not known at compile time into a local kept in \
                            variables"
                    .into());
            }
            Src::Loc(Loc::Vars(v)) => {
                let val = self.read_vars(&v);
                self.pick_or_spill(val, &arr, idx, stride, small)?
            }
            Src::Val(val) => self.pick_or_spill(val, &arr, idx, stride, small)?,
        })
    }

    fn offset(&mut self, m: Mem, idx: Value, stride: u64) -> Mem {
        let d = self.b.ins().imul_imm_u(idx, stride as i64);
        let dynoff = match m.dynoff {
            Some(o) => self.b.ins().iadd(o, d),
            None => d,
        };
        Mem {
            dynoff: Some(dynoff),
            ..m
        }
    }

    /// Element `idx` of the array value `val`: picked with selects when small, else read back
    /// from a stack copy
    fn pick_or_spill(
        &mut self,
        val: Val,
        arr: &Ty,
        idx: Value,
        stride: u64,
        small: bool,
    ) -> R<Src<'a>> {
        let parts = val.parts()?.to_vec();
        if small {
            let mut res = parts
                .last()
                .cloned()
                .ok_or("an index into an empty array")?;
            for k in (0..parts.len() - 1).rev() {
                let hit = self.b.ins().icmp_imm_s(IntCC::Equal, idx, k as i64);
                res = self.select_val(hit, &parts[k], &res)?;
            }
            return Ok(Src::Val(res));
        }
        let m = self.slot(arr)?;
        self.store(m, arr, val)?;
        Ok(Src::Loc(Loc::Mem(self.offset(m, idx, stride))))
    }

    fn field_src(&mut self, s: Src<'a>, ts: &[Ty], j: usize) -> R<Src<'a>> {
        if j >= ts.len() {
            return Err("a field out of range".into());
        }
        Ok(match s {
            Src::Loc(Loc::Vars(Vars::Node(ch))) => Src::Loc(Loc::Vars(ch[j].clone())),
            Src::Loc(Loc::Mem(m)) => Src::Loc(Loc::Mem(m.at(u64::from(field_offset(ts, j)?))?)),
            Src::Const {
                name,
                val: ConstVal::Tuple(vs),
                off,
            } => Src::Const {
                name,
                val: &vs[j],
                off: off + u64::from(field_offset(ts, j)?),
            },
            Src::Val(Val::Agg(parts)) => Src::Val(parts[j].clone()),
            _ => return Err("a field of a non-tuple".into()),
        })
    }

    /// What a place-like expression (a local, a constant, or an index or field of one)
    /// reads, or `None` for any other expression
    fn expr_src(&mut self, e: &'a Expr) -> R<Option<Src<'a>>> {
        Ok(match &e.kind {
            ExprKind::Local(l) => Some(Src::Loc(self.local(*l)?)),
            ExprKind::Const(n) => {
                let c = *self
                    .cx
                    .consts
                    .get(n.as_str())
                    .ok_or_else(|| format!("unknown constant {n}"))?;
                Some(Src::Const {
                    name: c.name.as_str(),
                    val: &c.value,
                    off: 0,
                })
            }
            ExprKind::Index(a, i) => {
                let Some(s) = self.expr_src(a)? else {
                    return Ok(None);
                };
                let (et, n) = a.ty.array().ok_or("an index into a non-array")?;
                Some(self.index_src(s, et, n, i, false)?)
            }
            ExprKind::Field(b, j) => {
                let Some(s) = self.expr_src(b)? else {
                    return Ok(None);
                };
                let Ty::Tuple(ts) = &b.ty else {
                    return Err("a field of a non-tuple".into());
                };
                Some(self.field_src(s, ts, *j as usize)?)
            }
            _ => None,
        })
    }

    fn read_src(&mut self, s: Src<'a>, t: &Ty) -> R<Val> {
        match s {
            Src::Loc(l) => self.read(&l, t),
            Src::Const { val, .. } => self.const_val(val, t),
            Src::Val(v) => Ok(v),
        }
    }

    // ---- expressions

    fn eval_scalar(&mut self, e: &'a Expr) -> R<Value> {
        self.eval(e)?.s()
    }

    fn eval(&mut self, e: &'a Expr) -> R<Val> {
        match &e.kind {
            ExprKind::Int(v) => {
                let i = e.ty.int().ok_or("an integer literal of no integer type")?;
                Ok(Val::S(self.int_const(i, *v)))
            }
            ExprKind::Bool(b) => Ok(Val::S(self.bool_const(*b))),
            ExprKind::Local(_) | ExprKind::Const(_) | ExprKind::Index(..) | ExprKind::Field(..) => {
                if let Some(s) = self.expr_src(e)? {
                    return self.read_src(s, &e.ty);
                }
                match &e.kind {
                    ExprKind::Index(a, i) => {
                        let v = self.eval(a)?;
                        let (et, n) = a.ty.array().ok_or("an index into a non-array")?;
                        let s = self.index_src(Src::Val(v), et, n, i, false)?;
                        self.read_src(s, &e.ty)
                    }
                    ExprKind::Field(b, j) => {
                        let v = self.eval(b)?;
                        Ok(v.parts()?
                            .get(*j as usize)
                            .ok_or("a field out of range")?
                            .clone())
                    }
                    _ => unreachable!("locals and constants are places"),
                }
            }
            ExprKind::Unary(op, x) => {
                let v = self.eval_scalar(x)?;
                Ok(Val::S(match op {
                    UnOp::Not => self.b.ins().bxor_imm_u(v, 1),
                    UnOp::BitNot => self.b.ins().bnot(v),
                    UnOp::Neg => self.b.ins().ineg(v),
                }))
            }
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r, e),
            ExprKind::Intrinsic(k, args) => self.intrinsic(*k, args, e).map(Val::S),
            ExprKind::Cast(x) => {
                let v = self.eval(x)?;
                if x.ty == e.ty {
                    return Ok(v);
                }
                let v = v.s()?;
                let to = e.ty.int().ok_or_else(|| format!("a cast to {:?}", e.ty))?;
                let (from_bits, signed) = match &x.ty {
                    Ty::Bool => (8, false),
                    Ty::Int(i) => (i.bits(), i.signed()),
                    t => return Err(format!("a cast from {t:?}")),
                };
                let tt = int_type(to);
                Ok(Val::S(if to.bits() < from_bits {
                    self.b.ins().ireduce(tt, v)
                } else if to.bits() > from_bits {
                    if signed {
                        self.b.ins().sextend(tt, v)
                    } else {
                        self.b.ins().uextend(tt, v)
                    }
                } else {
                    v
                }))
            }
            ExprKind::Call { func, args, .. } => self.call(func, args),
            ExprKind::Host(f, args) => self.host(*f, args),
            ExprKind::Sink(s) => {
                self.sink_call(s)?;
                Ok(Val::Unit)
            }
            ExprKind::Select(c, a, b) => {
                let cv = self.eval_scalar(c)?;
                if safe(a) && safe(b) {
                    let x = self.eval(a)?;
                    let y = self.eval(b)?;
                    return self.select_val(cv, &x, &y);
                }
                let vars = self.declare(&e.ty)?;
                let (yes, no, merge) = (
                    self.b.create_block(),
                    self.b.create_block(),
                    self.b.create_block(),
                );
                self.branch(cv, yes, no);
                for (blk, x) in [(yes, a), (no, b)] {
                    self.open(blk);
                    let v = self.eval(x)?;
                    if self.live {
                        self.write_vars(&vars, v)?;
                    }
                    self.goto(merge);
                }
                self.open_if_reached(merge);
                Ok(self.read_vars(&vars))
            }
            ExprKind::Array(parts) | ExprKind::Tuple(parts) => Ok(Val::Agg(
                parts.iter().map(|x| self.eval(x)).collect::<R<_>>()?,
            )),
            ExprKind::Fill(v) => {
                let (_, n) = e.ty.array().ok_or("a fill of a non-array")?;
                let x = self.eval(v)?;
                Ok(Val::Agg(vec![x; n as usize]))
            }
            ExprKind::Block { label, body } => {
                let vars = self.declare(&e.ty)?;
                let exit = self.b.create_block();
                self.frame_mut()
                    .labels
                    .insert(label.0, (exit, Some(vars.clone())));
                let r = self.block(body);
                self.frame_mut().labels.remove(&label.0);
                r?;
                // every path that does not diverge exits
                self.trap();
                self.open_if_reached(exit);
                Ok(self.read_vars(&vars))
            }
        }
    }

    fn select_val(&mut self, c: Value, x: &Val, y: &Val) -> R<Val> {
        Ok(match (x, y) {
            (Val::S(a), Val::S(b)) => Val::S(self.b.ins().select(c, *a, *b)),
            (Val::Agg(xs), Val::Agg(ys)) if xs.len() == ys.len() => Val::Agg(
                xs.iter()
                    .zip(ys)
                    .map(|(a, b)| self.select_val(c, a, b))
                    .collect::<R<_>>()?,
            ),
            (Val::Unit, Val::Unit) => Val::Unit,
            _ => return Err("a select between values of different shapes".into()),
        })
    }

    fn binary(&mut self, op: BinOp, l: &'a Expr, r: &'a Expr, e: &Expr) -> R<Val> {
        if matches!(op, BinOp::And | BinOp::Or) {
            return self.short_circuit(op == BinOp::And, l, r).map(Val::S);
        }
        if op.is_cmp() && scalar_type(&l.ty).is_none() {
            let x = self.eval(l)?;
            let y = self.eval(r)?;
            return self.compare_agg(op, &l.ty, &x, &y).map(Val::S);
        }
        let x = self.eval_scalar(l)?;
        let y = self.eval_scalar(r)?;
        let int = l.ty.int();
        let signed = int.is_some_and(Int::signed);
        let ins = self.b.ins();
        Ok(Val::S(match op {
            BinOp::Add => ins.iadd(x, y),
            BinOp::Sub => ins.isub(x, y),
            BinOp::Mul => ins.imul(x, y),
            BinOp::Div | BinOp::Rem => {
                let i = int.ok_or("a division of a non-integer")?;
                let rem = op == BinOp::Rem;
                return self.divide(i, rem, false, x, y).map(Val::S);
            }
            BinOp::BitAnd => ins.band(x, y),
            BinOp::BitOr => ins.bor(x, y),
            BinOp::BitXor => ins.bxor(x, y),
            BinOp::Shl | BinOp::Shr => {
                let i = e.ty.int().ok_or("a shift of a non-integer")?;
                return Ok(Val::S(self.shift(op == BinOp::Shr, i, x, y)));
            }
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                ins.icmp(cc(op, signed), x, y)
            }
            BinOp::And | BinOp::Or => unreachable!("handled above"),
        }))
    }

    fn shift(&mut self, right: bool, i: Int, x: Value, n: Value) -> Value {
        // Cranelift masks the amount to the width, as Rust's release builds do
        match (right, i.signed()) {
            (false, _) => self.b.ins().ishl(x, n),
            (true, true) => self.b.ins().sshr(x, n),
            (true, false) => self.b.ins().ushr(x, n),
        }
    }

    fn short_circuit(&mut self, and: bool, l: &'a Expr, r: &'a Expr) -> R<Value> {
        let x = self.eval_scalar(l)?;
        if safe(r) {
            // nothing on the right can trap or act, so both sides are computed, branch free
            let y = self.eval_scalar(r)?;
            return Ok(if and {
                self.b.ins().band(x, y)
            } else {
                self.b.ins().bor(x, y)
            });
        }
        let var = self.b.declare_var(types::I8);
        self.b.def_var(var, x);
        let (rhs, merge) = (self.b.create_block(), self.b.create_block());
        if and {
            self.branch(x, rhs, merge);
        } else {
            self.branch(x, merge, rhs);
        }
        self.open(rhs);
        let y = self.eval_scalar(r)?;
        if self.live {
            self.b.def_var(var, y);
        }
        self.goto(merge);
        self.open_if_reached(merge);
        Ok(self.b.use_var(var))
    }

    /// `l op r` on aggregates of type `t`: equality leaf by leaf, order lexicographic, as
    /// Rust compares arrays and tuples
    fn compare_agg(&mut self, op: BinOp, t: &Ty, l: &Val, r: &Val) -> R<Value> {
        let (mut xs, mut ys, mut ints) = (Vec::new(), Vec::new(), Vec::new());
        l.leaves(&mut xs);
        r.leaves(&mut ys);
        leaf_ints(t, &mut ints);
        if xs.len() != ys.len() || xs.len() != ints.len() {
            return Err("a comparison of values of different shapes".into());
        }
        let eq = |me: &mut Self| -> Value {
            let mut acc = me.bool_const(true);
            for (x, y) in xs.iter().zip(&ys) {
                let e = me.b.ins().icmp(IntCC::Equal, *x, *y);
                acc = me.b.ins().band(acc, e);
            }
            acc
        };
        // a < b: the first unequal leaf decides
        let lt = |me: &mut Self, a: &[Value], b: &[Value]| -> Value {
            let mut acc = me.bool_const(false);
            for k in (0..a.len()).rev() {
                let signed = ints[k].is_some_and(Int::signed);
                let c = if signed {
                    IntCC::SignedLessThan
                } else {
                    IntCC::UnsignedLessThan
                };
                let less = me.b.ins().icmp(c, a[k], b[k]);
                let same = me.b.ins().icmp(IntCC::Equal, a[k], b[k]);
                acc = me.b.ins().select(same, acc, less);
            }
            acc
        };
        Ok(match op {
            BinOp::Eq => eq(self),
            BinOp::Ne => {
                let v = eq(self);
                self.b.ins().bxor_imm_u(v, 1)
            }
            BinOp::Lt => lt(self, &xs, &ys),
            BinOp::Gt => lt(self, &ys, &xs),
            BinOp::Le => {
                let v = lt(self, &ys, &xs);
                self.b.ins().bxor_imm_u(v, 1)
            }
            BinOp::Ge => {
                let v = lt(self, &xs, &ys);
                self.b.ins().bxor_imm_u(v, 1)
            }
            _ => return Err(format!("{op:?} on aggregates")),
        })
    }

    /// Division or remainder, truncating or Euclidean; zero divisors and `MIN / -1` trap
    /// where Rust panics
    fn divide(&mut self, i: Int, rem: bool, euclid: bool, x: Value, y: Value) -> R<Value> {
        if i.bits() == 128 {
            let op = match (i.signed(), euclid, rem) {
                (true, false, false) => I128_SDIV,
                (true, false, true) => I128_SREM,
                (false, _, false) => I128_UDIV,
                (false, _, true) => I128_UREM,
                (true, true, false) => I128_SDIV_EUCLID,
                (true, true, true) => I128_SREM_EUCLID,
            };
            return Ok(self.i128_helper(op, x, y));
        }
        if !i.signed() {
            let ins = self.b.ins();
            return Ok(if rem { ins.urem(x, y) } else { ins.udiv(x, y) });
        }
        if rem {
            // Cranelift's srem gives 0 for MIN % -1, where Rust panics as it does for the
            // quotient, which sdiv traps on
            let min = self.int_const(i, -(1i128 << (i.bits() - 1)));
            let m1 = self.int_const(i, -1);
            let at_min = self.b.ins().icmp(IntCC::Equal, x, min);
            let by_m1 = self.b.ins().icmp(IntCC::Equal, y, m1);
            let ov = self.b.ins().band(at_min, by_m1);
            self.b.ins().trapnz(ov, TrapCode::INTEGER_OVERFLOW);
        }
        let ins = self.b.ins();
        if !euclid {
            return Ok(if rem { ins.srem(x, y) } else { ins.sdiv(x, y) });
        }
        let r = self.b.ins().srem(x, y);
        let neg = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, r, 0);
        if rem {
            // r < 0: r + |y|, wrapping
            let ny = self.b.ins().ineg(y);
            let yneg = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, y, 0);
            let abs = self.b.ins().select(yneg, ny, y);
            let fixed = self.b.ins().iadd(r, abs);
            Ok(self.b.ins().select(neg, fixed, r))
        } else {
            // r < 0: q - 1 for a positive divisor, q + 1 for a negative one
            let q = self.b.ins().sdiv(x, y);
            let ypos = self.b.ins().icmp_imm_s(IntCC::SignedGreaterThan, y, 0);
            let down = self.b.ins().iadd_imm_s(q, -1);
            let up = self.b.ins().iadd_imm_s(q, 1);
            let adj = self.b.ins().select(ypos, down, up);
            Ok(self.b.ins().select(neg, adj, q))
        }
    }

    /// Calls the Rust helper for 128-bit division `op`
    fn i128_helper(&mut self, op: u32, x: Value, y: Value) -> Value {
        let sig = match self.i128_sig {
            Some(s) => s,
            None => {
                let mut sig = Signature::new(self.module.isa().default_call_conv());
                sig.params.push(AbiParam::new(types::I32));
                for _ in 0..5 {
                    sig.params.push(AbiParam::new(types::I64));
                }
                let s = self.b.import_signature(sig);
                self.i128_sig = Some(s);
                s
            }
        };
        let out =
            self.b
                .create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 16, 4));
        let (xl, xh) = self.b.ins().isplit(x);
        let (yl, yh) = self.b.ins().isplit(y);
        let p = self.b.ins().stack_addr(types::I64, out, 0);
        let opv = self.b.ins().iconst(types::I32, i64::from(op));
        let f = self
            .b
            .ins()
            .iconst(types::I64, i128_op as *const () as usize as i64);
        self.b
            .ins()
            .call_indirect(sig, f, &[opv, xl, xh, yl, yh, p]);
        let lo = self.b.ins().stack_load(types::I64, types::I64, out, 0);
        let hi = self.b.ins().stack_load(types::I64, types::I64, out, 8);
        self.b.ins().iconcat(lo, hi)
    }

    fn intrinsic(&mut self, k: Intrinsic, args: &'a [Expr], e: &Expr) -> R<Value> {
        let arity = match k {
            Intrinsic::Abs
            | Intrinsic::CountOnes
            | Intrinsic::TrailingZeros
            | Intrinsic::LeadingZeros => 1,
            _ => 2,
        };
        if args.len() != arity {
            return Err(format!("{k:?} with {} arguments", args.len()));
        }
        let i = args[0]
            .ty
            .int()
            .ok_or("an integer method of a non-integer")?;
        let x = self.eval_scalar(&args[0])?;
        let y = if arity == 2 {
            Some(self.eval_scalar(&args[1])?)
        } else {
            None
        };
        let y2 = || y.ok_or_else(|| "a missing argument".to_string());
        Ok(match k {
            Intrinsic::WrappingShl | Intrinsic::WrappingShr => {
                self.shift(k == Intrinsic::WrappingShr, i, x, y2()?)
            }
            Intrinsic::DivEuclid => self.divide(i, false, true, x, y2()?)?,
            Intrinsic::RemEuclid => self.divide(i, true, true, x, y2()?)?,
            Intrinsic::Min | Intrinsic::Max => {
                let y = y2()?;
                let c = match (k == Intrinsic::Min, i.signed()) {
                    (true, true) => IntCC::SignedLessThan,
                    (true, false) => IntCC::UnsignedLessThan,
                    (false, true) => IntCC::SignedGreaterThan,
                    (false, false) => IntCC::UnsignedGreaterThan,
                };
                let pick_x = self.b.ins().icmp(c, x, y);
                self.b.ins().select(pick_x, x, y)
            }
            Intrinsic::Abs => {
                if !i.signed() {
                    x
                } else {
                    let neg = self.b.ins().icmp_imm_s(IntCC::SignedLessThan, x, 0);
                    let nx = self.b.ins().ineg(x);
                    self.b.ins().select(neg, nx, x)
                }
            }
            Intrinsic::CountOnes | Intrinsic::TrailingZeros | Intrinsic::LeadingZeros => {
                let bits = i.bits();
                let (w, wt) = if bits < 32 {
                    (self.b.ins().uextend(types::I32, x), types::I32)
                } else {
                    (x, int_type(i))
                };
                let r = match k {
                    Intrinsic::CountOnes => self.b.ins().popcnt(w),
                    Intrinsic::LeadingZeros if bits < 32 => {
                        let c = self.b.ins().clz(w);
                        self.b.ins().iadd_imm_s(c, -i64::from(32 - bits))
                    }
                    Intrinsic::LeadingZeros => self.b.ins().clz(w),
                    Intrinsic::TrailingZeros if bits < 32 => {
                        // a bit just above the width stops the count at the width
                        let w = self.b.ins().bor_imm_u(w, 1i64 << bits);
                        self.b.ins().ctz(w)
                    }
                    _ => self.b.ins().ctz(w),
                };
                let _ = e;
                match wt.bits() {
                    32 => r,
                    _ => self.b.ins().ireduce(types::I32, r),
                }
            }
        })
    }

    // ---- calls and the sink

    /// A call of the checker's runtime, through its address
    fn host(&mut self, f: HostFn, args: &'a [Expr]) -> R<Val> {
        let rt = self.cx.runtime.ok_or_else(|| {
            format!(
                "rt::{}: the model calls the checker's runtime, and was compiled without it",
                f.name()
            )
        })?;
        let (params, ret) = f.sig();
        if params.len() != args.len() {
            return Err(format!("rt::{}: argument count", f.name()));
        }
        // a bool or a narrow integer is extended to 32 bits, as C callers on every target do
        let abi = |t: &Ty| -> R<AbiParam> {
            let ct = scalar_type(t).ok_or("a runtime value that is not a scalar")?;
            let a = AbiParam::new(ct);
            Ok(if ct.bits() < 32 { a.uext() } else { a })
        };
        let mut sig = Signature::new(self.module.isa().default_call_conv());
        for p in &params {
            sig.params.push(abi(p)?);
        }
        sig.returns.push(abi(&ret)?);
        let sr = self.b.import_signature(sig);
        let mut vals = Vec::with_capacity(args.len());
        for a in args {
            vals.push(self.eval_scalar(a)?);
        }
        let callee = self.b.ins().iconst(types::I64, rt.addr(f) as i64);
        let call = self.b.ins().call_indirect(sr, callee, &vals);
        Ok(Val::S(self.b.inst_results(call)[0]))
    }

    fn call(&mut self, func: &str, args: &'a [Arg]) -> R<Val> {
        let f: &'a Func = self
            .cx
            .funcs
            .get(func)
            .copied()
            .ok_or_else(|| format!("a call of unknown function {func}"))?;
        if self.frames.iter().any(|fr| fr.f.name == f.name) {
            return Err(format!("a recursive call of {func}"));
        }
        if args.len() != f.params.len() {
            return Err(format!(
                "{func}: {} arguments for {} parameters",
                args.len(),
                f.params.len()
            ));
        }
        enum Bound {
            Val(Val),
            Loc(Loc),
        }
        let mut bound = Vec::new();
        for (a, p) in args.iter().zip(&f.params) {
            bound.push(match (a, p.pass) {
                (Arg::Value(x), _) => Bound::Val(self.eval(x)?),
                (Arg::Place(pl), Pass::Value) => {
                    let (loc, t) = self.place(pl)?;
                    Bound::Val(self.read(&loc, &t)?)
                }
                (Arg::Place(pl), pass) => {
                    if pass == Pass::RefMut {
                        self.writable(pl)?;
                    }
                    Bound::Loc(self.place(pl)?.0)
                }
            });
        }
        let ret = self.b.create_block();
        let ret_vars = self.declare_ret(&f.ret)?;
        self.push_frame(f, ret, ret_vars.clone())?;
        let r = (|| -> R<()> {
            for (p, b) in f.params.iter().zip(bound) {
                let t = &f.locals[p.local.0 as usize].ty;
                match b {
                    Bound::Val(v) => {
                        let loc = self.new_local(p.local, t)?;
                        self.write(&loc, t, v)?;
                    }
                    Bound::Loc(l) => self.frame_mut().locals[p.local.0 as usize] = Some(l),
                }
            }
            self.block(&f.body)?;
            self.fall_off(f)
        })();
        self.frames.pop();
        r.map_err(|e| format!("{func}: {e}"))?;
        self.open_if_reached(ret);
        Ok(match &ret_vars {
            Some(v) => self.read_vars(v),
            None => Val::Unit,
        })
    }

    fn sink_call(&mut self, s: &'a SinkCall) -> R<()> {
        let sink = self.sink.ok_or("a sink call from a function without one")?;
        let fl = MemFlagsData::trusted();
        match s {
            SinkCall::Generated => {
                let g = self
                    .b
                    .ins()
                    .load(types::I64, fl, sink, sink_layout::GENERATED);
                let g = self.b.ins().iadd_imm_s(g, 1);
                self.b.ins().store(fl, g, sink, sink_layout::GENERATED);
            }
            SinkCall::Overflow => {
                // counted, with the states emitted before the first, so the host places the
                // first failure among the successors and counts the rest
                let ov = self
                    .b
                    .ins()
                    .load(types::I64, fl, sink, sink_layout::OVERFLOW);
                let len = self.b.ins().load(types::I64, fl, sink, sink_layout::LEN);
                let at = self
                    .b
                    .ins()
                    .load(types::I64, fl, sink, sink_layout::OVERFLOW_AT);
                let first = self.b.ins().icmp_imm_s(IntCC::Equal, ov, 0);
                let at = self.b.ins().select(first, len, at);
                self.b.ins().store(fl, at, sink, sink_layout::OVERFLOW_AT);
                let ov = self.b.ins().iadd_imm_s(ov, 1);
                self.b.ins().store(fl, ov, sink, sink_layout::OVERFLOW);
            }
            SinkCall::Emit(x) => {
                let v = self.eval(x)?;
                let mut words = Vec::new();
                v.leaves(&mut words);
                if words
                    .iter()
                    .any(|w| self.b.func.dfg.value_type(*w) != types::I64)
                {
                    return Err("an emitted state that is not u64 words".into());
                }
                // the sink's buffer holds states of exactly the model's width
                if words.len() != self.cx.words {
                    return Err(format!(
                        "an emitted state of {} words in a model of {}",
                        words.len(),
                        self.cx.words
                    ));
                }
                let len = self.b.ins().load(types::I64, fl, sink, sink_layout::LEN);
                let cap = self.b.ins().load(types::I64, fl, sink, sink_layout::CAP);
                let full = self.b.ins().icmp(IntCC::Equal, len, cap);
                let (grow, put) = (self.b.create_block(), self.b.create_block());
                self.b.set_cold_block(grow);
                self.branch(full, grow, put);
                self.open(grow);
                self.call_grow(sink);
                self.goto(put);
                self.open(put);
                // the runtime's grow may take the states out, so it can leave `len` changed
                let len = match self.cx.runtime {
                    Some(_) => self.b.ins().load(types::I64, fl, sink, sink_layout::LEN),
                    None => len,
                };
                let states = self.b.ins().load(types::I64, fl, sink, sink_layout::STATES);
                let off = self.b.ins().imul_imm_u(len, 8 * words.len() as i64);
                let at = self.b.ins().iadd(states, off);
                for (k, w) in words.iter().enumerate() {
                    self.b.ins().store(fl, *w, at, 8 * k as i32);
                }
                let len1 = self.b.ins().iadd_imm_s(len, 1);
                self.b.ins().store(fl, len1, sink, sink_layout::LEN);
                // TLC checks each successor as Next generates it, before the next one prints
                // or sets anything, so the sink's owner sees it here
                if self.cx.runtime.is_some() {
                    self.call_grow(sink);
                }
            }
        }
        Ok(())
    }

    /// Calls the sink's `grow`
    fn call_grow(&mut self, sink: Value) {
        let sig = match self.grow_sig {
            Some(s) => s,
            None => {
                let mut sig = Signature::new(self.module.isa().default_call_conv());
                sig.params.push(AbiParam::new(types::I64));
                let s = self.b.import_signature(sig);
                self.grow_sig = Some(s);
                s
            }
        };
        let f = self
            .b
            .ins()
            .load(types::I64, MemFlagsData::trusted(), sink, sink_layout::GROW);
        self.b.ins().call_indirect(sig, f, &[sink]);
    }
}

/// The local a place projects from
fn place_root(p: &Place) -> Local {
    match p {
        Place::Local(l) => *l,
        Place::Index(p, _) | Place::Field(p, _) => place_root(p),
    }
}

/// Per local of `f`, whether it is a parameter passed by shared reference
fn shared_params(f: &Func) -> Vec<bool> {
    let mut v = vec![false; f.locals.len()];
    for p in &f.params {
        if p.pass == Pass::Ref {
            v[p.local.0 as usize] = true;
        }
    }
    v
}

fn cc(op: BinOp, signed: bool) -> IntCC {
    match (op, signed) {
        (BinOp::Eq, _) => IntCC::Equal,
        (BinOp::Ne, _) => IntCC::NotEqual,
        (BinOp::Lt, true) => IntCC::SignedLessThan,
        (BinOp::Lt, false) => IntCC::UnsignedLessThan,
        (BinOp::Le, true) => IntCC::SignedLessThanOrEqual,
        (BinOp::Le, false) => IntCC::UnsignedLessThanOrEqual,
        (BinOp::Gt, true) => IntCC::SignedGreaterThan,
        (BinOp::Gt, false) => IntCC::UnsignedGreaterThan,
        (BinOp::Ge, true) => IntCC::SignedGreaterThanOrEqual,
        _ => IntCC::UnsignedGreaterThanOrEqual,
    }
}

/// Nodes up to which a side-effect-free operand is computed outright rather than behind a
/// branch
const SAFE_BUDGET: u32 = 48;

/// Whether `e` can be computed whether or not Rust would have: it cannot trap or act and is
/// small, so `&&`, `||` and `if` over it need no branch
fn safe(e: &Expr) -> bool {
    let mut budget = SAFE_BUDGET;
    safe_in(e, &mut budget)
}

fn safe_divisor(d: &Expr, i: Option<Int>) -> bool {
    match (d.kind.clone(), i) {
        (ExprKind::Int(v), Some(i)) => v != 0 && !(i.signed() && v == -1),
        _ => false,
    }
}

fn safe_in(e: &Expr, budget: &mut u32) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::Local(_) | ExprKind::Const(_) => true,
        ExprKind::Unary(_, x) | ExprKind::Cast(x) | ExprKind::Fill(x) | ExprKind::Field(x, _) => {
            safe_in(x, budget)
        }
        ExprKind::Binary(BinOp::Div | BinOp::Rem, l, r) => {
            safe_divisor(r, l.ty.int()) && safe_in(l, budget)
        }
        ExprKind::Binary(_, l, r) => safe_in(l, budget) && safe_in(r, budget),
        ExprKind::Intrinsic(Intrinsic::DivEuclid | Intrinsic::RemEuclid, xs) => {
            xs.len() == 2 && safe_divisor(&xs[1], xs[0].ty.int()) && safe_in(&xs[0], budget)
        }
        ExprKind::Intrinsic(_, xs) | ExprKind::Array(xs) | ExprKind::Tuple(xs) => {
            xs.iter().all(|x| safe_in(x, budget))
        }
        // an index not known at compile time may be out of bounds
        ExprKind::Index(a, i) => is_const_index(i) && safe_in(a, budget),
        ExprKind::Select(c, a, b) => safe_in(c, budget) && safe_in(a, budget) && safe_in(b, budget),
        ExprKind::Call { .. } | ExprKind::Host(..) | ExprKind::Sink(_) | ExprKind::Block { .. } => {
            false
        }
    }
}

const I128_SDIV: u32 = 0;
const I128_SREM: u32 = 1;
const I128_UDIV: u32 = 2;
const I128_UREM: u32 = 3;
const I128_SDIV_EUCLID: u32 = 4;
const I128_SREM_EUCLID: u32 = 5;

/// 128-bit division for the compiled code, which Cranelift does not lower natively; it panics,
/// and so aborts, where Rust's operators panic
extern "C" fn i128_op(op: u32, xl: u64, xh: u64, yl: u64, yh: u64, out: *mut u64) {
    let x = (u128::from(xh) << 64) | u128::from(xl);
    let y = (u128::from(yh) << 64) | u128::from(yl);
    let (sx, sy) = (x as i128, y as i128);
    let r: u128 = match op {
        I128_SDIV => (sx / sy) as u128,
        I128_SREM => (sx % sy) as u128,
        I128_UDIV => x / y,
        I128_UREM => x % y,
        I128_SDIV_EUCLID => sx.div_euclid(sy) as u128,
        _ => sx.rem_euclid(sy) as u128,
    };
    // SAFETY: the compiled code passes a 16-byte stack slot
    unsafe {
        *out = r as u64;
        *out.add(1) = (r >> 64) as u64;
    }
}

//! The whole PTX module of a model: its functions and the BFS kernels around them
//!
//! These are the kernels of the CUDA backend's cu/bfs.cuh, with the same names, parameters,
//! counters, error bits and table layouts, so warpspec-cuda's search drives either the same
//! way: `ws_seed`, `ws_expand`, `ws_fingerprints`, and `ws_filter` and `ws_vinsert` over the
//! compact visited set. Where bfs.cuh inlines the emit path at its one call site, here it is
//! a device function, `ws_emit`, which the seed and the expand call: it inserts the state's
//! fingerprint, checks the invariants of a new state and appends it to the next frontier, and
//! returns what it did packed in a u64 ([`crate::lower::emit_result`] unpacks it). The model's
//! `fingerprint` and `invariants_hold` are device functions too, taking the state's words as
//! registers; `successors` is inlined into `ws_expand`
//!
//! stats words: [generated, generated in model, added, error bits, u32::MAX - lowest failed
//! invariant code], all only ever touched atomically

use warpspec_lir::ir::{ConstVal, Int, Module, Pass, Ty};

use crate::Target;
use crate::isa::{
    Atom, Body, Class, Cmp, Function, Inst, It, Kind, Module as Ptx, Mt, Op1, Op2, PLogic, Reg,
    Space, Src, Sreg,
};
use crate::lower::{DataSet, EMIT_FN, ModuleCx, R, SinkRegs, Val, emit_result, translate};
use crate::wide;

pub(crate) const ERR_INVARIANT: u64 = 1;
pub(crate) const ERR_FRONTIER_FULL: u64 = 2;
pub(crate) const ERR_TABLE_FULL: u64 = 8;
pub(crate) const ERR_DEADLOCK: u64 = 16;
pub(crate) const ERR_SET_FULL: u64 = 32;

/// A probe sequence this long means the table is effectively full
const MAX_PROBE: u64 = 1 << 16;

const FINGERPRINT_FN: &str = "ws_fingerprint";
const INVARIANTS_FN: &str = "ws_invariants";
const CSET_HAS_FN: &str = "ws_cset_has";
const CSET_ADD_FN: &str = "ws_cset_add";

// the compact visited set, model/cset.rs
const CSET_WORDS: u64 = 8;
const CSET_MAX_D: u64 = 7;
const CSET_COUNT_SHIFT: u64 = 56;
const CSET_WIDE_BITS: u64 = 40;
const CSET_WIDE_NB: u64 = 1 << 28;
const CSET_ENTRY_BITS: u64 = 7 * 64 + CSET_COUNT_SHIFT;
/// Most entries that start in one word: every layout's entries are at least WIDE_BITS wide
const CSET_PER_WORD: u64 = 2;

/// The PTX module of `m` for `target`; `ordered_seed` inserts Init's states on one thread in
/// Init's order, as a model with a SYMMETRY needs
pub(crate) fn module(m: &Module, target: Target, ordered_seed: bool) -> R<Ptx> {
    entry_points(m)?;
    let cx = ModuleCx::new(m)?;
    let w = m.meta.words;
    if w == 0 {
        return Err("a model of no words".into());
    }
    let check_deadlock = m
        .consts
        .iter()
        .find(|c| c.name == "CHECK_DEADLOCK")
        .map(|c| c.value == ConstVal::Bool(true))
        .ok_or("the model has no CHECK_DEADLOCK")?;
    let mut data = DataSet::default();
    let k = Kernels {
        cx: &cx,
        w,
        check_deadlock,
    };
    let funcs = vec![
        k.state_fn(&mut data, FINGERPRINT_FN, "fingerprint", Class::B64)?,
        k.state_fn(&mut data, INVARIANTS_FN, "invariants_hold", Class::B32)?,
        k.emit_fn(),
        k.cset_has_fn(),
        k.cset_add_fn(),
        if ordered_seed {
            k.ordered_seed()
        } else {
            k.seed()
        },
        k.expand(&mut data)?,
        k.fingerprints(),
        k.filter(),
        k.vinsert(),
    ];
    // a function is declared before the first call to it: callees come first already, and
    // the 128-bit helpers, which call no model code, before them all
    let mut all = wide::helper_funcs(&data.helpers);
    all.extend(funcs);
    Ok(Ptx {
        version: target.ptx_version(),
        sm: target.sm(),
        data: data.data,
        funcs: all,
    })
}

/// Checks that the functions the kernels call have the signatures they assume
fn entry_points(m: &Module) -> R<()> {
    let state = Ty::Array(Box::new(Ty::Int(Int::U64)), m.meta.words);
    for (name, sink, ret) in [
        ("successors", true, Int::U32),
        ("invariants_hold", false, Int::U32),
        ("fingerprint", false, Int::U64),
    ] {
        let f = m
            .func(name)
            .ok_or_else(|| format!("the model has no {name}"))?;
        let ok = f.sink == sink
            && f.ret == Ty::Int(ret)
            && matches!(f.params.as_slice(), [p] if p.pass == Pass::Ref
                && f.locals[p.local.0 as usize].ty == state);
        if !ok {
            return Err(format!("{name}: not the signature the kernels call"));
        }
    }
    Ok(())
}

struct Kernels<'a, 'm> {
    cx: &'a ModuleCx<'m>,
    /// Words per state
    w: u64,
    check_deadlock: bool,
}

/// A kernel's u64 parameters, loaded, pointers converted to global addresses
fn params(b: &mut Body, names: &[&str], ptrs: &[bool]) -> Vec<Reg> {
    names
        .iter()
        .zip(ptrs)
        .map(|(n, &ptr)| {
            let d = b.reg(Class::B64);
            b.push(Inst::LdParam {
                d,
                name: n.to_string(),
            });
            if ptr {
                let g = b.reg(Class::B64);
                b.push(Inst::CvtaGlobal { d: g, a: d });
                g
            } else {
                d
            }
        })
        .collect()
}

fn entry(name: &str, params: &[&str], body: Body) -> Function {
    Function {
        name: name.to_string(),
        kind: Kind::Entry {
            params: params.iter().map(|p| p.to_string()).collect(),
        },
        body,
    }
}

/// `blockIdx.x * blockDim.x + threadIdx.x`, as a u64
fn tid(b: &mut Body) -> Reg {
    let (c, n, t) = (b.reg(Class::B32), b.reg(Class::B32), b.reg(Class::B32));
    b.push(Inst::Sreg {
        d: c,
        s: Sreg::CtaidX,
    });
    b.push(Inst::Sreg {
        d: n,
        s: Sreg::NtidX,
    });
    b.push(Inst::Sreg {
        d: t,
        s: Sreg::TidX,
    });
    let base = b.reg(Class::B64);
    b.push(Inst::MulWide {
        d: base,
        a: c,
        b: n,
    });
    let t64 = b.cvt(It::U64, It::U32, t);
    b.op2(Op2::Add, It::U64, base, t64)
}

/// The address of entry `i` of `words`-word entries at `base`
fn entry_addr(b: &mut Body, base: Reg, i: Reg, words: u64) -> Reg {
    let off = b.op2(Op2::Mul, It::U64, i, words * 8);
    b.op2(Op2::Add, It::U64, base, off)
}

/// The `w` words at `a`, from memory nothing writes while the kernel runs
fn load_state(b: &mut Body, a: Reg, w: u64) -> Vec<Reg> {
    (0..w)
        .map(|j| b.ld(Space::GlobalNc, Mt::U64, a, 8 * j as i64))
        .collect()
}

fn store_state(b: &mut Body, a: Reg, s: &[Reg]) {
    for (j, &v) in s.iter().enumerate() {
        b.push(Inst::St {
            sp: Space::Global,
            mt: Mt::U64,
            a,
            off: 8 * j as i64,
            v: Src::Reg(v),
        });
    }
}

/// `d = d op v`
fn update(b: &mut Body, op: Op2, t: It, d: Reg, v: impl Into<Src>) {
    b.push(Inst::Op2 {
        op,
        t,
        d,
        a: Src::Reg(d),
        b: v.into(),
    });
}

fn mov(b: &mut Body, d: Reg, v: impl Into<Src>) {
    b.push(Inst::Mov { d, a: v.into() });
}

/// The u64 `a` of the lane whose id is this one's xor `lane`
fn shfl64(b: &mut Body, a: Reg, lane: u32) -> Reg {
    let (lo, hi) = (b.reg(Class::B32), b.reg(Class::B32));
    b.push(Inst::Split { lo, hi, a });
    let (l2, h2) = (b.reg(Class::B32), b.reg(Class::B32));
    b.push(Inst::Shfl { d: l2, a: lo, lane });
    b.push(Inst::Shfl { d: h2, a: hi, lane });
    let d = b.reg(Class::B64);
    b.push(Inst::Join { d, lo: l2, hi: h2 });
    d
}

/// Warp-reduces the four counters and adds them into stats[0..4] from lane 0; every lane of
/// the warp must reach this, so callers guard work with branches around it, never a return
fn flush(b: &mut Body, stats: Reg, counts: [Reg; 4]) {
    let [a, g, c, e] = counts;
    for o in [16, 8, 4, 2, 1] {
        for (r, op) in [(a, Op2::Add), (g, Op2::Add), (c, Op2::Add), (e, Op2::Or)] {
            let x = shfl64(b, r, o);
            update(b, op, It::U64, r, x);
        }
    }
    let t = b.reg(Class::B32);
    b.push(Inst::Sreg {
        d: t,
        s: Sreg::TidX,
    });
    let lane = b.op2(Op2::And, It::U32, t, 31);
    let not0 = b.setp(Cmp::Ne, It::U32, lane, 0);
    let done = b.label();
    b.branch(not0, true, done);
    for (k, (r, op)) in [
        (a, Atom::Add),
        (g, Atom::Add),
        (c, Atom::Add),
        (e, Atom::Or),
    ]
    .into_iter()
    .enumerate()
    {
        let d = b.reg(Class::B64);
        b.push(Inst::Atom {
            op,
            d,
            a: stats,
            off: 8 * k as i64,
            b: Src::Reg(r),
            c: None,
        });
    }
    b.place(done);
}

/// Adds a thread's lowest failed-invariant code to stats[4] as `u32::MAX - inv`, so the most
/// of them is the lowest code and zero means none
fn flush_inv(b: &mut Body, stats: Reg, inv: Reg) {
    let none = b.setp(Cmp::Eq, It::U32, inv, 0);
    let done = b.label();
    b.branch(none, true, done);
    let key = b.op2(Op2::Sub, It::U32, 0xffff_ffffu64, inv);
    let key = b.cvt(It::U64, It::U32, key);
    let d = b.reg(Class::B64);
    b.push(Inst::Atom {
        op: Atom::Max,
        d,
        a: stats,
        off: 32,
        b: Src::Reg(key),
        c: None,
    });
    b.place(done);
}

/// The sink of a seed or expand kernel, its counters zero
fn sink_regs(b: &mut Body, ctx: Vec<Reg>) -> SinkRegs {
    let zero64 = |b: &mut Body| b.imm(Class::B64, 0);
    SinkRegs {
        ctx,
        gen_all: zero64(b),
        gen_in: zero64(b),
        added: zero64(b),
        err: zero64(b),
        inv: b.imm(Class::B32, 0),
    }
}

/// `bits` low bits set, all 64 for 64 or more
fn mask(b: &mut Body, bits: Reg) -> Reg {
    let one = b.imm(Class::B64, 1);
    let sh = b.op2(Op2::Shl, It::U64, one, bits);
    let m = b.op2(Op2::Sub, It::U64, sh, 1);
    let all = b.setp(Cmp::Ge, It::U32, bits, 64);
    b.selp(It::U64, u64::MAX, m, all)
}

/// The compact set's geometry for `nb` buckets, as cset::Geo::new: (rbits, wbits, per)
fn geo(b: &mut Body, nb: Reg) -> (Reg, Reg, Reg) {
    let lz = b.op1(Op1::Clz, It::U64, nb);
    let k = b.op2(Op2::Sub, It::U32, 63, lz);
    let narrow = b.op2(Op2::Sub, It::U32, 64, k);
    let wide = b.setp(Cmp::Ge, It::U64, nb, CSET_WIDE_NB);
    let rbits = b.selp(It::U32, CSET_WIDE_BITS - 4, narrow, wide);
    let wbits = b.op2(Op2::Add, It::U32, rbits, 4);
    let per = b.op2(Op2::Div, It::U32, CSET_ENTRY_BITS, wbits);
    (rbits, wbits, per)
}

fn cset_mix(b: &mut Body, x: Reg) -> Reg {
    let s = b.op2(Op2::Shr, It::U64, x, 33);
    let x = b.op2(Op2::Xor, It::U64, x, s);
    let x = b.op2(Op2::Mul, It::U64, x, 0xff51_afd7_ed55_8ccd);
    let s = b.op2(Op2::Shr, It::U64, x, 33);
    let x = b.op2(Op2::Xor, It::U64, x, s);
    let x = b.op2(Op2::Mul, It::U64, x, 0xc4ce_b9fe_1a85_ec53);
    let s = b.op2(Op2::Shr, It::U64, x, 33);
    b.op2(Op2::Xor, It::U64, x, s)
}

/// `((fp >> 32) * n) >> 32`, the start slot of `fp` among `n`, n <= 2^32
fn slot_of(b: &mut Body, fp: Reg, n: impl Into<Src>) -> Reg {
    let hi = b.op2(Op2::Shr, It::U64, fp, 32);
    let p = b.op2(Op2::Mul, It::U64, hi, n);
    b.op2(Op2::Shr, It::U64, p, 32)
}

/// `h + d`, wrapped past `nb`
fn cset_step(b: &mut Body, nb: Reg, h: Reg, d: impl Into<Src>) -> Reg {
    let j = b.op2(Op2::Add, It::U64, h, d);
    let over = b.setp(Cmp::Ge, It::U64, j, nb);
    let less = b.op2(Op2::Sub, It::U64, j, nb);
    b.selp(It::U64, less, j, over)
}

/// The remainder, home bucket and alternative bucket of `fp`
fn cset_homes(b: &mut Body, nb: Reg, rbits: Reg, fp: Reg) -> (Reg, Reg, Reg) {
    let m = mask(b, rbits);
    let rem = b.op2(Op2::And, It::U64, fp, m);
    let h1 = slot_of(b, fp, nb);
    let mix = cset_mix(b, rem);
    let nb1 = b.op2(Op2::Sub, It::U64, nb, 1);
    let off = slot_of(b, mix, nb1);
    let off = b.op2(Op2::Add, It::U64, off, 1);
    let h2 = cset_step(b, nb, h1, off);
    (rem, h1, h2)
}

/// `(rem << 4) | (c << 3) | d`
fn cset_entry(b: &mut Body, rem: Reg, c: impl Into<Src>, d: impl Into<Src>) -> Reg {
    let r = b.op2(Op2::Shl, It::U64, rem, 4);
    let c = b.op2(Op2::Shl, It::U64, c, 3);
    let x = b.op2(Op2::Or, It::U64, r, c);
    b.op2(Op2::Or, It::U64, x, d)
}

/// A device function of `params` registers of `classes`, its body empty
fn func(name: &str, classes: &[Class], ret: Option<Class>) -> (Function, Vec<Reg>, Option<Reg>) {
    let mut body = Body::default();
    let params: Vec<Reg> = classes.iter().map(|&c| body.reg(c)).collect();
    let ret = ret.map(|c| body.reg(c));
    let f = Function {
        name: name.to_string(),
        kind: Kind::Func {
            params: params.clone(),
            rets: ret.into_iter().collect(),
        },
        body,
    };
    (f, params, ret)
}

/// Returns `v` from a function whose return register is `ret`
fn ret_with(b: &mut Body, ret: Reg, v: impl Into<Src>) {
    mov(b, ret, v);
    b.push(Inst::Ret);
}

impl Kernels<'_, '_> {
    /// A device function of the state's words computing the model's `model_fn` of it
    fn state_fn(&self, data: &mut DataSet, name: &str, model_fn: &str, ret: Class) -> R<Function> {
        let w = self.w as usize;
        let (mut f, params, r) = func(name, &vec![Class::B64; w], Some(ret));
        let ret = r.expect("a return register");
        let b = &mut f.body;
        let state = Val::Agg(params.iter().map(|&p| Val::S(p)).collect());
        let v = translate(self.cx, data, b, self.cx.func(model_fn)?, vec![state], None)?;
        if let Val::S(v) = v {
            ret_with(b, ret, v);
        } else {
            return Err(format!("{model_fn} returns no scalar"));
        }
        Ok(f)
    }

    /// `ws_emit(table, cap, next, next_len, next_cap, words...)`: the emit path of bfs.cuh's
    /// DevSink. Returns 1 for a new state, error bits from bit 8, and the state's failed
    /// invariant code in the high word
    fn emit_fn(&self) -> Function {
        let w = self.w as usize;
        let mut classes = vec![Class::B64; 5];
        classes.extend(vec![Class::B64; w]);
        let (mut f, p, r) = func(EMIT_FN, &classes, Some(Class::B64));
        let ret = r.expect("a return register");
        let b = &mut f.body;
        let [table, cap, next, next_len, next_cap] = [p[0], p[1], p[2], p[3], p[4]];
        let s = p[5..].to_vec();
        let fp = b
            .call(FINGERPRINT_FN, Some(Class::B64), s.clone())
            .expect("a return register");

        // insert, as bfs.cuh's ws_insert
        let i = slot_of(b, fp, cap);
        let i = b.copy(i);
        let probes = b.imm(Class::B32, 0);
        let (top, next_slot, full, present, added) =
            (b.label(), b.label(), b.label(), b.label(), b.label());
        b.place(top);
        let out = b.setp(Cmp::Ge, It::U32, probes, MAX_PROBE);
        b.branch(out, true, full);
        let at = entry_addr(b, table, i, 1);
        let cur = b.reg(Class::B64);
        b.push(Inst::LdRelaxed {
            d: cur,
            a: at,
            off: 0,
        });
        let same = b.setp(Cmp::Eq, It::U64, cur, fp);
        b.branch(same, true, present);
        let taken = b.setp(Cmp::Ne, It::U64, cur, 0);
        b.branch(taken, true, next_slot);
        let seen = b.reg(Class::B64);
        b.push(Inst::Atom {
            op: Atom::Cas,
            d: seen,
            a: at,
            off: 0,
            b: Src::Imm(0),
            c: Some(Src::Reg(fp)),
        });
        let won = b.setp(Cmp::Eq, It::U64, seen, 0);
        b.branch(won, true, added);
        let same = b.setp(Cmp::Eq, It::U64, seen, fp);
        b.branch(same, true, present);
        b.place(next_slot);
        update(b, Op2::Add, It::U64, i, 1);
        let wrap = b.setp(Cmp::Eq, It::U64, i, cap);
        b.push(Inst::Selp {
            t: It::U64,
            d: i,
            a: Src::Imm(0),
            b: Src::Reg(i),
            p: wrap,
        });
        update(b, Op2::Add, It::U32, probes, 1);
        b.goto(top);
        b.place(full);
        ret_with(b, ret, ERR_TABLE_FULL << 8);
        b.place(present);
        ret_with(b, ret, 0);

        // a new state: its invariants, then the next frontier
        b.place(added);
        let c = b
            .call(INVARIANTS_FN, Some(Class::B32), s.clone())
            .expect("a return register");
        let failed = b.setp(Cmp::Ne, It::U32, c, 0);
        let err = b.selp(It::U64, ERR_INVARIANT, 0, failed);
        let k = b.reg(Class::B64);
        b.push(Inst::Atom {
            op: Atom::Add,
            d: k,
            a: next_len,
            off: 0,
            b: Src::Imm(1),
            c: None,
        });
        let (over, done) = (b.label(), b.label());
        let fits = b.setp(Cmp::Lt, It::U64, k, next_cap);
        b.branch(fits, false, over);
        let at = entry_addr(b, next, k, self.w);
        store_state(b, at, &s);
        b.goto(done);
        b.place(over);
        update(b, Op2::Or, It::U64, err, ERR_FRONTIER_FULL);
        b.place(done);
        let c64 = b.cvt(It::U64, It::U32, c);
        let hi = b.op2(Op2::Shl, It::U64, c64, 32);
        let e = b.op2(Op2::Shl, It::U64, err, 8);
        let v = b.op2(Op2::Or, It::U64, hi, e);
        let v = b.op2(Op2::Or, It::U64, v, 1);
        ret_with(b, ret, v);
        f
    }

    /// The seed and expand kernels' parameters
    const LEVEL: [&'static str; 8] = [
        "p_cur",
        "p_n",
        "p_next",
        "p_next_len",
        "p_next_cap",
        "p_table",
        "p_cap",
        "p_stats",
    ];
    const LEVEL_PTRS: [bool; 8] = [true, false, true, true, false, true, false, true];

    /// The sink and the level kernels' parameters: (cur, n, sink, stats)
    fn level_prologue(b: &mut Body) -> (Reg, Reg, SinkRegs, Reg) {
        let p = params(b, &Self::LEVEL, &Self::LEVEL_PTRS);
        let [cur, n, next, next_len, next_cap, table, cap, stats] =
            [p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]];
        let sink = sink_regs(b, vec![table, cap, next, next_len, next_cap]);
        (cur, n, sink, stats)
    }

    fn level_epilogue(b: &mut Body, sink: &SinkRegs, stats: Reg) {
        flush(b, stats, [sink.gen_all, sink.gen_in, sink.added, sink.err]);
        flush_inv(b, stats, sink.inv);
        b.push(Inst::Ret);
    }

    /// Emits the state at `a` into the sink
    fn emit_at(&self, b: &mut Body, sink: &SinkRegs, a: Reg) {
        let s = load_state(b, a, self.w);
        let mut args = sink.ctx.clone();
        args.extend(s);
        let r = b
            .call(EMIT_FN, Some(Class::B64), args)
            .expect("a return register");
        emit_result(b, sink, r);
    }

    /// `ws_seed`: inserts the initial states in `cur`, one a thread, and appends the new ones
    /// to `next`
    fn seed(&self) -> Function {
        let mut b = Body::default();
        let (cur, n, sink, stats) = Self::level_prologue(&mut b);
        let t = tid(&mut b);
        let done = b.label();
        let out = b.setp(Cmp::Ge, It::U64, t, n);
        b.branch(out, true, done);
        let a = entry_addr(&mut b, cur, t, self.w);
        self.emit_at(&mut b, &sink, a);
        b.place(done);
        Self::level_epilogue(&mut b, &sink, stats);
        entry("ws_seed", &Self::LEVEL, b)
    }

    /// `ws_seed` under SYMMETRY: inserts the initial states on one thread, in Init's order, as
    /// TLC keeps the first state Init lists for an orbit
    fn ordered_seed(&self) -> Function {
        let mut b = Body::default();
        let (cur, n, sink, stats) = Self::level_prologue(&mut b);
        let t = tid(&mut b);
        let done = b.label();
        let other = b.setp(Cmp::Ne, It::U64, t, 0);
        b.branch(other, true, done);
        let i = b.imm(Class::B64, 0);
        let top = b.label();
        b.place(top);
        let end = b.setp(Cmp::Ge, It::U64, i, n);
        b.branch(end, true, done);
        let a = entry_addr(&mut b, cur, i, self.w);
        self.emit_at(&mut b, &sink, a);
        update(&mut b, Op2::Add, It::U64, i, 1);
        b.goto(top);
        b.place(done);
        Self::level_epilogue(&mut b, &sink, stats);
        entry("ws_seed", &Self::LEVEL, b)
    }

    /// `ws_expand`: expands every state of `cur` (one BFS level) into `next`, the model's
    /// `successors` inlined
    fn expand(&self, data: &mut DataSet) -> R<Function> {
        let mut b = Body::default();
        let (cur, n, sink, stats) = Self::level_prologue(&mut b);
        let t = tid(&mut b);
        let done = b.label();
        let out = b.setp(Cmp::Ge, It::U64, t, n);
        b.branch(out, true, done);
        let a = entry_addr(&mut b, cur, t, self.w);
        let s = load_state(&mut b, a, self.w);
        let state = Val::Agg(s.iter().map(|&r| Val::S(r)).collect());
        let f = self.cx.func("successors")?;
        let count = translate(self.cx, data, &mut b, f, vec![state], Some(&sink))?;
        if self.check_deadlock {
            let Val::S(count) = count else {
                return Err("successors returns no count".into());
            };
            let none = b.setp(Cmp::Eq, It::U32, count, 0);
            let flag = b.selp(It::U64, ERR_DEADLOCK, 0, none);
            update(&mut b, Op2::Or, It::U64, sink.err, flag);
        }
        b.place(done);
        Self::level_epilogue(&mut b, &sink, stats);
        Ok(entry("ws_expand", &Self::LEVEL, b))
    }

    /// `ws_fingerprints`: each state's fingerprint, for a host that keeps the visited set
    /// itself (--spill)
    fn fingerprints(&self) -> Function {
        const P: [&str; 3] = ["p_states", "p_n", "p_out"];
        let mut b = Body::default();
        let p = params(&mut b, &P, &[true, false, true]);
        let t = tid(&mut b);
        let done = b.label();
        let out = b.setp(Cmp::Ge, It::U64, t, p[1]);
        b.branch(out, true, done);
        let a = entry_addr(&mut b, p[0], t, self.w);
        let s = load_state(&mut b, a, self.w);
        let fp = b
            .call(FINGERPRINT_FN, Some(Class::B64), s)
            .expect("a return register");
        let at = entry_addr(&mut b, p[2], t, 1);
        store_state(&mut b, at, &[fp]);
        b.place(done);
        b.push(Inst::Ret);
        entry("ws_fingerprints", &P, b)
    }

    /// `ws_filter`: appends each candidate the compact set lacks to `next`
    fn filter(&self) -> Function {
        const P: [&str; 8] = [
            "p_cand",
            "p_n",
            "p_next",
            "p_next_len",
            "p_next_cap",
            "p_set",
            "p_nb",
            "p_stats",
        ];
        let mut b = Body::default();
        let p = params(
            &mut b,
            &P,
            &[true, false, true, true, false, true, false, true],
        );
        let [cand, n, next, next_len, next_cap, set, nb, stats] =
            [p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]];
        let zero = b.imm(Class::B64, 0);
        let zero2 = b.imm(Class::B64, 0);
        let added = b.imm(Class::B64, 0);
        let err = b.imm(Class::B64, 0);
        let t = tid(&mut b);
        let done = b.label();
        let out = b.setp(Cmp::Ge, It::U64, t, n);
        b.branch(out, true, done);
        let a = entry_addr(&mut b, cand, t, self.w);
        let s = load_state(&mut b, a, self.w);
        let fp = b
            .call(FINGERPRINT_FN, Some(Class::B64), s.clone())
            .expect("a return register");
        let has = b
            .call(CSET_HAS_FN, Some(Class::B32), vec![set, nb, fp])
            .expect("a return register");
        let seen = b.setp(Cmp::Ne, It::U32, has, 0);
        b.branch(seen, true, done);
        set_to(&mut b, added, 1);
        let k = b.reg(Class::B64);
        b.push(Inst::Atom {
            op: Atom::Add,
            d: k,
            a: next_len,
            off: 0,
            b: Src::Imm(1),
            c: None,
        });
        let over = b.label();
        let fits = b.setp(Cmp::Lt, It::U64, k, next_cap);
        b.branch(fits, false, over);
        let at = entry_addr(&mut b, next, k, self.w);
        store_state(&mut b, at, &s);
        b.goto(done);
        b.place(over);
        set_to(&mut b, err, ERR_FRONTIER_FULL);
        b.place(done);
        flush(&mut b, stats, [zero, zero2, added, err]);
        b.push(Inst::Ret);
        entry("ws_filter", &P, b)
    }

    /// `ws_vinsert`: adds every state of `cur`, each new and distinct, to the compact set
    fn vinsert(&self) -> Function {
        const P: [&str; 5] = ["p_cur", "p_n", "p_set", "p_nb", "p_stats"];
        let mut b = Body::default();
        let p = params(&mut b, &P, &[true, false, true, false, true]);
        let [cur, n, set, nb, stats] = [p[0], p[1], p[2], p[3], p[4]];
        let lost = b.imm(Class::B64, 0);
        let zero = b.imm(Class::B64, 0);
        let zero2 = b.imm(Class::B64, 0);
        let err = b.imm(Class::B64, 0);
        let t = tid(&mut b);
        let done = b.label();
        let out = b.setp(Cmp::Ge, It::U64, t, n);
        b.branch(out, true, done);
        let a = entry_addr(&mut b, cur, t, self.w);
        let s = load_state(&mut b, a, self.w);
        let fp = b
            .call(FINGERPRINT_FN, Some(Class::B64), s)
            .expect("a return register");
        let ok = b
            .call(CSET_ADD_FN, Some(Class::B32), vec![set, nb, fp])
            .expect("a return register");
        let added = b.setp(Cmp::Ne, It::U32, ok, 0);
        b.branch(added, true, done);
        set_to(&mut b, lost, 1);
        set_to(&mut b, err, ERR_SET_FULL);
        b.place(done);
        flush(&mut b, stats, [lost, zero, zero2, err]);
        b.push(Inst::Ret);
        entry("ws_vinsert", &P, b)
    }

    /// `ws_cset_has(set, nb, fp)`: whether the compact set holds `fp`, 1 or 0; no insert may
    /// run concurrently
    fn cset_has_fn(&self) -> Function {
        let (mut f, p, r) = func(
            CSET_HAS_FN,
            &[Class::B64, Class::B64, Class::B64],
            Some(Class::B32),
        );
        let ret = r.expect("a return register");
        let b = &mut f.body;
        let [set, nb, fp] = [p[0], p[1], p[2]];
        let (rbits, wbits, per) = geo(b, nb);
        let (rem, h1, h2) = cset_homes(b, nb, rbits, fp);
        let m = mask(b, wbits);
        let found = b.label();
        for c in 0..2u64 {
            let h = if c == 0 { h1 } else { h2 };
            let d = b.imm(Class::B64, 0);
            let (top, chain_end) = (b.label(), b.label());
            b.place(top);
            let past = b.setp(Cmp::Gt, It::U64, d, CSET_MAX_D);
            b.branch(past, true, chain_end);
            let j = cset_step(b, nb, h, d);
            let at = entry_addr(b, set, j, CSET_WORDS);
            let words: Vec<Reg> = (0..CSET_WORDS)
                .map(|k| b.ld(Space::Global, Mt::U64, at, 8 * k as i64))
                .collect();
            let n = b.op2(Op2::Shr, It::U64, words[7], CSET_COUNT_SHIFT);
            let n = b.cvt(It::U32, It::U64, n);
            let upto = b.op2(Op2::Min, It::U32, n, per);
            let want = cset_entry(b, rem, c, d);
            scan(b, &words, wbits, upto, want, m, found);
            // nothing of this chain lies past a bucket that is not full
            let short = b.setp(Cmp::Lt, It::U32, n, per);
            b.branch(short, true, chain_end);
            update(b, Op2::Add, It::U64, d, 1);
            b.goto(top);
            b.place(chain_end);
        }
        ret_with(b, ret, 0);
        b.place(found);
        ret_with(b, ret, 1);
        f
    }

    /// `ws_cset_add(set, nb, fp)`: adds `fp`, absent from the set and distinct from every
    /// concurrent insert; 0 when the set is full along its chains, else 1
    fn cset_add_fn(&self) -> Function {
        let (mut f, p, r) = func(
            CSET_ADD_FN,
            &[Class::B64, Class::B64, Class::B64],
            Some(Class::B32),
        );
        let ret = r.expect("a return register");
        let b = &mut f.body;
        let [set, nb, fp] = [p[0], p[1], p[2]];
        let (rbits, wbits, per) = geo(b, nb);
        let (rem, h1, h2) = cset_homes(b, nb, rbits, fp);
        let count_of = |b: &mut Body, h: Reg| {
            let at = entry_addr(b, set, h, CSET_WORDS);
            let w7 = b.reg(Class::B64);
            b.push(Inst::LdRelaxed {
                d: w7,
                a: at,
                off: 56,
            });
            let n = b.op2(Op2::Shr, It::U64, w7, CSET_COUNT_SHIFT);
            b.cvt(It::U32, It::U64, n)
        };
        let c1 = count_of(b, h1);
        let c2 = count_of(b, h2);
        // the lighter of the two buckets first, which keeps chains short at high load
        let lighter = b.setp(Cmp::Lt, It::U32, c2, c1);
        let first = b.selp(It::U64, 1, 0, lighter);
        let d = b.imm(Class::B64, 0);
        let (top, full) = (b.label(), b.label());
        b.place(top);
        let past = b.setp(Cmp::Gt, It::U64, d, CSET_MAX_D);
        b.branch(past, true, full);
        for kk in 0..2u64 {
            let c = b.op2(Op2::Xor, It::U64, first, kk);
            let is_h1 = b.setp(Cmp::Eq, It::U64, c, 0);
            let h = b.selp(It::U64, h1, h2, is_h1);
            let j = cset_step(b, nb, h, d);
            let bucket = entry_addr(b, set, j, CSET_WORDS);

            // claim the bucket's next free entry, as ws_cset_claim
            let cur = b.reg(Class::B64);
            b.push(Inst::LdRelaxed {
                d: cur,
                a: bucket,
                off: 56,
            });
            let (retry, claimed, no_room) = (b.label(), b.label(), b.label());
            b.place(retry);
            let n = b.op2(Op2::Shr, It::U64, cur, CSET_COUNT_SHIFT);
            let n = b.cvt(It::U32, It::U64, n);
            let fullb = b.setp(Cmp::Ge, It::U32, n, per);
            b.branch(fullb, true, no_room);
            let bumped = b.op2(Op2::Add, It::U64, cur, 1u64 << CSET_COUNT_SHIFT);
            let seen = b.reg(Class::B64);
            b.push(Inst::Atom {
                op: Atom::Cas,
                d: seen,
                a: bucket,
                off: 56,
                b: Src::Reg(cur),
                c: Some(Src::Reg(bumped)),
            });
            let won = b.setp(Cmp::Eq, It::U64, seen, cur);
            b.branch(won, true, claimed);
            mov(b, cur, seen);
            b.goto(retry);

            // entry n of the bucket: write it in with atomic ors
            b.place(claimed);
            let e = cset_entry(b, rem, c, d);
            let pbits = b.op2(Op2::Mul, It::U32, n, wbits);
            let lo = b.op2(Op2::Shr, It::U32, pbits, 6);
            let sh = b.op2(Op2::And, It::U32, pbits, 63);
            let lo64 = b.cvt(It::U64, It::U32, lo);
            let word = entry_addr(b, bucket, lo64, 1);
            let low = b.op2(Op2::Shl, It::U64, e, sh);
            let x = b.reg(Class::B64);
            b.push(Inst::Atom {
                op: Atom::Or,
                d: x,
                a: word,
                off: 0,
                b: Src::Reg(low),
                c: None,
            });
            let end = b.op2(Op2::Add, It::U32, sh, wbits);
            let fits = b.setp(Cmp::Le, It::U32, end, 64);
            let ok = b.label();
            b.branch(fits, true, ok);
            let back = b.op2(Op2::Sub, It::U32, 64, sh);
            let hi = b.op2(Op2::Shr, It::U64, e, back);
            let zero = b.setp(Cmp::Eq, It::U64, hi, 0);
            b.branch(zero, true, ok);
            let y = b.reg(Class::B64);
            b.push(Inst::Atom {
                op: Atom::Or,
                d: y,
                a: word,
                off: 8,
                b: Src::Reg(hi),
                c: None,
            });
            b.place(ok);
            ret_with(b, ret, 1);
            b.place(no_room);
        }
        update(b, Op2::Add, It::U64, d, 1);
        b.goto(top);
        b.place(full);
        ret_with(b, ret, 0);
        f
    }
}

fn set_to(b: &mut Body, d: Reg, v: u64) {
    mov(b, d, Src::Imm(v));
}

/// Branches to `found` when `want` is among the first `upto` entries of `wbits` bits in the
/// bucket's `words`, as bfs.cuh's ws_cset_scan; walking the words in a fixed order keeps
/// every word index constant, so the words stay in registers
fn scan(b: &mut Body, words: &[Reg], wbits: Reg, upto: Reg, want: Reg, m: Reg, found: u32) {
    let i = b.imm(Class::B32, 0);
    let p = b.imm(Class::B32, 0);
    let zero = b.imm(Class::B64, 0);
    for k in 0..CSET_WORDS as usize {
        let lo = words[k];
        let hi = if k + 1 < words.len() {
            words[k + 1]
        } else {
            zero
        };
        let end = (k as u64 + 1) * 64;
        for _ in 0..CSET_PER_WORD {
            let skip = b.label();
            let more = b.setp(Cmp::Lt, It::U32, i, upto);
            let here = b.setp(Cmp::Lt, It::U32, p, end);
            let go = b.plogic(PLogic::And, more, here);
            b.branch(go, false, skip);
            let sh = b.op2(Op2::Sub, It::U32, p, k as u64 * 64);
            let v = b.op2(Op2::Shr, It::U64, lo, sh);
            // an entry that runs into the next word, sh > 0 here since an entry is at most
            // 64 bits
            let end_bit = b.op2(Op2::Add, It::U32, sh, wbits);
            let spans = b.setp(Cmp::Gt, It::U32, end_bit, 64);
            let back = b.op2(Op2::Sub, It::U32, 64, sh);
            let top = b.op2(Op2::Shl, It::U64, hi, back);
            let joined = b.op2(Op2::Or, It::U64, v, top);
            let v = b.selp(It::U64, joined, v, spans);
            let v = b.op2(Op2::And, It::U64, v, m);
            let hit = b.setp(Cmp::Eq, It::U64, v, want);
            b.branch(hit, true, found);
            update(b, Op2::Add, It::U32, i, 1);
            update(b, Op2::Add, It::U32, p, wbits);
            b.place(skip);
        }
    }
}

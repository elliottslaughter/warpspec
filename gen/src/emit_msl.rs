//! Lowering a generated model to MSL for the Metal backend (metal/)
//!
//! The generator writes its model as Rust text (`emit.rs`); nothing target-neutral sits below
//! that text, so this module parses it with syn and lowers its device subset, every item
//! outside the host-only `trace` and `live` modules, to MSL in the shape
//! metal/msl/bfs.metal expects: `successors`, `invariants_hold`, `fingerprint` and
//! `CHECK_DEADLOCK`, over `State = array<ulong, WS_W>`. The facts the host needs (Init's
//! states, the invariants' names, words per state) go into a JSON object that
//! `warpspec_metal::ModelMeta` reads.
//!
//! The lowering keeps Rust's integer semantics where MSL's differ: signed `+ - *` wrap
//! through unsigned helpers, shifts by a non-constant amount mask it as Rust's release
//! builds do, every binary expression is parenthesized (Rust ranks `&` above `==`, C++ below),
//! and an unsuffixed literal takes the type its context gives it, found for untyped `let`s
//! by a first inference pass over each function. Labeled blocks become `return`s when they
//! are a function's value and immediately invoked lambdas elsewhere. Any construct outside
//! the subset is an error, so a model lowers faithfully or not at all
//!
//! This file depends only on syn and serde_json, so metal/'s tests include it by path to
//! lower the checked-in models without the TLA+ front end

use std::collections::HashMap;
use std::fmt::Write as _;

use syn::{
    BinOp, Block, Expr, ExprBlock, ExprIf, ExprMatch, FnArg, GenericParam, Item, ItemConst, ItemFn,
    Lit, Pat, ReturnType, Stmt, Type, UnOp,
};

/// A model lowered to MSL, and the facts about it the host reads
pub struct Lowered {
    pub msl: String,
    pub meta: serde_json::Value,
}

type R<T> = Result<T, String>;

/// Lowers the generated model `src` (the generator's Rust output), named `name` in reports
pub fn lower(src: &str, name: &str) -> R<Lowered> {
    let file = syn::parse_file(src).map_err(|e| format!("parse the generated model: {e}"))?;
    let mut m = Module::default();
    m.collect(&file)?;
    let msl = m.emit(&file)?;
    let meta = serde_json::json!({
        "name": name,
        "words": m.words,
        "init": m.init,
        "init_generated": m.int_const("INIT_GENERATED")?,
        "check_deadlock": m.bool_const("CHECK_DEADLOCK")?,
        "invariant_names": m.invariant_names,
        "inv_eval_error": m.int_const("INV_EVAL_ERROR")?,
        "inv_overflow": m.int_const("INV_OVERFLOW")?,
        "live": m.live,
        // under SYMMETRY the generator canonicalizes fingerprints with `canon`
        "symmetry": file
            .items
            .iter()
            .any(|i| matches!(i, syn::Item::Fn(f) if f.sig.ident == "canon")),
    });
    Ok(Lowered { msl, meta })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Int {
    I8,
    I16,
    I32,
    I64,
    Isize,
    U8,
    U16,
    U32,
    U64,
    Usize,
}

impl Int {
    fn from_name(s: &str) -> Option<Self> {
        Some(match s {
            "i8" => Self::I8,
            "i16" => Self::I16,
            "i32" => Self::I32,
            "i64" => Self::I64,
            "isize" => Self::Isize,
            "u8" => Self::U8,
            "u16" => Self::U16,
            "u32" => Self::U32,
            "u64" => Self::U64,
            "usize" => Self::Usize,
            _ => return None,
        })
    }

    fn signed(self) -> bool {
        matches!(
            self,
            Self::I8 | Self::I16 | Self::I32 | Self::I64 | Self::Isize
        )
    }

    fn bits(self) -> u32 {
        match self {
            Self::I8 | Self::U8 => 8,
            Self::I16 | Self::U16 => 16,
            Self::I32 | Self::U32 => 32,
            Self::I64 | Self::Isize | Self::U64 | Self::Usize => 64,
        }
    }

    fn msl(self) -> &'static str {
        match self {
            Self::I8 => "char",
            Self::I16 => "short",
            Self::I32 => "int",
            Self::I64 | Self::Isize => "long",
            Self::U8 => "uchar",
            Self::U16 => "ushort",
            Self::U32 => "uint",
            Self::U64 | Self::Usize => "ulong",
        }
    }

    fn min(self) -> i128 {
        if self.signed() {
            -(1i128 << (self.bits() - 1))
        } else {
            0
        }
    }

    fn max(self) -> i128 {
        if self.signed() {
            (1i128 << (self.bits() - 1)) - 1
        } else {
            (1i128 << self.bits()) - 1
        }
    }

    /// `v` as a literal of this type
    fn lit(self, v: i128) -> R<String> {
        if v < self.min() || v > self.max() {
            return Err(format!("literal {v} is out of range for {self:?}"));
        }
        Ok(match self {
            Self::U64 | Self::Usize => format!("{v}ul"),
            Self::U32 => format!("{v}u"),
            Self::U8 | Self::U16 => format!("{}({v}u)", self.msl()),
            // the most negative value has no positive literal to negate
            Self::I64 | Self::Isize if v == self.min() => "(-9223372036854775807l - 1l)".into(),
            Self::I64 | Self::Isize => format!("{v}l"),
            Self::I32 if v == self.min() => "(-2147483647 - 1)".into(),
            Self::I32 => format!("{v}"),
            Self::I8 | Self::I16 => format!("{}({v})", self.msl()),
        })
    }

    /// `v` wrapped to this type, as `as` would leave it
    fn wrap(self, v: i128) -> i128 {
        let m = (1i128 << self.bits()) - 1;
        let u = v & m;
        if self.signed() && u > self.max() {
            u - (1i128 << self.bits())
        } else {
            u
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Ty {
    Bool,
    Int(Int),
    Array(Box<Ty>, u64),
    Tuple(Vec<Ty>),
    Unit,
    /// A reference, mutable or not
    Ref(Box<Ty>, bool),
    /// The generic `S: Sink` parameter of `successors`
    Sink,
    /// The empty `Params` struct, whose parameters and arguments are dropped
    Params,
    /// An unsuffixed integer literal, typed by its context
    Lit,
    /// The integer type of an untyped `let`, found by the inference pass
    Var(usize),
}

impl Ty {
    fn deref(&self) -> &Ty {
        match self {
            Ty::Ref(t, _) => t.deref(),
            t => t,
        }
    }

    fn int(&self) -> Option<Int> {
        match self.deref() {
            Ty::Int(i) => Some(*i),
            _ => None,
        }
    }
}

/// A program-scope constant
#[derive(Clone, Debug)]
struct Const {
    ty: Ty,
    /// Its value, for integers
    value: Option<i128>,
}

/// A function's signature: its parameters (Params dropped), return type and whether it
/// takes the generic sink
#[derive(Clone, Debug)]
struct Sig {
    params: Vec<Ty>,
    /// Whether each Rust parameter is kept, by position; Params arguments are dropped
    keep: Vec<bool>,
    ret: Ty,
    generic: bool,
}

/// Items the device code doesn't use, or that the Metal kernels provide themselves
const SKIP_FNS: &[&str] = &["load", "store", "successors_inline", "slot_of"];

/// Whether an item belongs to the checks TLC makes on the states and steps CONSTRAINT or
/// ACTION_CONSTRAINT prunes. The Metal driver does not make them, as the default CUDA build
/// does not (`warpspec_gpu_pruned_checks`), so they are dropped with each
/// `if S::PRUNED && ..` that calls them, and the model lowers as it did before they existed
fn pruned_check(name: &str) -> bool {
    matches!(
        name,
        "pruned" | "INIT_PRUNED" | "PRUNED_PROPERTY" | "PRUNED_TRUNCATED"
    ) || name
        .strip_prefix("pruned_")
        .is_some_and(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `cond` is `S::PRUNED && ..`, which holds only for a sink that asks for the checks
/// on pruned successors, which the Metal kernels never do
fn asks_pruned(cond: &Expr) -> bool {
    match cond {
        Expr::Binary(b) if matches!(b.op, BinOp::And(_)) => asks_pruned(&b.left),
        Expr::Path(p) => {
            let segs: Vec<String> = p
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            segs == ["S", "PRUNED"]
        }
        _ => false,
    }
}

#[derive(Default)]
struct Module {
    words: u64,
    consts: HashMap<String, Const>,
    fns: HashMap<String, Sig>,
    tuples: Vec<Vec<Ty>>,
    init: Vec<u64>,
    invariant_names: Vec<String>,
    live: bool,
    /// Integer and bool constants the metadata reads, by name
    values: HashMap<String, i128>,
}

/// Whether an item is compiled for the host only: `#[cfg(not(target_arch = "nvptx64"))]`
/// marks the trace and liveness modules, and the device code has no other cfg
fn host_only(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|a| a.path().is_ident("cfg"))
}

fn ident_of(p: &syn::Path) -> Option<String> {
    p.get_ident().map(|i| i.to_string())
}

impl Module {
    fn int_const(&self, name: &str) -> R<i128> {
        self.values
            .get(name)
            .copied()
            .ok_or_else(|| format!("the model has no constant {name}"))
    }

    fn bool_const(&self, name: &str) -> R<bool> {
        self.int_const(name).map(|v| v != 0)
    }

    /// The MSL spelling of `t`
    fn msl_ty(&mut self, t: &Ty) -> R<String> {
        Ok(match t {
            Ty::Bool => "bool".into(),
            Ty::Int(i) => i.msl().into(),
            Ty::Array(e, n) => format!("array<{}, {n}>", self.msl_ty(e)?),
            Ty::Tuple(ts) => self.tuple_name(ts),
            Ty::Unit => "void".into(),
            // the default for a literal or an integer no use pinned down, as in Rust
            Ty::Lit | Ty::Var(_) => "int".into(),
            other => return Err(format!("no MSL type for {other:?}")),
        })
    }

    fn tuple_name(&mut self, ts: &[Ty]) -> String {
        let i = match self.tuples.iter().position(|t| t == ts) {
            Some(i) => i,
            None => {
                self.tuples.push(ts.to_vec());
                self.tuples.len() - 1
            }
        };
        format!("ws_tup{i}")
    }

    /// The type a Rust type names
    fn ty(&self, t: &Type) -> R<Ty> {
        Ok(match t {
            Type::Path(p) => {
                let name = ident_of(&p.path)
                    .ok_or_else(|| format!("unsupported type path {}", quote_ty(t)))?;
                match name.as_str() {
                    "bool" => Ty::Bool,
                    "State" => Ty::Array(Box::new(Ty::Int(Int::U64)), self.words),
                    "Params" => Ty::Params,
                    "S" => Ty::Sink,
                    n => Ty::Int(Int::from_name(n).ok_or_else(|| format!("unsupported type {n}"))?),
                }
            }
            Type::Array(a) => {
                let n = self.eval(&a.len)?;
                Ty::Array(
                    Box::new(self.ty(&a.elem)?),
                    u64::try_from(n).map_err(|_| "negative array length")?,
                )
            }
            Type::Tuple(tt) if tt.elems.is_empty() => Ty::Unit,
            Type::Tuple(tt) => Ty::Tuple(tt.elems.iter().map(|e| self.ty(e)).collect::<R<_>>()?),
            Type::Reference(r) => Ty::Ref(Box::new(self.ty(&r.elem)?), r.mutability.is_some()),
            Type::Paren(p) => self.ty(&p.elem)?,
            other => return Err(format!("unsupported type {}", quote_ty(other))),
        })
    }

    /// The value of an integer constant expression
    fn eval(&self, e: &Expr) -> R<i128> {
        Ok(match e {
            Expr::Lit(l) => match &l.lit {
                Lit::Int(i) => i.base10_parse::<i128>().map_err(|e| e.to_string())?,
                Lit::Bool(b) => i128::from(b.value),
                _ => return Err("non-integer literal in a constant".into()),
            },
            Expr::Paren(p) => self.eval(&p.expr)?,
            Expr::Group(g) => self.eval(&g.expr)?,
            Expr::Unary(u) => match u.op {
                UnOp::Neg(_) => -self.eval(&u.expr)?,
                _ => return Err("unsupported unary operator in a constant".into()),
            },
            Expr::Cast(c) => {
                let v = self.eval(&c.expr)?;
                match self.ty(&c.ty)? {
                    Ty::Int(i) => i.wrap(v),
                    _ => return Err("unsupported cast in a constant".into()),
                }
            }
            Expr::Path(p) => {
                let segs: Vec<String> = p
                    .path
                    .segments
                    .iter()
                    .map(|s| s.ident.to_string())
                    .collect();
                match segs.as_slice() {
                    [n] => self
                        .consts
                        .get(n)
                        .and_then(|c| c.value)
                        .ok_or_else(|| format!("unknown constant {n}"))?,
                    [t, which] => {
                        let i = Int::from_name(t)
                            .ok_or_else(|| format!("unknown path {t}::{which}"))?;
                        match which.as_str() {
                            "MAX" => i.max(),
                            "MIN" => i.min(),
                            _ => return Err(format!("unknown path {t}::{which}")),
                        }
                    }
                    _ => return Err("unsupported path in a constant".into()),
                }
            }
            Expr::Binary(b) => {
                let (l, r) = (self.eval(&b.left)?, self.eval(&b.right)?);
                match b.op {
                    BinOp::Add(_) => l + r,
                    BinOp::Sub(_) => l - r,
                    BinOp::Mul(_) => l * r,
                    BinOp::Div(_) if r != 0 => l / r,
                    BinOp::Rem(_) if r != 0 => l % r,
                    BinOp::Shl(_) if (0..120).contains(&r) => l << r,
                    BinOp::Shr(_) if (0..120).contains(&r) => l >> r,
                    BinOp::BitAnd(_) => l & r,
                    BinOp::BitOr(_) => l | r,
                    BinOp::BitXor(_) => l ^ r,
                    _ => return Err("unsupported operator in a constant".into()),
                }
            }
            _ => return Err("unsupported constant expression".into()),
        })
    }

    /// Reads the constants, signatures and metadata before any code is emitted
    fn collect(&mut self, file: &syn::File) -> R<()> {
        for item in &file.items {
            match item {
                Item::Mod(md) if md.ident == "live" => {
                    for it in md.content.iter().flat_map(|(_, items)| items) {
                        if let Item::Const(c) = it
                            && c.ident == "ON"
                        {
                            self.live = self.eval(&c.expr)? != 0;
                        }
                    }
                }
                Item::Const(c) if !pruned_check(&c.ident.to_string()) => self.collect_const(c)?,
                Item::Fn(f)
                    if !host_only(&f.attrs)
                        && !SKIP_FNS.contains(&f.sig.ident.to_string().as_str())
                        && !pruned_check(&f.sig.ident.to_string()) =>
                {
                    let sig = self.sig(f)?;
                    self.fns.insert(f.sig.ident.to_string(), sig);
                }
                _ => {}
            }
        }
        if self.words == 0 {
            return Err("the model defines no W".into());
        }
        Ok(())
    }

    fn collect_const(&mut self, c: &ItemConst) -> R<()> {
        let name = c.ident.to_string();
        match name.as_str() {
            // Init's states and the names live in the metadata, not the MSL
            "INIT" => {
                let Expr::Array(states) = &*c.expr else {
                    return Err("INIT is not an array".into());
                };
                for s in &states.elems {
                    let Expr::Array(words) = s else {
                        return Err("an INIT state is not an array".into());
                    };
                    for w in &words.elems {
                        self.init.push(
                            u64::try_from(self.eval(w)?).map_err(|_| "INIT word out of range")?,
                        );
                    }
                }
                return Ok(());
            }
            "INVARIANT_NAMES" | "VAR_NAMES" | "SLOT_NAMES" => {
                if name == "INVARIANT_NAMES" {
                    let Expr::Reference(r) = &*c.expr else {
                        return Err("INVARIANT_NAMES is not a slice".into());
                    };
                    let Expr::Array(a) = &*r.expr else {
                        return Err("INVARIANT_NAMES is not a slice".into());
                    };
                    for e in &a.elems {
                        let Expr::Lit(syn::ExprLit {
                            lit: Lit::Str(s), ..
                        }) = e
                        else {
                            return Err("an invariant name is not a string".into());
                        };
                        self.invariant_names.push(s.value());
                    }
                }
                return Ok(());
            }
            _ => {}
        }
        let ty = self.ty(&c.ty)?;
        let value = match &ty {
            Ty::Int(_) | Ty::Bool => Some(self.eval(&c.expr)?),
            _ => None,
        };
        if name == "W" {
            self.words = value
                .and_then(|v| u64::try_from(v).ok())
                .ok_or("W is not a word count")?;
        }
        if let Some(v) = value {
            self.values.insert(name.clone(), v);
        }
        self.consts.insert(name, Const { ty, value });
        Ok(())
    }

    fn sig(&self, f: &ItemFn) -> R<Sig> {
        let generic = f
            .sig
            .generics
            .params
            .iter()
            .any(|g| matches!(g, GenericParam::Type(t) if t.ident == "S"));
        if f.sig.generics.params.len() > usize::from(generic) {
            return Err(format!("{}: unsupported generics", f.sig.ident));
        }
        let mut params = Vec::new();
        let mut keep = Vec::new();
        for a in &f.sig.inputs {
            let FnArg::Typed(pt) = a else {
                return Err(format!("{}: a method", f.sig.ident));
            };
            let t = self.ty(&pt.ty)?;
            let k = t.deref() != &Ty::Params;
            keep.push(k);
            if k {
                params.push(t);
            }
        }
        let ret = match &f.sig.output {
            ReturnType::Default => Ty::Unit,
            ReturnType::Type(_, t) => self.ty(t)?,
        };
        Ok(Sig {
            params,
            keep,
            ret,
            generic,
        })
    }

    fn emit(&mut self, file: &syn::File) -> R<String> {
        let mut body = String::new();
        // constants first, in source order, then prototypes, so any order of definitions works
        for item in &file.items {
            if let Item::Const(c) = item {
                self.emit_const(c, &mut body)?;
            }
        }
        let mut protos = String::new();
        let mut fns = String::new();
        for item in &file.items {
            if let Item::Fn(f) = item
                && let Some(sig) = self.fns.get(&f.sig.ident.to_string()).cloned()
            {
                let head = self.fn_head(f, &sig)?;
                writeln!(protos, "{head};").unwrap();
                let code = FnCx::lower(self, f, &sig, &head)?;
                fns.push_str(&code);
            }
        }
        for name in ["successors", "invariants_hold", "fingerprint"] {
            if !self.fns.contains_key(name) {
                return Err(format!("the model has no {name}"));
            }
        }

        let mut out = String::from(
            "// lowered from the generated Rust model by tla-gpu-gen (gen/src/emit_msl.rs)\n\n",
        );
        for (i, ts) in self.tuples.clone().iter().enumerate() {
            write!(out, "struct ws_tup{i} {{").unwrap();
            for (j, t) in ts.iter().enumerate() {
                write!(out, " {} f{j};", self.msl_ty(t)?).unwrap();
            }
            out.push_str(" };\n");
        }
        out.push_str(&body);
        out.push('\n');
        out.push_str(&protos);
        out.push('\n');
        out.push_str(&fns);
        out.push_str(concat!(
            "constant bool CHECK_DEADLOCK = m_CHECK_DEADLOCK;\n",
            "template <typename S> inline uint successors(thread const State& s, thread S& sink) { return m_successors(s, sink); }\n",
            "inline uint invariants_hold(thread const State& s) { return m_invariants_hold(s); }\n",
            "inline ulong fingerprint(thread const State& s) { return m_fingerprint(s); }\n",
        ));
        Ok(out)
    }

    fn emit_const(&mut self, c: &ItemConst, out: &mut String) -> R<()> {
        let name = c.ident.to_string();
        let Some(k) = self.consts.get(&name).cloned() else {
            return Ok(());
        };
        match &k.ty {
            Ty::Int(i) => writeln!(
                out,
                "constant {} m_{name} = {};",
                i.msl(),
                i.lit(k.value.unwrap_or(0))?
            )
            .unwrap(),
            Ty::Bool => writeln!(out, "constant bool m_{name} = {};", k.value == Some(1)).unwrap(),
            Ty::Array(..) => {
                // a C array in the constant address space, indexed like the Rust one
                let mut dims = String::new();
                let mut t = &k.ty;
                while let Ty::Array(e, n) = t {
                    write!(dims, "[{n}]").unwrap();
                    t = e;
                }
                let elem = self.msl_ty(t)?;
                let init = self.const_init(&c.expr, &k.ty)?;
                writeln!(out, "constant {elem} m_{name}{dims} = {init};").unwrap();
            }
            other => return Err(format!("constant {name}: unsupported type {other:?}")),
        }
        Ok(())
    }

    /// The brace initializer of a constant array or tuple of type `t`
    fn const_init(&mut self, e: &Expr, t: &Ty) -> R<String> {
        match (e, t) {
            (Expr::Array(a), Ty::Array(et, n)) => {
                if a.elems.len() as u64 != *n {
                    return Err("constant array length mismatch".into());
                }
                let parts = a
                    .elems
                    .iter()
                    .map(|x| self.const_init(x, et))
                    .collect::<R<Vec<_>>>()?;
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            (Expr::Repeat(r), Ty::Array(et, n)) => {
                let one = self.const_init(&r.expr, et)?;
                Ok(format!("{{{}}}", vec![one; *n as usize].join(", ")))
            }
            (Expr::Tuple(tu), Ty::Tuple(ts)) => {
                let parts = tu
                    .elems
                    .iter()
                    .zip(ts)
                    .map(|(x, t)| self.const_init(x, t))
                    .collect::<R<Vec<_>>>()?;
                Ok(format!("{{{}}}", parts.join(", ")))
            }
            (x, Ty::Int(i)) => i.lit(i.wrap(self.eval(x)?)),
            (x, Ty::Bool) => Ok(if self.eval(x)? != 0 { "true" } else { "false" }.into()),
            _ => Err(format!("unsupported constant initializer for {t:?}")),
        }
    }

    fn fn_head(&mut self, f: &ItemFn, sig: &Sig) -> R<String> {
        let mut ps = Vec::new();
        let mut i = 0;
        for (a, k) in f.sig.inputs.iter().zip(&sig.keep) {
            if !k {
                continue;
            }
            let FnArg::Typed(pt) = a else {
                unreachable!("checked in sig")
            };
            let name = pat_name(&pt.pat)?;
            ps.push(self.param(&sig.params[i], &msl_ident(&name))?);
            i += 1;
        }
        let tmpl = if sig.generic {
            "template <typename S> "
        } else {
            ""
        };
        Ok(format!(
            "{tmpl}inline {} m_{}({})",
            self.msl_ty(&sig.ret)?,
            f.sig.ident,
            ps.join(", ")
        ))
    }

    fn param(&mut self, t: &Ty, name: &str) -> R<String> {
        Ok(match t {
            Ty::Ref(inner, m) if **inner == Ty::Sink => {
                if !m {
                    return Err("the sink must be &mut".into());
                }
                format!("thread S& {name}")
            }
            Ty::Ref(inner, true) => format!("thread {}& {name}", self.msl_ty(inner)?),
            Ty::Ref(inner, false) => format!("thread const {}& {name}", self.msl_ty(inner)?),
            t => format!("{} {name}", self.msl_ty(t)?),
        })
    }
}

fn quote_ty(t: &Type) -> String {
    quote::ToTokens::to_token_stream(t).to_string()
}

fn pat_name(p: &Pat) -> R<String> {
    match p {
        Pat::Ident(i) => Ok(i.ident.to_string()),
        Pat::Type(t) => pat_name(&t.pat),
        _ => Err("unsupported pattern".into()),
    }
}

/// Names MSL reserves or the lowering uses itself, which a Rust local may not keep
const RESERVED: &[&str] = &[
    "auto",
    "break",
    "case",
    "char",
    "const",
    "constant",
    "continue",
    "default",
    "device",
    "do",
    "double",
    "else",
    "enum",
    "extern",
    "float",
    "for",
    "goto",
    "half",
    "if",
    "inline",
    "int",
    "kernel",
    "long",
    "register",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "switch",
    "template",
    "thread",
    "threadgroup",
    "typedef",
    "union",
    "unsigned",
    "void",
    "volatile",
    "while",
    "bool",
    "true",
    "false",
    "uint",
    "ulong",
    "uchar",
    "ushort",
    "array",
    "min",
    "max",
    "abs",
    "select",
    "all",
    "any",
    "clamp",
    "mix",
    "step",
    "sign",
    "popcount",
    "ctz",
    "clz",
    "as_type",
    "vec",
    "fragment",
    "vertex",
    "using",
    "namespace",
    "this",
    "new",
    "delete",
    "class",
    "private",
    "public",
    "protected",
    "operator",
    "friend",
    "virtual",
    "explicit",
    "mutable",
    "catch",
    "throw",
    "try",
    "typename",
    "size_t",
    "ptrdiff_t",
    "and",
    "or",
    "not",
    "xor",
    "bitand",
    "bitor",
    "compl",
    "not_eq",
    "and_eq",
    "or_eq",
    "xor_eq",
    "asm",
    "export",
    "nullptr",
    "decltype",
    "alignas",
    "alignof",
    "constexpr",
    "static_assert",
    "noexcept",
    "thread_local",
    "metal",
    "State",
    "S",
    "W",
];

fn msl_ident(name: &str) -> String {
    if RESERVED.contains(&name) || name.starts_with("ws_") || name.starts_with("m_") {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

/// What a `break`, `continue` or `return` may cross
#[derive(Clone, Debug)]
enum Frame {
    /// The function body; `return` is a return
    Fn,
    /// An immediately invoked lambda, the value of a labeled block or a `match` outside a
    /// function's tail; a `break` to its label is its `return`
    Lambda(Option<String>),
    /// A labeled block whose value is the enclosing function's or lambda's: a `break` to its
    /// label returns
    Tail(String),
    Loop,
}

/// One binding of a Rust name
#[derive(Clone, Debug)]
struct Binding {
    msl: String,
    ty: Ty,
}

/// Lowers one function. It runs twice: the first pass only infers the integer types of
/// untyped `let`s (`vars`), the second emits code with them
struct FnCx<'m> {
    m: &'m mut Module,
    scopes: Vec<Vec<(String, Binding)>>,
    used: HashMap<String, u32>,
    frames: Vec<Frame>,
    vars: Vec<Option<Ty>>,
    next_var: usize,
    infer: bool,
    out: String,
    ind: usize,
    ret: Ty,
    tmp: u32,
}

impl<'m> FnCx<'m> {
    fn lower(m: &'m mut Module, f: &ItemFn, sig: &Sig, head: &str) -> R<String> {
        let name = f.sig.ident.to_string();
        let ctx = |e: String| format!("{name}: {e}");
        let mut vars = Vec::new();
        for infer in [true, false] {
            let mut cx = FnCx {
                m: &mut *m,
                scopes: vec![Vec::new()],
                used: HashMap::new(),
                frames: vec![Frame::Fn],
                vars: vars.clone(),
                next_var: 0,
                infer,
                out: String::new(),
                ind: 1,
                ret: sig.ret.clone(),
                tmp: 0,
            };
            let mut i = 0;
            for (a, k) in f.sig.inputs.iter().zip(&sig.keep) {
                let FnArg::Typed(pt) = a else { continue };
                let n = pat_name(&pt.pat).map_err(ctx)?;
                if *k {
                    cx.bind_as(&n, &msl_ident(&n), sig.params[i].clone());
                    i += 1;
                } else {
                    cx.bind_as(&n, "", Ty::Params);
                }
            }
            cx.block_tail(&f.block, &sig.ret).map_err(ctx)?;
            if infer {
                vars = cx.vars;
            } else {
                return Ok(format!("{head} {{\n{}}}\n\n", cx.out));
            }
        }
        unreachable!("the second pass returns")
    }

    fn line(&mut self, s: &str) {
        for _ in 0..self.ind {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn lookup(&self, n: &str) -> Option<&Binding> {
        self.scopes
            .iter()
            .rev()
            .flat_map(|s| s.iter().rev())
            .find(|(k, _)| k == n)
            .map(|(_, b)| b)
    }

    /// A fresh MSL name for a binding of `n`: Rust shadows freely, C++ forbids redeclaring in
    /// one scope and resolves `T& t = t` to the new `t`, so every binding gets its own name
    fn fresh(&mut self, n: &str) -> String {
        let base = msl_ident(n);
        let c = self.used.entry(base.clone()).or_insert(0);
        *c += 1;
        if *c == 1 {
            base
        } else {
            format!("{base}_{}", *c - 1)
        }
    }

    fn bind_as(&mut self, n: &str, msl: &str, ty: Ty) {
        self.used.entry(msl.to_string()).or_insert(1);
        self.scopes.last_mut().unwrap().push((
            n.to_string(),
            Binding {
                msl: msl.to_string(),
                ty,
            },
        ));
    }

    fn bind(&mut self, n: &str, ty: Ty) -> String {
        let msl = self.fresh(n);
        self.scopes.last_mut().unwrap().push((
            n.to_string(),
            Binding {
                msl: msl.clone(),
                ty,
            },
        ));
        msl
    }

    fn resolve(&self, t: Ty) -> Ty {
        match t {
            Ty::Var(id) => self.vars.get(id).cloned().flatten().unwrap_or(Ty::Var(id)),
            t => t,
        }
    }

    /// Records that inference variable `id` has type `t`
    fn pin(&mut self, id: usize, t: &Ty) {
        if self.infer && matches!(t, Ty::Int(_)) {
            if self.vars.len() <= id {
                self.vars.resize(id + 1, None);
            }
            if self.vars[id].is_none() {
                self.vars[id] = Some(t.clone());
            }
        }
    }

    /// The type two operands share, pinning an inference variable to the other's type
    fn join(&mut self, a: &Ty, b: &Ty) -> R<Ty> {
        let (a, b) = (a.deref().clone(), b.deref().clone());
        Ok(match (&a, &b) {
            _ if a == b => a,
            (Ty::Lit, t) | (t, Ty::Lit) => t.clone(),
            (Ty::Var(id), t @ Ty::Int(_)) | (t @ Ty::Int(_), Ty::Var(id)) => {
                self.pin(*id, t);
                t.clone()
            }
            (Ty::Var(_), Ty::Var(_)) => a,
            _ => return Err(format!("mismatched operand types {a:?} and {b:?}")),
        })
    }

    /// `code` of type `have` as a value of type `want`
    fn coerce(&mut self, code: String, have: &Ty, want: &Ty) -> R<String> {
        let (h, w) = (have.deref(), want.deref());
        if h == w {
            return Ok(code);
        }
        match (h, w) {
            (Ty::Lit, Ty::Int(i)) => Ok(format!("{}({code})", i.msl())),
            (Ty::Var(id), t @ Ty::Int(i)) => {
                self.pin(*id, t);
                Ok(if self.infer {
                    code
                } else {
                    format!("{}({code})", i.msl())
                })
            }
            (Ty::Int(_), Ty::Var(id)) => {
                self.pin(*id, h);
                Ok(code)
            }
            (Ty::Lit | Ty::Var(_), Ty::Lit | Ty::Var(_)) => Ok(code),
            _ if self.infer => Ok(code),
            _ => Err(format!("{have:?} where {want:?} is expected")),
        }
    }

    /// Lowers `b` as a function's or lambda's body whose value has type `ret`
    fn block_tail(&mut self, b: &Block, ret: &Ty) -> R<()> {
        self.scopes.push(Vec::new());
        let n = b.stmts.len();
        for (i, s) in b.stmts.iter().enumerate() {
            match s {
                Stmt::Expr(e, None) if i + 1 == n && *ret != Ty::Unit => self.tail(e, ret)?,
                s => self.stmt(s)?,
            }
        }
        self.scopes.pop();
        Ok(())
    }

    /// Lowers `e`, the value of the enclosing function or lambda, as statements that return it
    fn tail(&mut self, e: &Expr, ret: &Ty) -> R<()> {
        match e {
            Expr::Paren(p) => self.tail(&p.expr, ret),
            Expr::Block(b) => {
                if let Some(l) = &b.label {
                    self.frames.push(Frame::Tail(l.name.ident.to_string()));
                }
                self.line("{");
                self.ind += 1;
                self.block_tail(&b.block, ret)?;
                self.ind -= 1;
                self.line("}");
                if b.label.is_some() {
                    self.frames.pop();
                }
                Ok(())
            }
            Expr::If(i) if i.else_branch.is_some() => {
                let (c, ct) = self.expr(&i.cond, Some(&Ty::Bool))?;
                let c = self.coerce(c, &ct, &Ty::Bool)?;
                self.line(&format!("if ({c}) {{"));
                self.ind += 1;
                self.block_tail(&i.then_branch, ret)?;
                self.ind -= 1;
                self.line("} else {");
                self.ind += 1;
                self.tail(&i.else_branch.as_ref().unwrap().1, ret)?;
                self.ind -= 1;
                self.line("}");
                Ok(())
            }
            Expr::Match(mt) => self.switch(mt, ret),
            e => {
                let (c, t) = self.expr(e, Some(ret))?;
                let c = self.coerce(c, &t, ret)?;
                self.line(&format!("return {c};"));
                Ok(())
            }
        }
    }

    /// A `match` on an integer as a `switch` whose arms return their values
    fn switch(&mut self, mt: &ExprMatch, ret: &Ty) -> R<()> {
        let (c, ct) = self.expr(&mt.expr, None)?;
        let it = ct.int().ok_or("match on a non-integer")?;
        self.line(&format!("switch ({c}) {{"));
        let mut has_default = false;
        for arm in &mt.arms {
            if arm.guard.is_some() {
                return Err("match guards are unsupported".into());
            }
            let mut cases = Vec::new();
            arm_cases(&arm.pat, it, &mut cases, &mut has_default)?;
            for c in cases {
                self.line(&c);
            }
            self.ind += 1;
            self.line("{");
            self.ind += 1;
            self.tail(&arm.body, ret)?;
            self.ind -= 1;
            self.line("}");
            self.ind -= 1;
        }
        if !has_default {
            return Err("match without a wildcard arm".into());
        }
        self.line("}");
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match s {
            Stmt::Local(l) => self.local(l),
            Stmt::Expr(e, _) => self.stmt_expr(e),
            Stmt::Item(_) => Err("items inside a function are unsupported".into()),
            Stmt::Macro(_) => Err("macros are unsupported".into()),
        }
    }

    fn local(&mut self, l: &syn::Local) -> R<()> {
        let init = l.init.as_ref().ok_or("a let without a value")?;
        if init.diverge.is_some() {
            return Err("let-else is unsupported".into());
        }
        let (pat, ann) = match &l.pat {
            Pat::Type(pt) => (&*pt.pat, Some(self.m.ty(&pt.ty)?)),
            p => (p, None),
        };
        match pat {
            Pat::Ident(pi) => {
                let name = pi.ident.to_string();
                // `let t = &mut place;` binds a reference; `&` of a temporary binds its value
                if let Expr::Reference(r) = &*init.expr
                    && is_place(&r.expr)
                {
                    let (c, t) = self.expr(&r.expr, ann.as_ref().map(|a| a.deref()))?;
                    let inner = t.deref().clone();
                    let ty_s = self.m.msl_ty(&inner)?;
                    let msl = self.bind(&name, Ty::Ref(Box::new(inner), r.mutability.is_some()));
                    let q = if r.mutability.is_some() { "" } else { "const " };
                    self.line(&format!("thread {q}{ty_s}& {msl} = {c};"));
                    return Ok(());
                }
                let value = match &*init.expr {
                    Expr::Reference(r) => &*r.expr,
                    e => e,
                };
                let want = ann.as_ref().map(|a| a.deref().clone());
                let (c, t) = self.expr(value, want.as_ref())?;
                let ty = match want {
                    Some(w) => w,
                    None => match t.deref() {
                        Ty::Lit | Ty::Var(_) => {
                            let id = self.next_var;
                            self.next_var += 1;
                            if let Ty::Var(src) = t.deref() {
                                // a copy of another untyped binding takes its type
                                if let Some(Some(st)) = self.vars.get(*src).cloned() {
                                    self.pin(id, &st);
                                }
                            }
                            self.resolve(Ty::Var(id))
                        }
                        t => t.clone(),
                    },
                };
                let c = self.coerce(c, &t, &ty)?;
                let ty_s = self.m.msl_ty(&ty)?;
                let msl = self.bind(&name, ty);
                self.line(&format!("{ty_s} {msl} = {c};"));
                Ok(())
            }
            Pat::Tuple(pt)
                if ann.is_none()
                    && matches!(&*init.expr, Expr::Tuple(tu) if tu.elems.len() == pt.elems.len()) =>
            {
                // `let (a, b) = (x, y);` binds each name to its own value, all evaluated
                // before any name is bound
                let Expr::Tuple(tu) = &*init.expr else {
                    unreachable!("matched above")
                };
                let mut vals = Vec::new();
                for e in &tu.elems {
                    let (c, t) = self.expr(e, None)?;
                    let ty = match t.deref() {
                        Ty::Lit | Ty::Var(_) => {
                            let id = self.next_var;
                            self.next_var += 1;
                            self.resolve(Ty::Var(id))
                        }
                        t => t.clone(),
                    };
                    let c = self.coerce(c, &t, &ty)?;
                    vals.push((c, ty));
                }
                for (p, (c, ty)) in pt.elems.iter().zip(vals) {
                    let n = match p {
                        Pat::Ident(pi) => pi.ident.to_string(),
                        Pat::Wild(_) => continue,
                        _ => return Err("nested tuple patterns are unsupported".into()),
                    };
                    let s = self.m.msl_ty(&ty)?;
                    let msl = self.bind(&n, ty);
                    self.line(&format!("{s} {msl} = {c};"));
                }
                Ok(())
            }
            Pat::Tuple(pt) => {
                let (c, t) = self.expr(&init.expr, ann.as_ref())?;
                let Ty::Tuple(ts) = t.deref().clone() else {
                    return Err("tuple pattern on a non-tuple".into());
                };
                if ts.len() != pt.elems.len() {
                    return Err("tuple pattern arity".into());
                }
                self.tmp += 1;
                let tmp = format!("ws_t{}", self.tmp);
                let tn = self.m.msl_ty(&Ty::Tuple(ts.clone()))?;
                self.line(&format!("{tn} {tmp} = {c};"));
                for (j, (p, et)) in pt.elems.iter().zip(&ts).enumerate() {
                    let n = match p {
                        Pat::Ident(pi) => pi.ident.to_string(),
                        Pat::Wild(_) => continue,
                        _ => return Err("nested tuple patterns are unsupported".into()),
                    };
                    let s = self.m.msl_ty(et)?;
                    let msl = self.bind(&n, et.clone());
                    self.line(&format!("{s} {msl} = {tmp}.f{j};"));
                }
                Ok(())
            }
            Pat::Wild(_) => {
                let (c, _) = self.expr(&init.expr, ann.as_ref())?;
                self.line(&format!("(void)({c});"));
                Ok(())
            }
            _ => Err("unsupported let pattern".into()),
        }
    }

    fn stmt_expr(&mut self, e: &Expr) -> R<()> {
        match e {
            Expr::Assign(a) => {
                let (l, lt) = self.expr(&a.left, None)?;
                let (r, rt) = self.expr(&a.right, Some(lt.deref()))?;
                let r = self.coerce(r, &rt, &lt)?;
                self.line(&format!("{l} = {r};"));
                Ok(())
            }
            Expr::Binary(b) if is_compound(&b.op) => {
                let (l, lt) = self.expr(&b.left, None)?;
                let op = compound_base(&b.op);
                let v = self.binop(&op, &l, &lt, &b.right, Some(lt.deref()))?.0;
                self.line(&format!("{l} = {v};"));
                Ok(())
            }
            Expr::If(i) => self.if_stmt(i),
            Expr::While(w) => {
                if w.label.is_some() {
                    return Err("labeled loops are unsupported".into());
                }
                let (c, ct) = self.expr(&w.cond, Some(&Ty::Bool))?;
                let c = self.coerce(c, &ct, &Ty::Bool)?;
                self.line(&format!("while ({c}) {{"));
                self.loop_body(&w.body)
            }
            Expr::Loop(lp) => {
                if lp.label.is_some() {
                    return Err("labeled loops are unsupported".into());
                }
                self.line("while (true) {");
                self.loop_body(&lp.body)
            }
            Expr::Block(b) if b.label.is_none() => {
                self.line("{");
                self.ind += 1;
                self.block_unit(&b.block)?;
                self.ind -= 1;
                self.line("}");
                Ok(())
            }
            Expr::Block(b) => {
                // a labeled block used as a statement: a void lambda whose `return` is the break
                let label = b.label.as_ref().unwrap().name.ident.to_string();
                let body = self.lambda_body(Some(label), &b.block, &Ty::Unit)?;
                self.line(&format!("[&]() {{\n{body}{}}}();", "    ".repeat(self.ind)));
                Ok(())
            }
            Expr::Break(br) => {
                if br.expr.is_some() && br.label.is_none() {
                    return Err("break with a value out of a loop is unsupported".into());
                }
                match &br.label {
                    None => {
                        self.check_loop("break")?;
                        self.line("break;");
                    }
                    Some(l) => {
                        let label = l.ident.to_string();
                        let ret = self.label_target(&label)?;
                        match &br.expr {
                            Some(v) => {
                                let (c, t) = self.expr(v, Some(&ret))?;
                                let c = self.coerce(c, &t, &ret)?;
                                self.line(&format!("return {c};"));
                            }
                            None => self.line("return;"),
                        }
                    }
                }
                Ok(())
            }
            Expr::Continue(c) => {
                if c.label.is_some() {
                    return Err("labeled continue is unsupported".into());
                }
                self.check_loop("continue")?;
                self.line("continue;");
                Ok(())
            }
            Expr::Return(r) => {
                if self.frames.iter().any(|f| matches!(f, Frame::Lambda(_))) {
                    return Err("return inside a lowered block is unsupported".into());
                }
                let ret = self.ret.clone();
                match &r.expr {
                    Some(v) => {
                        let (c, t) = self.expr(v, Some(&ret))?;
                        let c = self.coerce(c, &t, &ret)?;
                        self.line(&format!("return {c};"));
                    }
                    None => self.line("return;"),
                }
                Ok(())
            }
            e => {
                let (c, _) = self.expr(e, None)?;
                self.line(&format!("{c};"));
                Ok(())
            }
        }
    }

    fn loop_body(&mut self, b: &Block) -> R<()> {
        self.frames.push(Frame::Loop);
        self.ind += 1;
        self.block_unit(b)?;
        self.ind -= 1;
        self.frames.pop();
        self.line("}");
        Ok(())
    }

    fn block_unit(&mut self, b: &Block) -> R<()> {
        self.scopes.push(Vec::new());
        for s in &b.stmts {
            self.stmt(s)?;
        }
        self.scopes.pop();
        Ok(())
    }

    fn if_stmt(&mut self, i: &ExprIf) -> R<()> {
        if i.else_branch.is_none() && asks_pruned(&i.cond) {
            return Ok(());
        }
        let (c, ct) = self.expr(&i.cond, Some(&Ty::Bool))?;
        let c = self.coerce(c, &ct, &Ty::Bool)?;
        self.line(&format!("if ({c}) {{"));
        self.ind += 1;
        self.block_unit(&i.then_branch)?;
        self.ind -= 1;
        match &i.else_branch {
            None => self.line("}"),
            Some((_, e)) => {
                self.line("} else {");
                self.ind += 1;
                match &**e {
                    Expr::If(ei) => self.if_stmt(ei)?,
                    Expr::Block(b) => self.block_unit(&b.block)?,
                    _ => return Err("unsupported else branch".into()),
                }
                self.ind -= 1;
                self.line("}");
            }
        }
        Ok(())
    }

    fn check_loop(&self, what: &str) -> R<()> {
        for f in self.frames.iter().rev() {
            match f {
                Frame::Loop => return Ok(()),
                Frame::Lambda(_) | Frame::Fn => break,
                Frame::Tail(_) => {}
            }
        }
        Err(format!("{what} outside a loop of its own block"))
    }

    /// The value type of the block a `break 'label` leaves, which must be reachable by a
    /// `return` from where the break is
    fn label_target(&self, label: &str) -> R<Ty> {
        for f in self.frames.iter().rev() {
            match f {
                Frame::Tail(l) if l == label => return Ok(self.tail_ret()),
                Frame::Lambda(Some(l)) if l == label => return Ok(self.tail_ret()),
                Frame::Lambda(_) | Frame::Fn => break,
                Frame::Tail(_) | Frame::Loop => {}
            }
        }
        Err(format!(
            "break to 'label {label} that the lowering cannot reach"
        ))
    }

    /// The type a `return` here gives back: the innermost lambda's, else the function's
    fn tail_ret(&self) -> Ty {
        self.ret.clone()
    }

    /// The statements of a lambda whose value has type `ret`, with `label` as its own
    fn lambda_body(&mut self, label: Option<String>, b: &Block, ret: &Ty) -> R<String> {
        let saved_out = std::mem::take(&mut self.out);
        let saved_ret = std::mem::replace(&mut self.ret, ret.clone());
        let saved_ind = self.ind;
        self.ind += 1;
        self.frames.push(Frame::Lambda(label));
        let r = self.block_tail(b, ret);
        self.frames.pop();
        self.ind = saved_ind;
        self.ret = saved_ret;
        let body = std::mem::replace(&mut self.out, saved_out);
        r?;
        Ok(body)
    }

    /// An immediately invoked lambda yielding the value of `b`, of type `ret`
    fn lambda(&mut self, label: Option<String>, b: &Block, ret: &Ty) -> R<String> {
        let body = self.lambda_body(label, b, ret)?;
        let t = self.m.msl_ty(ret)?;
        Ok(format!(
            "[&]() -> {t} {{\n{body}{}}}()",
            "    ".repeat(self.ind)
        ))
    }

    fn expr(&mut self, e: &Expr, want: Option<&Ty>) -> R<(String, Ty)> {
        let want = want.map(|w| self.resolve(w.clone()));
        let want = want.as_ref();
        match e {
            Expr::Lit(l) => match &l.lit {
                Lit::Int(i) => {
                    let v = i.base10_parse::<i128>().map_err(|e| e.to_string())?;
                    match i.suffix() {
                        "" => match want.and_then(|w| w.int()) {
                            Some(t) => Ok((t.lit(v)?, Ty::Int(t))),
                            None => Ok((v.to_string(), Ty::Lit)),
                        },
                        s => {
                            let t =
                                Int::from_name(s).ok_or_else(|| format!("literal suffix {s}"))?;
                            Ok((t.lit(v)?, Ty::Int(t)))
                        }
                    }
                }
                Lit::Bool(b) => Ok((b.value.to_string(), Ty::Bool)),
                _ => Err("unsupported literal".into()),
            },
            Expr::Paren(p) => {
                let (c, t) = self.expr(&p.expr, want)?;
                Ok((format!("({c})"), t))
            }
            Expr::Group(g) => self.expr(&g.expr, want),
            Expr::Path(p) => self.path(&p.path),
            Expr::Unary(u) => self.unary(u, want),
            Expr::Reference(r) => {
                let (c, t) = self.expr(&r.expr, want.map(|w| w.deref()))?;
                Ok((
                    c,
                    Ty::Ref(Box::new(t.deref().clone()), r.mutability.is_some()),
                ))
            }
            Expr::Cast(c) => {
                let to = self.m.ty(&c.ty)?;
                let Ty::Int(ti) = to else {
                    return Err("cast to a non-integer".into());
                };
                if is_untyped_lit(&c.expr) {
                    let (code, _) = self.expr(&c.expr, Some(&to))?;
                    return Ok((code, to));
                }
                let (code, from) = self.expr(&c.expr, None)?;
                let code = match from.deref() {
                    Ty::Int(_) | Ty::Bool | Ty::Lit | Ty::Var(_) => format!("{}({code})", ti.msl()),
                    t => return Err(format!("cast from {t:?}")),
                };
                Ok((code, to))
            }
            Expr::Binary(b) => {
                if is_compound(&b.op) {
                    return Err("compound assignment as a value".into());
                }
                self.binary(b, want)
            }
            Expr::Index(ix) => {
                let (a, at) = self.expr(&ix.expr, None)?;
                let (i, it) = self.expr(&ix.index, Some(&Ty::Int(Int::Usize)))?;
                if let Ty::Var(id) = it.deref() {
                    self.pin(*id, &Ty::Int(Int::Usize));
                }
                let elem = match at.deref() {
                    Ty::Array(e, _) => (**e).clone(),
                    t if self.infer => t.clone(),
                    t => return Err(format!("index into {t:?}")),
                };
                Ok((format!("{a}[{i}]"), elem))
            }
            Expr::Field(f) => {
                let (b, bt) = self.expr(&f.base, None)?;
                let syn::Member::Unnamed(ix) = &f.member else {
                    return Err("named fields are unsupported".into());
                };
                let Ty::Tuple(ts) = bt.deref() else {
                    return Err("field of a non-tuple".into());
                };
                let t = ts
                    .get(ix.index as usize)
                    .cloned()
                    .ok_or("tuple field out of range")?;
                Ok((format!("{b}.f{}", ix.index), t))
            }
            Expr::MethodCall(mc) => self.method(mc, want),
            Expr::Call(c) => self.call(c),
            Expr::If(i) => self.if_value(i, want),
            Expr::Block(b) => self.block_value(b, want),
            Expr::Match(mt) => {
                let ret = want
                    .cloned()
                    .ok_or("a match value whose type the context does not give")?;
                let saved_out = std::mem::take(&mut self.out);
                let saved_ret = std::mem::replace(&mut self.ret, ret.clone());
                let saved_ind = self.ind;
                self.ind += 1;
                self.frames.push(Frame::Lambda(None));
                let r = self.switch(mt, &ret);
                self.frames.pop();
                self.ind = saved_ind;
                self.ret = saved_ret;
                let body = std::mem::replace(&mut self.out, saved_out);
                r?;
                let t = self.m.msl_ty(&ret)?;
                Ok((
                    format!("[&]() -> {t} {{\n{body}{}}}()", "    ".repeat(self.ind)),
                    ret,
                ))
            }
            Expr::Array(a) => {
                let et = match want.map(|w| w.deref()) {
                    Some(Ty::Array(e, _)) => Some((**e).clone()),
                    _ => None,
                };
                let mut parts = Vec::new();
                let mut elem = et.clone();
                for x in &a.elems {
                    let (c, t) = self.expr(x, elem.as_ref())?;
                    let t = match &elem {
                        Some(e) => {
                            let c = self.coerce(c, &t, e)?;
                            parts.push(c);
                            e.clone()
                        }
                        None => {
                            parts.push(c);
                            t
                        }
                    };
                    elem = Some(t);
                }
                let t = Ty::Array(Box::new(elem.unwrap_or(Ty::Lit)), a.elems.len() as u64);
                let s = self.m.msl_ty(&t)?;
                Ok((format!("{s}{{{}}}", parts.join(", ")), t))
            }
            Expr::Repeat(r) => {
                let n =
                    u64::try_from(self.m.eval(&r.len)?).map_err(|_| "negative repeat length")?;
                let et = match want.map(|w| w.deref()) {
                    Some(Ty::Array(e, _)) => Some((**e).clone()),
                    _ => None,
                };
                let (c, t) = self.expr(&r.expr, et.as_ref())?;
                let t = et.unwrap_or(t);
                let s = self.m.msl_ty(&t)?;
                Ok((format!("ws_fill<{s}, {n}>({c})"), Ty::Array(Box::new(t), n)))
            }
            Expr::Macro(m) if m.mac.path.is_ident("matches") => self.matches(m),
            Expr::Tuple(tu) => {
                let ts = match want.map(|w| w.deref()) {
                    Some(Ty::Tuple(ts)) => ts.clone(),
                    _ => return Err("a tuple whose type the context does not give".into()),
                };
                let mut parts = Vec::new();
                for (x, t) in tu.elems.iter().zip(&ts) {
                    let (c, ct) = self.expr(x, Some(t))?;
                    parts.push(self.coerce(c, &ct, t)?);
                }
                let n = self.m.msl_ty(&Ty::Tuple(ts.clone()))?;
                Ok((format!("{n}{{{}}}", parts.join(", ")), Ty::Tuple(ts)))
            }
            _ => Err(format!("unsupported expression {}", expr_kind(e))),
        }
    }

    /// `matches!(x, 1 | 2 | 5..=7)` over integer literal patterns
    fn matches(&mut self, m: &syn::ExprMacro) -> R<(String, Ty)> {
        use syn::parse::Parser;
        let parse = |input: syn::parse::ParseStream| -> syn::Result<(Expr, Pat)> {
            let e: Expr = input.parse()?;
            input.parse::<syn::Token![,]>()?;
            let p = Pat::parse_multi(input)?;
            Ok((e, p))
        };
        let (e, pat) = parse
            .parse2(m.mac.tokens.clone())
            .map_err(|e| format!("matches!: {e}"))?;
        let (c, t) = self.expr(&e, None)?;
        let it = t.int().ok_or("matches! on a non-integer")?;
        let mut alts = Vec::new();
        pat_tests(&pat, it, &c, &mut alts)?;
        Ok((format!("({})", alts.join(" || ")), Ty::Bool))
    }

    fn path(&mut self, p: &syn::Path) -> R<(String, Ty)> {
        let segs: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
        match segs.as_slice() {
            [n] => {
                if let Some(b) = self.lookup(n).cloned() {
                    let ty = self.resolve(b.ty.clone());
                    return Ok((b.msl, ty));
                }
                if let Some(c) = self.m.consts.get(n) {
                    return Ok((format!("m_{n}"), c.ty.clone()));
                }
                Err(format!("unknown name {n}"))
            }
            [t, which] => {
                let i = Int::from_name(t).ok_or_else(|| format!("unknown path {t}::{which}"))?;
                let v = match which.as_str() {
                    "MAX" => i.max(),
                    "MIN" => i.min(),
                    _ => return Err(format!("unknown path {t}::{which}")),
                };
                Ok((i.lit(v)?, Ty::Int(i)))
            }
            _ => Err("unsupported path".into()),
        }
    }

    fn unary(&mut self, u: &syn::ExprUnary, want: Option<&Ty>) -> R<(String, Ty)> {
        match u.op {
            UnOp::Deref(_) => {
                let (c, t) = self.expr(&u.expr, None)?;
                Ok((c, t.deref().clone()))
            }
            UnOp::Not(_) => {
                let (c, t) = self.expr(&u.expr, want)?;
                match t.deref() {
                    Ty::Bool => Ok((format!("(!{c})"), Ty::Bool)),
                    Ty::Lit => match want.and_then(|w| w.int()) {
                        Some(i) => Ok((format!("(~{}({c}))", i.msl()), Ty::Int(i))),
                        None => Err(
                            "bitwise not of a literal whose type the context does not give".into(),
                        ),
                    },
                    Ty::Int(_) | Ty::Var(_) => Ok((format!("(~{c})"), t.deref().clone())),
                    t => Err(format!("not of {t:?}")),
                }
            }
            UnOp::Neg(_) => {
                // a negated literal is one literal, so the most negative value stays exact
                if let Expr::Lit(syn::ExprLit {
                    lit: Lit::Int(li), ..
                }) = &*u.expr
                {
                    let v = -li.base10_parse::<i128>().map_err(|e| e.to_string())?;
                    let t = match li.suffix() {
                        "" => want.and_then(|w| w.int()),
                        s => Some(Int::from_name(s).ok_or_else(|| format!("literal suffix {s}"))?),
                    };
                    return match t {
                        Some(t) => Ok((t.lit(v)?, Ty::Int(t))),
                        None => Ok((format!("({v})"), Ty::Lit)),
                    };
                }
                let (c, t) = self.expr(&u.expr, want)?;
                match t.deref() {
                    Ty::Int(i) if i.signed() => Ok((format!("ws_wneg({c})"), t.deref().clone())),
                    Ty::Lit | Ty::Var(_) => Ok((format!("(-{c})"), t.deref().clone())),
                    t => Err(format!("negation of {t:?}")),
                }
            }
            _ => Err("unsupported unary operator".into()),
        }
    }

    fn binary(&mut self, b: &syn::ExprBinary, want: Option<&Ty>) -> R<(String, Ty)> {
        match b.op {
            BinOp::And(_) | BinOp::Or(_) => {
                let (l, lt) = self.expr(&b.left, Some(&Ty::Bool))?;
                let l = self.coerce(l, &lt, &Ty::Bool)?;
                let (r, rt) = self.expr(&b.right, Some(&Ty::Bool))?;
                let r = self.coerce(r, &rt, &Ty::Bool)?;
                let op = if matches!(b.op, BinOp::And(_)) {
                    "&&"
                } else {
                    "||"
                };
                Ok((format!("({l} {op} {r})"), Ty::Bool))
            }
            BinOp::Eq(_)
            | BinOp::Ne(_)
            | BinOp::Lt(_)
            | BinOp::Le(_)
            | BinOp::Gt(_)
            | BinOp::Ge(_) => {
                let (l, r, t) = self.operands(&b.left, &b.right, None)?;
                let op = match b.op {
                    BinOp::Eq(_) => "==",
                    BinOp::Ne(_) => "!=",
                    BinOp::Lt(_) => "<",
                    BinOp::Le(_) => "<=",
                    BinOp::Gt(_) => ">",
                    _ => ">=",
                };
                if let Ty::Array(..) = t.deref() {
                    // arrays compare lexicographically, as Rust's do
                    let code = match op {
                        "==" => format!("ws_eq({l}, {r})"),
                        "!=" => format!("(!ws_eq({l}, {r}))"),
                        "<" => format!("ws_lt({l}, {r})"),
                        ">" => format!("ws_lt({r}, {l})"),
                        "<=" => format!("(!ws_lt({r}, {l}))"),
                        _ => format!("(!ws_lt({l}, {r}))"),
                    };
                    return Ok((code, Ty::Bool));
                }
                Ok((format!("({l} {op} {r})"), Ty::Bool))
            }
            _ => {
                let (l, lt) = if is_untyped(&b.left) && !is_untyped(&b.right) && !is_shift(&b.op) {
                    // type the literal side from the other
                    let (r, rt) = self.expr(&b.right, want)?;
                    let (l, lt) = self.expr(&b.left, Some(rt.deref()))?;
                    let t = self.join(&lt, &rt)?;
                    return self.arith(&b.op, &l, &r, &t);
                } else {
                    self.expr(&b.left, want)?
                };
                self.binop(&b.op, &l, &lt, &b.right, want)
            }
        }
    }

    /// Lowers both operands of a comparison to one type
    fn operands(&mut self, l: &Expr, r: &Expr, want: Option<&Ty>) -> R<(String, String, Ty)> {
        if is_untyped(l) && !is_untyped(r) {
            let (rc, rt) = self.expr(r, want)?;
            let (lc, lt) = self.expr(l, Some(rt.deref()))?;
            let t = self.join(&lt, &rt)?;
            let lc = self.coerce(lc, &lt, &t)?;
            return Ok((lc, rc, t));
        }
        let (lc, lt) = self.expr(l, want)?;
        let (rc, rt) = self.expr(r, Some(lt.deref()))?;
        let t = self.join(&lt, &rt)?;
        let rc = self.coerce(rc, &rt, &t)?;
        let lc = self.coerce(lc, &lt, &t)?;
        Ok((lc, rc, t))
    }

    /// `l op r` where `l` is already lowered
    fn binop(
        &mut self,
        op: &BinOp,
        l: &str,
        lt: &Ty,
        r: &Expr,
        want: Option<&Ty>,
    ) -> R<(String, Ty)> {
        if is_shift(op) {
            let (rc, rt) = self.expr(r, None)?;
            let t = match lt.deref() {
                Ty::Lit => want.cloned().unwrap_or(Ty::Lit),
                t => t.clone(),
            };
            let lc = if *lt.deref() == Ty::Lit && t != Ty::Lit {
                self.coerce(l.to_string(), lt, &t)?
            } else {
                l.to_string()
            };
            let amount = match r {
                Expr::Lit(syn::ExprLit {
                    lit: Lit::Int(li), ..
                }) => li.base10_parse::<u32>().ok(),
                _ => None,
            };
            let bits = t.int().map_or(32, Int::bits);
            let right = matches!(op, BinOp::Shr(_));
            let code = match amount {
                Some(a) if a < bits => format!("({lc} {} {rc})", if right { ">>" } else { "<<" }),
                _ => {
                    let _ = rt;
                    format!(
                        "{}({lc}, uint({rc}))",
                        if right { "ws_shr" } else { "ws_shl" }
                    )
                }
            };
            return Ok((code, t));
        }
        let want_r = match lt.deref() {
            Ty::Lit => want.cloned(),
            t => Some(t.clone()),
        };
        let (rc, rt) = self.expr(r, want_r.as_ref())?;
        let t = self.join(lt, &rt)?;
        self.arith(op, l, &rc, &t)
    }

    fn arith(&mut self, op: &BinOp, l: &str, r: &str, t: &Ty) -> R<(String, Ty)> {
        let t = t.deref().clone();
        let signed = t.int().is_some_and(Int::signed);
        let small = t.int().is_some_and(|i| i.bits() < 32);
        let code = match op {
            BinOp::Add(_) if signed => format!("ws_wadd({l}, {r})"),
            BinOp::Sub(_) if signed => format!("ws_wsub({l}, {r})"),
            BinOp::Mul(_) if signed => format!("ws_wmul({l}, {r})"),
            BinOp::Add(_) => format!("({l} + {r})"),
            BinOp::Sub(_) => format!("({l} - {r})"),
            BinOp::Mul(_) => format!("({l} * {r})"),
            BinOp::Div(_) => format!("({l} / {r})"),
            BinOp::Rem(_) => format!("({l} % {r})"),
            BinOp::BitAnd(_) if t == Ty::Bool => format!("bool({l} & {r})"),
            BinOp::BitOr(_) if t == Ty::Bool => format!("bool({l} | {r})"),
            BinOp::BitXor(_) if t == Ty::Bool => format!("bool({l} ^ {r})"),
            BinOp::BitAnd(_) => format!("({l} & {r})"),
            BinOp::BitOr(_) => format!("({l} | {r})"),
            BinOp::BitXor(_) => format!("({l} ^ {r})"),
            _ => return Err("unsupported binary operator".into()),
        };
        // C++ promotes 8- and 16-bit operands to int; Rust keeps the type
        let code = if small {
            format!("{}({code})", t.int().unwrap().msl())
        } else {
            code
        };
        Ok((code, t))
    }

    fn method(&mut self, mc: &syn::ExprMethodCall, want: Option<&Ty>) -> R<(String, Ty)> {
        let name = mc.method.to_string();
        if let Expr::Path(p) = &*mc.receiver
            && let Some(b) = ident_of(&p.path).and_then(|n| self.lookup(&n).cloned())
            && *b.ty.deref() == Ty::Sink
        {
            let args = match (name.as_str(), mc.args.len()) {
                ("generated" | "overflow", 0) => String::new(),
                ("emit", 1) => self.expr(&mc.args[0], None)?.0,
                _ => return Err(format!("unknown sink call {name}")),
            };
            return Ok((format!("{}.{name}({args})", b.msl), Ty::Unit));
        }
        let untyped_recv = is_untyped(&mc.receiver);
        let (rc, rt) = if untyped_recv && mc.args.len() == 1 {
            // `5.rem_euclid(x)`: the literal takes the argument's type
            let (_, at) = self.expr(&mc.args[0], None)?;
            self.expr(&mc.receiver, Some(at.deref()))?
        } else {
            self.expr(&mc.receiver, want)?
        };
        let t = rt.deref().clone();
        let arg = |cx: &mut Self, i: usize| -> R<String> {
            let (c, at) = cx.expr(&mc.args[i], Some(&t))?;
            cx.coerce(c, &at, &t)
        };
        let int_res = |s: String| (s, Ty::Int(Int::U32));
        Ok(match (name.as_str(), mc.args.len()) {
            ("wrapping_add", 1) => (format!("ws_wadd({rc}, {})", arg(self, 0)?), t),
            ("wrapping_sub", 1) => (format!("ws_wsub({rc}, {})", arg(self, 0)?), t),
            ("wrapping_mul", 1) => (format!("ws_wmul({rc}, {})", arg(self, 0)?), t),
            ("wrapping_neg", 0) => (format!("ws_wneg({rc})"), t),
            ("wrapping_shr", 1) => {
                let (c, _) = self.expr(&mc.args[0], Some(&Ty::Int(Int::U32)))?;
                (format!("ws_shr({rc}, uint({c}))"), t)
            }
            // wraps at the most negative value, as Rust's release builds do
            ("abs", 0) => (format!("ws_abs({rc})"), t),
            ("wrapping_shl", 1) => {
                let (c, _) = self.expr(&mc.args[0], Some(&Ty::Int(Int::U32)))?;
                (format!("ws_wshl({rc}, uint({c}))"), t)
            }
            ("div_euclid", 1) => (format!("ws_div_euclid({rc}, {})", arg(self, 0)?), t),
            ("rem_euclid", 1) => (format!("ws_rem_euclid({rc}, {})", arg(self, 0)?), t),
            ("min", 1) => (format!("min({rc}, {})", arg(self, 0)?), t),
            ("max", 1) => (format!("max({rc}, {})", arg(self, 0)?), t),
            ("count_ones", 0) => int_res(format!("ws_count_ones({rc})")),
            ("trailing_zeros", 0) => int_res(format!("ws_trailing_zeros({rc})")),
            ("leading_zeros", 0) => int_res(format!("ws_leading_zeros({rc})")),
            ("len", 0) => match t {
                Ty::Array(_, n) => (format!("{n}ul"), Ty::Int(Int::Usize)),
                _ if self.infer => ("0ul".into(), Ty::Int(Int::Usize)),
                _ => return Err("len of a non-array".into()),
            },
            _ => return Err(format!("unsupported method {name}")),
        })
    }

    fn call(&mut self, c: &syn::ExprCall) -> R<(String, Ty)> {
        let Expr::Path(p) = &*c.func else {
            return Err("call of a non-path".into());
        };
        let name = ident_of(&p.path).ok_or("call of a qualified path")?;
        let sig = self
            .m
            .fns
            .get(&name)
            .cloned()
            .ok_or_else(|| format!("call of unknown function {name}"))?;
        if sig.keep.len() != c.args.len() {
            return Err(format!("{name}: argument count"));
        }
        let mut args = Vec::new();
        let mut i = 0;
        for (a, k) in c.args.iter().zip(&sig.keep) {
            if !k {
                continue;
            }
            let pt = sig.params[i].clone();
            i += 1;
            let (code, at) = self.expr(a, Some(pt.deref()))?;
            args.push(self.coerce(code, &at, pt.deref())?);
        }
        Ok((format!("m_{name}({})", args.join(", ")), sig.ret))
    }

    fn if_value(&mut self, i: &ExprIf, want: Option<&Ty>) -> R<(String, Ty)> {
        let Some((_, els)) = &i.else_branch else {
            return Err("if without else as a value".into());
        };
        // a branch that is one expression becomes a conditional expression
        if let (Some(a), Some(b)) = (sole_expr(&i.then_branch), sole_else(els)) {
            let (c, ct) = self.expr(&i.cond, Some(&Ty::Bool))?;
            let c = self.coerce(c, &ct, &Ty::Bool)?;
            let (x, y, t) = self.operands(a, b, want)?;
            return Ok((format!("({c} ? {x} : {y})"), t));
        }
        let ret = want
            .cloned()
            .ok_or("an if value whose type the context does not give")?;
        let block = Block {
            brace_token: Default::default(),
            stmts: vec![Stmt::Expr(Expr::If(i.clone()), None)],
        };
        Ok((self.lambda(None, &block, &ret)?, ret))
    }

    fn block_value(&mut self, b: &ExprBlock, want: Option<&Ty>) -> R<(String, Ty)> {
        if b.label.is_none()
            && let Some(e) = sole_expr(&b.block)
        {
            return self.expr(e, want);
        }
        let ret = want
            .cloned()
            .ok_or("a block value whose type the context does not give")?;
        let label = b.label.as_ref().map(|l| l.name.ident.to_string());
        Ok((self.lambda(label, &b.block, &ret)?, ret))
    }
}

/// The tests `x` (MSL code of type `it`) passes for each alternative of `p`
fn pat_tests(p: &Pat, it: Int, x: &str, out: &mut Vec<String>) -> R<()> {
    let lit = |e: &Expr| -> R<String> {
        let v = match e {
            Expr::Lit(syn::ExprLit {
                lit: Lit::Int(li), ..
            }) => li.base10_parse::<i128>().map_err(|e| e.to_string())?,
            Expr::Unary(syn::ExprUnary {
                op: UnOp::Neg(_),
                expr,
                ..
            }) => match &**expr {
                Expr::Lit(syn::ExprLit {
                    lit: Lit::Int(li), ..
                }) => -li.base10_parse::<i128>().map_err(|e| e.to_string())?,
                _ => return Err("unsupported pattern bound".into()),
            },
            _ => return Err("unsupported pattern bound".into()),
        };
        it.lit(v)
    };
    match p {
        Pat::Wild(_) => out.push("true".into()),
        Pat::Lit(l) => out.push(format!("({x} == {})", lit(&Expr::Lit(l.clone()))?)),
        Pat::Range(r) => {
            let lo = r.start.as_deref().map(lit).transpose()?;
            let hi = r.end.as_deref().map(lit).transpose()?;
            let upper = if matches!(r.limits, syn::RangeLimits::Closed(_)) {
                "<="
            } else {
                "<"
            };
            let mut t = Vec::new();
            if let Some(lo) = lo {
                t.push(format!("{x} >= {lo}"));
            }
            if let Some(hi) = hi {
                t.push(format!("{x} {upper} {hi}"));
            }
            out.push(format!(
                "({})",
                if t.is_empty() {
                    "true".into()
                } else {
                    t.join(" && ")
                }
            ));
        }
        Pat::Or(o) => {
            for c in &o.cases {
                pat_tests(c, it, x, out)?;
            }
        }
        _ => return Err("unsupported matches! pattern".into()),
    }
    Ok(())
}

fn arm_cases(p: &Pat, it: Int, out: &mut Vec<String>, default: &mut bool) -> R<()> {
    match p {
        Pat::Wild(_) => {
            *default = true;
            out.push("default:".into());
        }
        Pat::Lit(l) => {
            let Lit::Int(li) = &l.lit else {
                return Err("non-integer match pattern".into());
            };
            out.push(format!(
                "case {}:",
                it.lit(li.base10_parse::<i128>().map_err(|e| e.to_string())?)?
            ));
        }
        Pat::Or(o) => {
            for c in &o.cases {
                arm_cases(c, it, out, default)?;
            }
        }
        _ => return Err("unsupported match pattern".into()),
    }
    Ok(())
}

fn is_place(e: &Expr) -> bool {
    match e {
        Expr::Path(_) => true,
        Expr::Index(i) => is_place(&i.expr),
        Expr::Field(f) => is_place(&f.base),
        Expr::Paren(p) => is_place(&p.expr),
        Expr::Unary(u) => matches!(u.op, UnOp::Deref(_)) && is_place(&u.expr),
        _ => false,
    }
}

fn is_shift(op: &BinOp) -> bool {
    matches!(op, BinOp::Shl(_) | BinOp::Shr(_))
}

fn is_compound(op: &BinOp) -> bool {
    matches!(
        op,
        BinOp::AddAssign(_)
            | BinOp::SubAssign(_)
            | BinOp::MulAssign(_)
            | BinOp::DivAssign(_)
            | BinOp::RemAssign(_)
            | BinOp::BitAndAssign(_)
            | BinOp::BitOrAssign(_)
            | BinOp::BitXorAssign(_)
            | BinOp::ShlAssign(_)
            | BinOp::ShrAssign(_)
    )
}

/// The plain operator a compound assignment applies
fn compound_base(op: &BinOp) -> BinOp {
    match op {
        BinOp::AddAssign(_) => BinOp::Add(Default::default()),
        BinOp::SubAssign(_) => BinOp::Sub(Default::default()),
        BinOp::MulAssign(_) => BinOp::Mul(Default::default()),
        BinOp::DivAssign(_) => BinOp::Div(Default::default()),
        BinOp::RemAssign(_) => BinOp::Rem(Default::default()),
        BinOp::BitAndAssign(_) => BinOp::BitAnd(Default::default()),
        BinOp::BitOrAssign(_) => BinOp::BitOr(Default::default()),
        BinOp::BitXorAssign(_) => BinOp::BitXor(Default::default()),
        BinOp::ShlAssign(_) => BinOp::Shl(Default::default()),
        _ => BinOp::Shr(Default::default()),
    }
}

/// Whether `e`'s type comes only from its context: an unsuffixed literal, or arithmetic of them
fn is_untyped(e: &Expr) -> bool {
    match e {
        Expr::Lit(l) => matches!(&l.lit, Lit::Int(i) if i.suffix().is_empty()),
        Expr::Paren(p) => is_untyped(&p.expr),
        Expr::Group(g) => is_untyped(&g.expr),
        Expr::Unary(u) => !matches!(u.op, UnOp::Deref(_)) && is_untyped(&u.expr),
        Expr::Binary(b) => {
            !is_shift(&b.op) && is_untyped(&b.left) && is_untyped(&b.right)
                || is_shift(&b.op) && is_untyped(&b.left)
        }
        _ => false,
    }
}

fn is_untyped_lit(e: &Expr) -> bool {
    is_untyped(e)
}

fn sole_expr(b: &Block) -> Option<&Expr> {
    match b.stmts.as_slice() {
        [Stmt::Expr(e, None)]
            if !matches!(
                e,
                Expr::Block(_) | Expr::If(_) | Expr::Match(_) | Expr::While(_) | Expr::Loop(_)
            ) || matches!(e, Expr::If(i) if i.else_branch.is_some() && sole_expr(&i.then_branch).is_some() && i.else_branch.as_ref().is_some_and(|(_, x)| sole_else(x).is_some())) =>
        {
            Some(e)
        }
        _ => None,
    }
}

fn sole_else(e: &Expr) -> Option<&Expr> {
    match e {
        Expr::Block(b) if b.label.is_none() => sole_expr(&b.block),
        Expr::If(i)
            if i.else_branch.is_some()
                && sole_expr(&i.then_branch).is_some()
                && i.else_branch
                    .as_ref()
                    .is_some_and(|(_, x)| sole_else(x).is_some()) =>
        {
            Some(e)
        }
        _ => None,
    }
}

fn expr_kind(e: &Expr) -> &'static str {
    match e {
        Expr::Closure(_) => "closure",
        Expr::Macro(_) => "macro",
        Expr::ForLoop(_) => "for loop",
        Expr::Struct(_) => "struct literal",
        Expr::Range(_) => "range",
        Expr::Let(_) => "let condition",
        Expr::Try(_) => "?",
        Expr::Unsafe(_) => "unsafe block",
        _ => "of this kind",
    }
}

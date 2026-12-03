//! The C dialect: the IR as one self-contained, portable C99 translation unit for a host C
//! compiler (clang, gcc, `zig cc`, MinGW), built into a shared library a Rust host loads
//!
//! The output is the prelude (`prelude.h`: the `ws_*` integer types, the `ws_sink` the
//! host fills in and the helpers), the model's types, constants and functions, all `static`,
//! then the entry points the host calls over a state's packed words: `ws_successors`,
//! `ws_invariants_hold`, `ws_fingerprint`, for a generated model `ws_traced_successors` and
//! `ws_overflow_slot`, for one without the checker's runtime `ws_invariant_failed`, and for a
//! model whose liveness atoms lowered `ws_live_state` and `ws_live_step`
//!
//! C has none of C++'s references, templates or lambdas, so:
//! - an array is a struct around a C array (`ws_aK`), which copies, assigns, passes and
//!   returns by value; a tuple is a struct of fields (`ws_tK`); each gets its own `fill`,
//!   `eq` and `lt` helpers, so arrays and tuples compare lexicographically, as Rust's do
//! - a reference is a pointer, read through `(*p)`
//! - an integer helper is named for its type (`ws_wadd_i32`, `ws_shl_u8`), and an 8- or
//!   16-bit result is converted back, since C promotes those operands to int
//! - an expression block or a short-circuit or select whose arm calls is hoisted into
//!   statements; a labeled block's exit is a `goto` to a label after it, which a value block
//!   precedes by assigning its temporary
//!
//! C leaves the order of most operands open, where Rust evaluates left to right, so an
//! operand that calls (a function, the sink, or a block) is evaluated into a temporary, and so
//! is every operand before it; an expression that does not call is written as one C
//! expression, never hoisted, so what a guard protects stays under it

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::gpu::{Blocker, Kind};
use crate::ir::{
    Arg, BinOp, Block, Const, ConstVal, Expr, ExprKind, Func, Int, Intrinsic, Label, Liveness,
    Local, Module, Pass, Place, SinkCall, Stmt, Ty, UnOp,
};

type R<T> = Result<T, String>;

/// The helpers and types every emitted model starts with
const PRELUDE: &str = include_str!("prelude.h");

/// Whether the emitted text must carry `ws_traced_successors`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trace {
    /// When the model has the slot functions it is written over
    IfPresent,
    /// Always; a model without the slot functions is refused
    Required,
}

/// Emits `m` as C99, or gives the construct that keeps it from the C backend
pub(crate) fn emit(m: &Module, trace: Trace) -> Result<String, Blocker> {
    let traced = match trace {
        Trace::Required => true,
        Trace::IfPresent => m.func("enabled").is_some() && m.func("build").is_some(),
    };
    if traced {
        for name in ["enabled", "build"] {
            if m.func(name).is_none() {
                return Err(untraceable(format!("the model has no {name}")));
            }
        }
    }
    emit_text(m, traced)
}

/// A generated model without the slot functions `ws_traced_successors` calls, which no
/// generator writes
fn untraceable(why: String) -> Blocker {
    Blocker::new(
        Kind::UnsupportedConstruct,
        format!("the counterexample traces cannot be lowered to C: {why}"),
        "none in the spec: report it with the spec",
    )
}

fn emit_text(m: &Module, traced: bool) -> Result<String, Blocker> {
    let mut types = Types::default();
    let model = model_text(&mut types, m).map_err(|why| Blocker::construct("C", why))?;
    let trace = if traced {
        traced_successors(&mut types, m).map_err(untraceable)?
    } else {
        String::new()
    };
    let mut out = String::from(PRELUDE);
    out.push_str("\n/* lowered from the generated Rust model by warpspec-lir */\n");
    if m.widest_int() > 64 {
        out.push_str(
            "#if !defined(WS_HAVE_INT128)\n#error \"this model needs 128-bit integers, which this C compiler lacks (use clang or gcc)\"\n#endif\n",
        );
    }
    // the types go first, though writing the code and the trace is what defines them
    out.push('\n');
    if m.meta.runtime {
        // the checker's runtime (`ws_runtime`, model_abi.h), which the runner installs
        out.push_str("static ws_runtime ws_rt;\n");
    }
    out.push_str(&types.defs);
    out.push_str(&model);
    out.push_str(&trace);
    Ok(out)
}

/// The model's constants and functions and the entry points, defining the types they use in
/// `types`
fn model_text(types: &mut Types, m: &Module) -> R<String> {
    crate::c::entry_points(m)?;
    let mut consts = String::new();
    for c in &m.consts {
        constant(types, c, &mut consts).map_err(|err| format!("constant {}: {err}", c.name))?;
    }
    let mut protos = String::new();
    let mut fns = String::new();
    // the liveness atoms' functions too, when they lowered
    for f in m.all_funcs() {
        let head = head(types, f).map_err(|err| format!("{}: {err}", f.name))?;
        writeln!(protos, "{head};").unwrap();
        let body = FnEmitter::new(types, m, f)
            .run()
            .map_err(|err| format!("{}: {err}", f.name))?;
        write!(fns, "{head} {{\n{body}}}\n\n").unwrap();
    }
    let entries = entry_points(types, m)?;
    let mut out = String::from("\n");
    out.push_str(&consts);
    out.push('\n');
    out.push_str(&protos);
    out.push('\n');
    out.push_str(&fns);
    out.push_str(&entries);
    Ok(out)
}

/// The C type of an integer
fn int_name(i: Int) -> &'static str {
    match i {
        Int::I8 => "ws_i8",
        Int::I16 => "ws_i16",
        Int::I32 => "ws_i32",
        Int::I64 => "ws_i64",
        Int::I128 => "ws_i128",
        Int::U8 => "ws_u8",
        Int::U16 => "ws_u16",
        Int::U32 => "ws_u32",
        Int::U64 => "ws_u64",
        Int::U128 => "ws_u128",
    }
}

/// The suffix of an integer's helpers, `ws_wadd_i32`
fn sfx(i: Int) -> &'static str {
    &int_name(i)[3..]
}

/// `v` as a C literal of type `i`, `v` in range (u128 above i128::MAX as its twin)
fn lit(i: Int, v: i128) -> R<String> {
    if !i.holds(v) && !(i == Int::U128 && v < 0) {
        return Err(format!("literal {v} is out of range for {i:?}"));
    }
    let name = int_name(i);
    Ok(match i {
        Int::U64 => format!("{v}ull"),
        Int::U32 => format!("{v}u"),
        Int::U8 | Int::U16 => format!("(({name}){v}u)"),
        // the most negative value has no positive literal to negate
        Int::I64 if v == i.min() => "(-9223372036854775807ll - 1ll)".into(),
        Int::I64 if v < 0 => format!("({v}ll)"),
        Int::I64 => format!("{v}ll"),
        Int::I32 if v == i.min() => "(-2147483647 - 1)".into(),
        Int::I32 if v < 0 => format!("({v})"),
        Int::I32 => v.to_string(),
        Int::I8 | Int::I16 => format!("(({name})({v}))"),
        // C has no 128-bit literals: build one from its 64-bit halves
        Int::U128 | Int::I128 => {
            let bits = v as u128;
            let (hi, lo) = ((bits >> 64) as u64, bits as u64);
            let wide = if hi == 0 {
                format!("((ws_u128){lo}ull)")
            } else {
                format!("((((ws_u128){hi}ull) << 64) | (ws_u128){lo}ull)")
            };
            if i == Int::I128 {
                format!("((ws_i128){wide})")
            } else {
                wide
            }
        }
    })
}

/// The aggregate types met so far, each defined after the types of its parts, with its helpers
#[derive(Default)]
struct Types {
    seen: Vec<Ty>,
    defs: String,
}

impl Types {
    fn name(&mut self, t: &Ty) -> R<String> {
        Ok(match t {
            Ty::Bool => "bool".into(),
            Ty::Int(i) => int_name(*i).into(),
            Ty::Unit => "void".into(),
            Ty::Array(..) | Ty::Tuple(_) => self.aggregate(t)?,
        })
    }

    fn aggregate(&mut self, t: &Ty) -> R<String> {
        let prefix = if matches!(t, Ty::Array(..)) {
            "ws_a"
        } else {
            "ws_t"
        };
        if let Some(k) = self.seen.iter().position(|x| x == t) {
            return Ok(format!("{prefix}{k}"));
        }
        // C has no object of type void, so no array element or tuple field can be a unit
        let parts: &[Ty] = match t {
            Ty::Array(e, _) => std::slice::from_ref(e),
            Ty::Tuple(ts) => ts,
            _ => &[],
        };
        if parts.contains(&Ty::Unit) {
            return Err(format!("an aggregate of unit values, {t:?}"));
        }
        // the parts' types are defined first
        let mut def = String::new();
        match t {
            Ty::Array(e, n) => {
                let en = self.name(e)?;
                let k = self.seen.len();
                let a = format!("ws_a{k}");
                if *n == 0 {
                    // C has no empty array, so one unread element stands in; every empty
                    // array is equal and none is less
                    write!(
                        def,
                        "typedef struct {{ {en} v[1]; }} {a};\n\
                         WS_FN {a} {a}_fill({en} x) {{\n    {a} a;\n    a.v[0] = x;\n    return a;\n}}\n\
                         WS_FN bool {a}_eq({a} a, {a} b) {{\n    (void)a;\n    (void)b;\n    return true;\n}}\n\
                         WS_FN bool {a}_lt({a} a, {a} b) {{\n    (void)a;\n    (void)b;\n    return false;\n}}\n"
                    )
                    .unwrap();
                    self.seen.push(t.clone());
                    self.defs.push_str(&def);
                    return Ok(a);
                }
                let eq = self.cmp(e, "eq", "a.v[i]", "b.v[i]")?;
                let lt = self.cmp(e, "lt", "a.v[i]", "b.v[i]")?;
                write!(
                    def,
                    "typedef struct {{ {en} v[{n}]; }} {a};\n\
                     WS_FN {a} {a}_fill({en} x) {{\n    {a} a;\n    size_t i;\n    for (i = 0; i < {n}; i++) {{\n        a.v[i] = x;\n    }}\n    return a;\n}}\n\
                     WS_FN bool {a}_eq({a} a, {a} b) {{\n    size_t i;\n    for (i = 0; i < {n}; i++) {{\n        if (!{eq}) {{\n            return false;\n        }}\n    }}\n    return true;\n}}\n\
                     WS_FN bool {a}_lt({a} a, {a} b) {{\n    size_t i;\n    for (i = 0; i < {n}; i++) {{\n        if (!{eq}) {{\n            return {lt};\n        }}\n    }}\n    return false;\n}}\n"
                )
                .unwrap();
            }
            Ty::Tuple(ts) => {
                if ts.is_empty() {
                    return Err("a unit value".into());
                }
                let names = ts.iter().map(|t| self.name(t)).collect::<R<Vec<_>>>()?;
                let k = self.seen.len();
                let a = format!("ws_t{k}");
                let fields: String = names
                    .iter()
                    .enumerate()
                    .map(|(j, n)| format!(" {n} f{j};"))
                    .collect();
                let eqs = ts
                    .iter()
                    .enumerate()
                    .map(|(j, t)| self.cmp(t, "eq", &format!("a.f{j}"), &format!("b.f{j}")))
                    .collect::<R<Vec<_>>>()?;
                let mut lt = String::new();
                for (j, t) in ts.iter().enumerate() {
                    let l = self.cmp(t, "lt", &format!("a.f{j}"), &format!("b.f{j}"))?;
                    write!(lt, "    if (!{}) {{\n        return {l};\n    }}\n", eqs[j]).unwrap();
                }
                write!(
                    def,
                    "typedef struct {{{fields} }} {a};\n\
                     WS_FN bool {a}_eq({a} a, {a} b) {{\n    return {};\n}}\n\
                     WS_FN bool {a}_lt({a} a, {a} b) {{\n{lt}    return false;\n}}\n",
                    eqs.join(" && ")
                )
                .unwrap();
            }
            _ => unreachable!("an aggregate"),
        }
        let k = self.seen.len();
        self.seen.push(t.clone());
        self.defs.push_str(&def);
        Ok(format!("{prefix}{k}"))
    }

    /// `a` and `b`, of type `t`, compared by `eq` or `lt`
    fn cmp(&mut self, t: &Ty, which: &str, a: &str, b: &str) -> R<String> {
        Ok(match t {
            Ty::Array(..) | Ty::Tuple(_) => format!("{}_{which}({a}, {b})", self.aggregate(t)?),
            _ if which == "eq" => format!("({a} == {b})"),
            _ => format!("({a} < {b})"),
        })
    }

    /// The helper prefix of an aggregate type, `ws_a3`
    fn helper(&mut self, t: &Ty) -> R<String> {
        match t {
            Ty::Array(..) | Ty::Tuple(_) => self.aggregate(t),
            _ => Err(format!("a helper of the scalar type {t:?}")),
        }
    }
}

fn constant(types: &mut Types, c: &Const, out: &mut String) -> R<()> {
    let t = types.name(&c.ty)?;
    let v = const_init(&c.value, &c.ty)?;
    writeln!(out, "static const {t} m_{} WS_UNUSED = {v};", c.name).unwrap();
    Ok(())
}

/// The initializer of a constant of type `t`, fully braced
/// Whether `t` is an array of no elements, whose one C element stands in for none
fn is_empty(t: &Ty) -> bool {
    matches!(t, Ty::Array(_, 0))
}

/// Element `i` of the array `b`; of an empty array, where Rust panics, the index is evaluated
/// and the process stops, as Cranelift's bounds trap stops it, rather than reading the stand-in
fn element(b: &str, i: &str, empty: bool) -> String {
    if empty {
        format!("{b}.v[((void)({i}), ws_empty_index())]")
    } else {
        format!("{b}.v[{i}]")
    }
}

/// A fully braced zero initializer of `t`, which strict C99 takes where `{ 0 }` warns; an
/// array's first element stands for the rest
fn zero_init(t: &Ty) -> String {
    match t {
        Ty::Array(e, _) => format!("{{ {{ {} }} }}", zero_init(e)),
        Ty::Tuple(ts) => {
            let parts: Vec<String> = ts.iter().map(zero_init).collect();
            format!("{{ {} }}", parts.join(", "))
        }
        Ty::Bool | Ty::Int(_) | Ty::Unit => "0".into(),
    }
}

fn const_init(v: &ConstVal, t: &Ty) -> R<String> {
    Ok(match (v, t) {
        (ConstVal::Int(v), Ty::Int(i)) => lit(*i, *v)?,
        (ConstVal::Bool(b), Ty::Bool) => b.to_string(),
        // the stand-in element of an empty array is never read
        (ConstVal::Array(vs), Ty::Array(..)) if vs.is_empty() => zero_init(t),
        (ConstVal::Array(vs), Ty::Array(e, n)) if vs.len() as u64 == *n => {
            let parts = vs.iter().map(|v| const_init(v, e)).collect::<R<Vec<_>>>()?;
            format!("{{ {{ {} }} }}", parts.join(", "))
        }
        (ConstVal::Tuple(vs), Ty::Tuple(ts)) if vs.len() == ts.len() => {
            let parts = vs
                .iter()
                .zip(ts)
                .map(|(v, t)| const_init(v, t))
                .collect::<R<Vec<_>>>()?;
            format!("{{ {} }}", parts.join(", "))
        }
        _ => return Err(format!("a constant value that is not a {t:?}")),
    })
}

/// The name of a function's sink parameter
const SINK: &str = "ws_k";

fn local_name(f: &Func, l: Local) -> R<String> {
    f.locals
        .get(l.0 as usize)
        .map(|d| format!("l_{}", d.name))
        .ok_or_else(|| format!("unknown local {}", l.0))
}

fn head(types: &mut Types, f: &Func) -> R<String> {
    let mut ps = Vec::new();
    for p in &f.params {
        let l = f
            .locals
            .get(p.local.0 as usize)
            .ok_or("a parameter of no local")?;
        let t = types.name(&l.ty)?;
        let n = local_name(f, p.local)?;
        ps.push(match p.pass {
            Pass::Value => format!("{t} {n}"),
            Pass::Ref => format!("const {t} *{n}"),
            Pass::RefMut => format!("{t} *{n}"),
        });
    }
    if f.sink {
        ps.push(format!("ws_sink *{SINK}"));
    }
    if ps.is_empty() {
        ps.push("void".into());
    }
    Ok(format!(
        "WS_FN {} m_{}({})",
        types.name(&f.ret)?,
        f.name,
        ps.join(", ")
    ))
}

/// Whether the C code has `ws_invariant_failed`, which checks one invariant alone: a model
/// without the checker's runtime whose generator wrote `invariant_failed`
pub(crate) fn invariant_failed(m: &Module) -> bool {
    !m.meta.runtime && m.func("invariant_failed").is_some()
}

/// The entry points the host calls, over a state's packed words
fn entry_points(types: &mut Types, m: &Module) -> R<String> {
    let state = types.name(&state_ty(m))?;
    let deadlock = m
        .consts
        .iter()
        .find_map(|c| match (c.name.as_str(), &c.value) {
            ("CHECK_DEADLOCK", ConstVal::Bool(b)) => Some(*b),
            _ => None,
        })
        .ok_or("the model has no CHECK_DEADLOCK")?;
    let mut out = format!(
        "#define WS_WORDS {words}\n\
         static const bool ws_check_deadlock WS_UNUSED = {deadlock};\n\
         static WS_UNUSED uint32_t ws_successors(const uint64_t *s, ws_sink *sink) {{\n    return m_successors((const {state} *)s, sink);\n}}\n\
         static WS_UNUSED uint32_t ws_invariants_hold(const uint64_t *s) {{\n    return m_invariants_hold((const {state} *)s);\n}}\n\
         static WS_UNUSED uint64_t ws_fingerprint(const uint64_t *s) {{\n    return m_fingerprint((const {state} *)s);\n}}\n",
        words = m.meta.words,
    );
    // under the checker's runtime each invariant's effects run only in `invariants_hold`
    if invariant_failed(m) {
        write!(
            out,
            "#define WS_INVARIANT_FAILED 1\n\
             static WS_UNUSED uint32_t ws_invariant_failed(const uint64_t *s, uint32_t k) {{\n    return m_invariant_failed((const {state} *)s, k);\n}}\n"
        )
        .unwrap();
    }
    // the atoms set bits in `out`, which the caller zeroes and sizes to WS_LIVE_SW or
    // WS_LIVE_EW words (one at least), as the Rust model's `live` module does
    if let Liveness::Lowered(l) = &m.live {
        let (sw, ew) = (l.state_words(), l.step_words());
        let sa = types.name(&Ty::Array(Box::new(Ty::Int(Int::U64)), sw))?;
        let ea = types.name(&Ty::Array(Box::new(Ty::Int(Int::U64)), ew))?;
        write!(
            out,
            "#define WS_LIVE_SW {sw}\n\
             #define WS_LIVE_EW {ew}\n\
             static WS_UNUSED uint32_t ws_live_state(const uint64_t *s, bool init, uint64_t *out) {{\n    return m_live_state((const {state} *)s, init, ({sa} *)out);\n}}\n\
             static WS_UNUSED uint32_t ws_live_step(const uint64_t *s, const uint64_t *t, bool real, uint64_t *out) {{\n    return m_live_step((const {state} *)s, (const {state} *)t, real, ({ea} *)out);\n}}\n",
        )
        .unwrap();
    }
    Ok(out)
}

fn state_ty(m: &Module) -> Ty {
    Ty::Array(Box::new(Ty::Int(Int::U64)), m.meta.words)
}

/// `ws_traced_successors`: the model's successors with the slot that built each, in the order
/// `successors` emits them, as the generated Rust `trace::successors` walks them over the slot
/// functions every generated model has, `enabled`, `build` and, for a family slot, `cursor_done`;
/// and `ws_overflow_slot`: 1 + the first slot whose action overflows, as `trace::overflows`
/// finds it, or 0
fn traced_successors(types: &mut Types, m: &Module) -> R<String> {
    let state_t = state_ty(m);
    let state = types.name(&state_t)?;
    let param = |f: &Func, k: usize| -> Option<(Pass, Ty)> {
        let p = f.params.get(k)?;
        Some((p.pass, f.locals.get(p.local.0 as usize)?.ty.clone()))
    };
    let enabled = m.func("enabled").ok_or("the model has no enabled")?;
    let mask_words = match (&enabled.ret, enabled.params.len(), param(enabled, 0)) {
        (Ty::Array(e, n), 1, Some((Pass::Ref, t))) if **e == Ty::Int(Int::U64) && t == state_t => {
            *n
        }
        _ => return Err("enabled: not fn(&State) -> [u64; MASK_WORDS]".into()),
    };
    let mask = types.name(&enabled.ret)?;
    let build = m.func("build").ok_or("the model has no build")?;
    let base = build.ret == Ty::Int(Int::U32)
        && !build.sink
        && param(build, 0) == Some((Pass::Ref, state_t.clone()))
        && param(build, 1) == Some((Pass::RefMut, state_t.clone()))
        && param(build, 2) == Some((Pass::Value, Ty::Int(Int::U32)));
    let family = match (base, build.params.len(), m.func("cursor_done")) {
        (true, 3, None) => None,
        (true, 4, Some(done)) => {
            let (pass, it) = param(build, 3).ok_or("build: no cursor")?;
            let ok = pass == Pass::RefMut
                && matches!(&it, Ty::Array(e, _) if **e == Ty::Int(Int::U64))
                && done.ret == Ty::Bool
                && done.params.len() == 1
                && param(done, 0) == Some((Pass::Ref, it.clone()));
            if !ok {
                return Err("cursor_done: not fn(&[u64; FAM]) -> bool over build's cursor".into());
            }
            Some(types.name(&it)?)
        }
        _ => {
            return Err("build: not fn(&State, &mut State, u32[, &mut [u64; FAM]]) -> u32".into());
        }
    };
    for status in ["BUILT", "OVERFLOW"] {
        if !m
            .consts
            .iter()
            .any(|c| c.name == status && c.ty == Ty::Int(Int::U32))
        {
            return Err(format!("the model has no {status}"));
        }
    }
    let (open, cursor, close) = match &family {
        Some(it) => (
            format!(
                "            {it} it = {it}_fill(0ull);\n            for (;;) {{\n"
            ),
            ", &it",
            "                if (m_cursor_done(&it)) {\n                    break;\n                }\n            }\n".to_string(),
        ),
        None => ("            {\n".to_string(), "", "            }\n".to_string()),
    };
    // a model that runs TLC's runtime operators builds every slot in order, as its
    // `successors` does, so a slot's guard reads the registers the slots before it wrote
    let (take, bits) = if m.meta.runtime {
        let n = m
            .consts
            .iter()
            .find_map(|c| match (c.name.as_str(), &c.value) {
                ("SLOTS", ConstVal::Int(v)) => Some(*v),
                _ => None,
            })
            .ok_or("the model has no SLOTS")?;
        (
            String::new(),
            format!(
                "w * 64u + 64u <= {n}u ? ~0ull : (w * 64u >= {n}u ? 0ull : (1ull << ({n}u - w * 64u)) - 1ull)"
            ),
        )
    } else {
        (
            format!("\x20   {mask} m = m_enabled(st);\n"),
            "m.v[w]".to_string(),
        )
    };
    // the walk over each enabled slot's builds, running `on` with `r`, the status, and `t`
    let walk = |head: &str, on: &str, tail: &str| {
        format!(
            "{head} {{\n\
             \x20   const {state} *st = (const {state} *)s;\n\
             {take}\
             \x20   uint32_t w;\n\
             \x20   for (w = 0; w < {mask_words}u; w++) {{\n\
             \x20       uint64_t b = {bits};\n\
             \x20       while (b != 0) {{\n\
             \x20           uint32_t k = w * 64u + ws_trailing_zeros_u64(b);\n\
             \x20           b &= b - 1;\n\
             {open}\
             \x20               {state} t = *st;\n\
             \x20               uint32_t r = m_build(st, &t, k{cursor});\n\
             {on}\
             {close}\
             \x20       }}\n\
             \x20   }}\n\
             {tail}\
             }}\n"
        )
    };
    let traced = walk(
        "static WS_UNUSED void ws_traced_successors(const uint64_t *s,\n    void (*f)(void *user, uint32_t slot, const uint64_t *t), void *user)",
        // once per copy, as `ws_successors` emits them
        "                if ((r & 3u) == m_BUILT) {\n                    uint32_t j;\n                    for (j = r >> 2; j > 0u; j--) {\n                        f(user, k, t.v);\n                    }\n                }\n",
        "",
    );
    let overflow = walk(
        "static WS_UNUSED uint32_t ws_overflow_slot(const uint64_t *s)",
        "                if ((r & 3u) == m_OVERFLOW && (r >> 2) > 0u) {\n                    return k + 1u;\n                }\n",
        "    return 0u;\n",
    );
    Ok(traced + &overflow)
}

/// What a function's body needs known before it is written
#[derive(Default)]
struct Facts {
    /// Locals that are C pointers: reference parameters and reference bindings
    ptrs: HashSet<u32>,
    /// Labels some exit leaves, which need a C label
    exited: HashSet<u32>,
    /// Locals read somewhere; any other gets a `(void)` so C does not warn of it
    read: HashSet<u32>,
}

impl Facts {
    fn of(f: &Func) -> Self {
        let mut x = Facts::default();
        for p in &f.params {
            if p.pass != Pass::Value {
                x.ptrs.insert(p.local.0);
            }
        }
        x.block(&f.body);
        x
    }

    fn block(&mut self, b: &Block) {
        b.stmts.iter().for_each(|s| self.stmt(s));
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Let { init, .. } => self.expr(init),
            Stmt::LetRef { local, place, .. } => {
                self.ptrs.insert(local.0);
                self.read.insert(place.root().0);
                self.place(place);
            }
            Stmt::Assign { place, value } => {
                self.expr(value);
                self.place(place);
            }
            Stmt::Expr(e) | Stmt::Return(Some(e)) => self.expr(e),
            Stmt::Exit { label, value } => {
                self.exited.insert(label.0);
                if let Some(e) = value {
                    self.expr(e);
                }
            }
            Stmt::If { cond, then, els } => {
                self.expr(cond);
                self.block(then);
                if let Some(els) = els {
                    self.block(els);
                }
            }
            Stmt::While { cond, body } => {
                self.expr(cond);
                self.block(body);
            }
            Stmt::Loop { body } | Stmt::Labeled { body, .. } | Stmt::Block(body) => {
                self.block(body)
            }
            Stmt::Switch { scrutinee, arms } => {
                self.expr(scrutinee);
                arms.iter().for_each(|a| self.block(&a.body));
            }
            Stmt::Break | Stmt::Continue | Stmt::Return(None) => {}
        }
    }

    /// A place's indices; its root is not read by being written
    fn place(&mut self, p: &Place) {
        match p {
            Place::Local(_) => {}
            Place::Index(b, i) => {
                self.place(b);
                self.expr(i);
            }
            Place::Field(b, _) => self.place(b),
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::Const(_) => {}
            ExprKind::Local(l) => {
                self.read.insert(l.0);
            }
            ExprKind::Unary(_, x)
            | ExprKind::Cast(x)
            | ExprKind::Field(x, _)
            | ExprKind::Fill(x)
            | ExprKind::Sink(SinkCall::Emit(x)) => self.expr(x),
            ExprKind::Sink(_) => {}
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Select(c, a, b) => {
                self.expr(c);
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Intrinsic(_, xs)
            | ExprKind::Array(xs)
            | ExprKind::Tuple(xs)
            | ExprKind::Host(_, xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Call { args, .. } => {
                for a in args {
                    match a {
                        Arg::Value(x) => self.expr(x),
                        Arg::Place(p) => {
                            self.read.insert(p.root().0);
                            self.place(p);
                        }
                    }
                }
            }
            ExprKind::Block { body, .. } => self.block(body),
        }
    }
}

/// Whether a block cannot run off its end: its last statement jumps
fn ends_in_jump(b: &Block) -> bool {
    matches!(
        b.stmts.last(),
        Some(Stmt::Return(_) | Stmt::Exit { .. } | Stmt::Break | Stmt::Continue)
    )
}

/// Whether evaluating `e` reads nothing that can change, so it needs no temporary to keep its
/// place in Rust's order
fn fixed(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Int(_) | ExprKind::Bool(_) | ExprKind::Const(_)
    )
}

/// Whether `e` is a chain of indices and fields over a local or a constant, which C reads in
/// place
fn is_lvalue(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Local(_) | ExprKind::Const(_) => true,
        ExprKind::Index(a, _) | ExprKind::Field(a, _) => is_lvalue(a),
        _ => false,
    }
}

/// `c` without one pair of parentheses around all of it, for a condition, where clang warns
/// of `if ((a == b))`
fn bare(c: &str) -> &str {
    let b = c.as_bytes();
    if b.first() != Some(&b'(') || b.last() != Some(&b')') {
        return c;
    }
    let mut depth = 0i32;
    for (k, &ch) in b.iter().enumerate() {
        match ch {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                // the first parenthesis closes before the end, so it does not enclose it all
                if depth == 0 && k + 1 != b.len() {
                    return c;
                }
            }
            _ => {}
        }
    }
    &c[1..c.len() - 1]
}

/// `c` in one pair of parentheses
fn paren(c: &str) -> String {
    if bare(c).len() != c.len() {
        c.to_string()
    } else {
        format!("({c})")
    }
}

/// Emits one function's body
struct FnEmitter<'a> {
    t: &'a mut Types,
    m: &'a Module,
    f: &'a Func,
    facts: Facts,
    /// Each open labeled block's value temporary, `None` for a statement block
    blocks: HashMap<u32, Option<String>>,
    out: String,
    ind: usize,
    temps: u32,
}

impl<'a> FnEmitter<'a> {
    fn new(t: &'a mut Types, m: &'a Module, f: &'a Func) -> Self {
        FnEmitter {
            t,
            m,
            f,
            facts: Facts::of(f),
            blocks: HashMap::new(),
            out: String::new(),
            ind: 1,
            temps: 0,
        }
    }

    fn run(mut self) -> R<String> {
        for p in &self.f.params {
            if !self.facts.read.contains(&p.local.0) {
                let n = local_name(self.f, p.local)?;
                self.line(&format!("(void){n};"));
            }
        }
        self.block(&self.f.body)?;
        // the IR never runs off the end of a function with a value
        if self.f.ret != Ty::Unit && !ends_in_jump(&self.f.body) {
            self.line("WS_UNREACHABLE();");
        }
        Ok(self.out)
    }

    fn line(&mut self, s: &str) {
        for _ in 0..self.ind {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn local_ty(&self, l: Local) -> R<&'a Ty> {
        self.f
            .locals
            .get(l.0 as usize)
            .map(|d| &d.ty)
            .ok_or_else(|| format!("unknown local {}", l.0))
    }

    /// A local as a C lvalue, through its pointer for a reference
    /// The type of place `p`
    fn place_ty(&self, p: &Place) -> R<Ty> {
        Ok(match p {
            Place::Local(l) => self
                .f
                .locals
                .get(l.0 as usize)
                .ok_or("a place of no local")?
                .ty
                .clone(),
            Place::Index(b, _) => match self.place_ty(b)? {
                Ty::Array(e, _) => *e,
                _ => return Err("an index into a non-array place".into()),
            },
            Place::Field(b, j) => match self.place_ty(b)? {
                Ty::Tuple(ts) => ts
                    .get(*j as usize)
                    .cloned()
                    .ok_or("a field past the tuple's")?,
                _ => return Err("a field of a non-tuple place".into()),
            },
        })
    }

    fn local(&self, l: Local) -> R<String> {
        let n = local_name(self.f, l)?;
        Ok(if self.facts.ptrs.contains(&l.0) {
            format!("(*{n})")
        } else {
            n
        })
    }

    /// A new temporary's name
    fn fresh(&mut self) -> String {
        self.temps += 1;
        format!("t_{}", self.temps)
    }

    /// `code`, of type `ty`, evaluated now into a new temporary
    fn tmp(&mut self, ty: &Ty, code: &str) -> R<String> {
        let t = self.t.name(ty)?;
        let n = self.fresh();
        self.line(&format!("{t} {n} = {code};"));
        Ok(n)
    }

    fn block(&mut self, b: &Block) -> R<()> {
        b.stmts.iter().try_for_each(|s| self.stmt(s))
    }

    fn nested(&mut self, open: &str, b: &Block, close: &str) -> R<()> {
        self.line(open);
        self.ind += 1;
        self.block(b)?;
        self.ind -= 1;
        self.line(close);
        Ok(())
    }

    fn label(label: Label) -> String {
        format!("L_{}", label.0)
    }

    /// A labeled block's body and the label after it, which its exits jump to
    fn labeled(&mut self, label: Label, value: Option<String>, b: &Block) -> R<()> {
        self.blocks.insert(label.0, value.clone());
        self.line("{");
        self.ind += 1;
        self.block(b)?;
        // a value block leaves by an exit on every path that does not diverge
        if value.is_some() && !ends_in_jump(b) {
            self.line("WS_UNREACHABLE();");
        }
        self.ind -= 1;
        self.line("}");
        self.blocks.remove(&label.0);
        if self.facts.exited.contains(&label.0) {
            self.line(&format!("{}: ;", Self::label(label)));
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> R<()> {
        match s {
            Stmt::Let { local, init } => {
                let ty = self.local_ty(*local)?;
                if *ty == Ty::Unit {
                    return Err("a let of a unit value".into());
                }
                let v = self.expr(init)?;
                let t = self.t.name(ty)?;
                let n = local_name(self.f, *local)?;
                self.line(&format!("{t} {n} = {v};"));
                if !self.facts.read.contains(&local.0) {
                    self.line(&format!("(void){n};"));
                }
            }
            Stmt::LetRef {
                local,
                place,
                mutable,
            } => {
                let t = self.t.name(self.local_ty(*local)?)?;
                let p = self.place(place, place.any(&Expr::has_call))?;
                let n = local_name(self.f, *local)?;
                let q = if *mutable { "" } else { "const " };
                self.line(&format!("{q}{t} *{n} = &{p};"));
                if !self.facts.read.contains(&local.0) {
                    self.line(&format!("(void){n};"));
                }
            }
            Stmt::Assign { place, value } => {
                // Rust evaluates the value, then the place's indices
                let mut v = self.expr(value)?;
                let calls = place.any(&Expr::has_call);
                if (value.has_call() && !matches!(place, Place::Local(_)))
                    || (calls && !fixed(value))
                {
                    v = self.tmp(&value.ty, &v)?;
                }
                let p = self.place(place, calls)?;
                self.line(&format!("{p} = {v};"));
            }
            Stmt::Expr(e) => {
                let c = self.expr(e)?;
                match &e.kind {
                    ExprKind::Call { .. } | ExprKind::Sink(_) | ExprKind::Host(..) => {
                        self.line(&format!("{c};"))
                    }
                    _ if e.ty == Ty::Unit => {}
                    _ => self.line(&format!("(void){};", paren(&c))),
                }
            }
            Stmt::If { cond, then, els } => {
                let c = self.expr(cond)?;
                let open = format!("if ({}) {{", bare(&c));
                match els {
                    None => self.nested(&open, then, "}")?,
                    Some(els) => {
                        self.nested(&open, then, "} else {")?;
                        self.ind += 1;
                        self.block(els)?;
                        self.ind -= 1;
                        self.line("}");
                    }
                }
            }
            Stmt::While { cond, body } if !cond.has_call() => {
                let c = self.expr(cond)?;
                self.nested(&format!("while ({}) {{", bare(&c)), body, "}")?;
            }
            Stmt::While { cond, body } => {
                // the condition's statements run before each test; a `continue` goes back
                // to them, as it goes back to the test in Rust
                self.line("for (;;) {");
                self.ind += 1;
                let c = self.expr(cond)?;
                self.line(&format!("if (!{}) {{", paren(&c)));
                self.line("    break;");
                self.line("}");
                self.block(body)?;
                self.ind -= 1;
                self.line("}");
            }
            Stmt::Loop { body } => self.nested("for (;;) {", body, "}")?,
            Stmt::Break => self.line("break;"),
            Stmt::Continue => self.line("continue;"),
            Stmt::Return(v) => match v {
                Some(v) => {
                    let c = self.expr(v)?;
                    self.line(&format!("return {c};"));
                }
                None => self.line("return;"),
            },
            Stmt::Labeled { label, body } => self.labeled(*label, None, body)?,
            Stmt::Exit { label, value } => {
                let slot = self
                    .blocks
                    .get(&label.0)
                    .cloned()
                    .ok_or("an exit outside its labeled block")?;
                match (slot, value) {
                    (Some(t), Some(v)) => {
                        let c = self.expr(v)?;
                        self.line(&format!("{t} = {c};"));
                    }
                    (None, None) => {}
                    (Some(_), None) => {
                        return Err("an exit without a value from a value block".into());
                    }
                    (None, Some(_)) => {
                        return Err("an exit with a value from a statement block".into());
                    }
                }
                self.line(&format!("goto {};", Self::label(*label)));
            }
            Stmt::Block(b) => self.nested("{", b, "}")?,
            Stmt::Switch { scrutinee, arms } => {
                let it = scrutinee.ty.int().ok_or("switch on a non-integer")?;
                let c = self.expr(scrutinee)?;
                self.line(&format!("switch ({}) {{", bare(&c)));
                for arm in arms {
                    for v in &arm.cases {
                        self.line(&format!("case {}:", lit(it, *v)?));
                    }
                    if arm.default {
                        self.line("default:");
                    }
                    self.ind += 1;
                    self.line("{");
                    self.ind += 1;
                    self.block(&arm.body)?;
                    // no arm falls through, which C would let it
                    if !ends_in_jump(&arm.body) {
                        self.line("WS_UNREACHABLE();");
                    }
                    self.ind -= 1;
                    self.line("}");
                    self.ind -= 1;
                }
                self.line("}");
            }
        }
        Ok(())
    }

    /// A place as a C lvalue; when `fix`, each index that can change is evaluated now into a
    /// temporary, in Rust's order, outermost first
    fn place(&mut self, p: &Place, fix: bool) -> R<String> {
        Ok(match p {
            Place::Local(l) => self.local(*l)?,
            Place::Index(b, i) => {
                let empty = is_empty(&self.place_ty(b)?);
                let b = self.place(b, fix)?;
                let mut ic = self.expr(i)?;
                if fix && !fixed(i) {
                    ic = self.tmp(&i.ty, &ic)?;
                }
                element(&b, &ic, empty)
            }
            Place::Field(b, j) => format!("{}.f{j}", self.place(b, fix)?),
        })
    }

    /// An lvalue chain (see [`is_lvalue`]) as a C lvalue, `fix` as for [`Self::place`]
    fn lvalue(&mut self, e: &Expr, fix: bool) -> R<String> {
        Ok(match &e.kind {
            ExprKind::Local(l) => self.local(*l)?,
            ExprKind::Const(n) => format!("m_{n}"),
            ExprKind::Index(a, i) => {
                let b = self.lvalue(a, fix)?;
                let mut ic = self.expr(i)?;
                if fix && !fixed(i) {
                    ic = self.tmp(&i.ty, &ic)?;
                }
                element(&b, &ic, is_empty(&a.ty))
            }
            ExprKind::Field(a, j) => format!("{}.f{j}", self.lvalue(a, fix)?),
            _ => return Err("an lvalue of another kind".into()),
        })
    }

    /// Operands evaluated in Rust's order: each one before the last that calls is evaluated
    /// into a temporary, and so is that one when anything that can change follows it
    fn operands(&mut self, xs: &[&Expr]) -> R<Vec<String>> {
        let last = xs.iter().rposition(|x| x.has_call());
        let mut out = Vec::with_capacity(xs.len());
        for (k, x) in xs.iter().enumerate() {
            let c = self.expr(x)?;
            let fix = match last {
                Some(j) => k < j || (k == j && xs[j + 1..].iter().any(|y| !fixed(y))),
                None => false,
            };
            out.push(if fix && !fixed(x) {
                self.tmp(&x.ty, &c)?
            } else {
                c
            });
        }
        Ok(out)
    }

    fn expr(&mut self, e: &Expr) -> R<String> {
        let int = e.ty.int();
        Ok(match &e.kind {
            ExprKind::Int(v) => lit(int.ok_or("an integer literal of no integer type")?, *v)?,
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Local(_) | ExprKind::Const(_) => self.lvalue(e, false)?,
            ExprKind::Index(..) | ExprKind::Field(..) if is_lvalue(e) => {
                self.lvalue(e, e.has_call())?
            }
            ExprKind::Index(a, i) => {
                let empty = is_empty(&a.ty);
                if e.has_call() {
                    let ac = self.expr(a)?;
                    let at = self.tmp(&a.ty, &ac)?;
                    let ic = self.expr(i)?;
                    element(&at, &ic, empty)
                } else {
                    element(&paren(&self.expr(a)?), &self.expr(i)?, empty)
                }
            }
            ExprKind::Field(b, j) => format!("{}.f{j}", paren(&self.expr(b)?)),
            ExprKind::Unary(op, x) => {
                let c = self.expr(x)?;
                match op {
                    UnOp::Not => format!("(!{})", paren(&c)),
                    UnOp::BitNot => {
                        let i = int.ok_or("a bitwise not of a non-integer")?;
                        narrow(i, format!("(~{})", paren(&c)))
                    }
                    UnOp::Neg => {
                        let i = int.ok_or("negation of a non-integer")?;
                        format!("ws_wneg_{}({c})", sfx(i))
                    }
                }
            }
            ExprKind::Binary(op, l, r) => self.binary(*op, l, r, e)?,
            ExprKind::Intrinsic(k, args) => self.intrinsic(*k, args)?,
            ExprKind::Cast(x) => {
                let c = self.expr(x)?;
                if x.ty == e.ty {
                    c
                } else {
                    let i = int.ok_or("a cast to a non-integer")?;
                    format!("(({}){})", int_name(i), paren(&c))
                }
            }
            ExprKind::Call { func, args, sink } => self.call(func, args, *sink)?,
            ExprKind::Host(f, args) => {
                if f.is_visit() {
                    return Err(format!(
                        "{}: a trace decoder's call, which the C lowering does not write",
                        f.name()
                    ));
                }
                // the generator passes the runtime temps and literals, which call nothing
                if args.iter().any(Expr::has_call) {
                    return Err(format!("rt::{}: an argument that calls", f.name()));
                }
                let cs = args.iter().map(|a| self.expr(a)).collect::<R<Vec<_>>>()?;
                format!("ws_rt.{}({})", f.name(), cs.join(", "))
            }
            ExprKind::Sink(s) => {
                if !self.f.sink {
                    return Err("a sink call from a function without one".into());
                }
                match s {
                    // lower_model refuses a model that checks pruned states first
                    SinkCall::Pruned(_) => {
                        return Err(
                            "a check on a pruned state, which this backend does not make".into(),
                        );
                    }
                    SinkCall::Generated => format!("ws_sink_generated({SINK})"),
                    SinkCall::Overflow => format!("ws_sink_overflow({SINK})"),
                    SinkCall::Emit(x) => {
                        if x.ty != state_ty(self.m) {
                            return Err(format!(
                                "an emitted state of type {:?} in a model of {} words",
                                x.ty, self.m.meta.words
                            ));
                        }
                        let words = if is_lvalue(x) {
                            self.lvalue(x, x.has_call())?
                        } else {
                            let c = self.expr(x)?;
                            self.tmp(&x.ty, &c)?
                        };
                        format!("ws_sink_emit({SINK}, {words}.v)")
                    }
                }
            }
            ExprKind::Select(c, x, y) => {
                let cc = self.expr(c)?;
                if x.has_call() || y.has_call() {
                    let t = self.t.name(&e.ty)?;
                    let n = self.fresh();
                    self.line(&format!("{t} {n};"));
                    self.line(&format!("if ({}) {{", bare(&cc)));
                    self.ind += 1;
                    let xc = self.expr(x)?;
                    self.line(&format!("{n} = {xc};"));
                    self.ind -= 1;
                    self.line("} else {");
                    self.ind += 1;
                    let yc = self.expr(y)?;
                    self.line(&format!("{n} = {yc};"));
                    self.ind -= 1;
                    self.line("}");
                    n
                } else {
                    format!("({cc} ? {} : {})", self.expr(x)?, self.expr(y)?)
                }
            }
            ExprKind::Array(parts) => {
                let t = self.t.name(&e.ty)?;
                if parts.is_empty() {
                    // C has no empty initializer; the stand-in element is never read
                    return Ok(format!("(({t}){})", zero_init(&e.ty)));
                }
                let cs = self.operands(&parts.iter().collect::<Vec<_>>())?;
                format!("(({t}){{{{{}}}}})", cs.join(", "))
            }
            ExprKind::Fill(v) => {
                e.ty.array().ok_or("a fill of a non-array")?;
                let h = self.t.helper(&e.ty)?;
                format!("{h}_fill({})", self.expr(v)?)
            }
            ExprKind::Tuple(parts) => {
                if parts.is_empty() {
                    return Err("a unit value".into());
                }
                let t = self.t.name(&e.ty)?;
                let cs = self.operands(&parts.iter().collect::<Vec<_>>())?;
                format!("(({t}){{{}}})", cs.join(", "))
            }
            ExprKind::Block { label, body } => {
                if e.ty == Ty::Unit {
                    return Err("a value block of no value".into());
                }
                let t = self.t.name(&e.ty)?;
                let n = self.fresh();
                self.line(&format!("{t} {n};"));
                self.labeled(*label, Some(n.clone()), body)?;
                n
            }
        })
    }

    fn call(&mut self, func: &str, args: &[Arg], sink: bool) -> R<String> {
        let callee = self
            .m
            .func(func)
            .ok_or_else(|| format!("a call of unknown function {func}"))?;
        if args.len() != callee.params.len() || sink != callee.sink {
            return Err(format!("a call of {func} that does not fit its signature"));
        }
        if sink && !self.f.sink {
            return Err(format!("{func}: a sink call from a function without one"));
        }
        let calls = |a: &Arg| match a {
            Arg::Value(x) => x.has_call(),
            Arg::Place(p) => p.any(&Expr::has_call),
        };
        let fixed_arg = |a: &Arg| matches!(a, Arg::Value(x) if fixed(x));
        let last = args.iter().rposition(calls);
        let mut cs = Vec::with_capacity(args.len() + 1);
        for (k, (a, p)) in args.iter().zip(&callee.params).enumerate() {
            // as `operands`: in Rust's order, each argument before the last that calls is
            // evaluated now
            let fix = match last {
                Some(j) => k < j || (k == j && args[j + 1..].iter().any(|b| !fixed_arg(b))),
                None => false,
            };
            let pty = &callee
                .locals
                .get(p.local.0 as usize)
                .ok_or("a parameter of no local")?
                .ty;
            let c = match (a, p.pass) {
                (Arg::Value(x), Pass::Value) => {
                    let c = self.expr(x)?;
                    if fix && !fixed(x) {
                        self.tmp(&x.ty, &c)?
                    } else {
                        c
                    }
                }
                (Arg::Value(x), Pass::Ref) if is_lvalue(x) => {
                    let lv = self.lvalue(x, fix || x.has_call())?;
                    self.pointer(pty, false, &format!("&{lv}"), fix && !fixed(x))?
                }
                (Arg::Value(x), Pass::Ref) => {
                    // a reference to a temporary, which C spells as a variable's address
                    let c = self.expr(x)?;
                    let t = self.tmp(&x.ty, &c)?;
                    format!("&{t}")
                }
                (Arg::Value(_), Pass::RefMut) => {
                    return Err(format!("{func}: a value for a &mut parameter"));
                }
                (Arg::Place(pl), Pass::Ref | Pass::RefMut) => {
                    let pc = self.place(pl, fix || pl.any(&Expr::has_call))?;
                    self.pointer(pty, p.pass == Pass::RefMut, &format!("&{pc}"), fix)?
                }
                (Arg::Place(pl), Pass::Value) => {
                    let pc = self.place(pl, fix || pl.any(&Expr::has_call))?;
                    if fix { self.tmp(pty, &pc)? } else { pc }
                }
            };
            cs.push(c);
        }
        if sink {
            cs.push(SINK.into());
        }
        Ok(format!("m_{func}({})", cs.join(", ")))
    }

    /// The address `addr` of a `ty`, into a pointer temporary when `fix`
    fn pointer(&mut self, ty: &Ty, mutable: bool, addr: &str, fix: bool) -> R<String> {
        if !fix {
            return Ok(addr.to_string());
        }
        let t = self.t.name(ty)?;
        let n = self.fresh();
        let q = if mutable { "" } else { "const " };
        self.line(&format!("{q}{t} *{n} = {addr};"));
        Ok(n)
    }

    fn binary(&mut self, op: BinOp, l: &Expr, r: &Expr, e: &Expr) -> R<String> {
        if matches!(op, BinOp::And | BinOp::Or) {
            let lc = self.expr(l)?;
            if !r.has_call() {
                let rc = self.expr(r)?;
                let sym = if op == BinOp::And { "&&" } else { "||" };
                return Ok(format!("({lc} {sym} {rc})"));
            }
            // the right operand runs only when the left does not decide
            let t = self.tmp(&Ty::Bool, &lc)?;
            let test = if op == BinOp::And {
                t.clone()
            } else {
                format!("!{t}")
            };
            self.line(&format!("if ({test}) {{"));
            self.ind += 1;
            let rc = self.expr(r)?;
            self.line(&format!("{t} = {rc};"));
            self.ind -= 1;
            self.line("}");
            return Ok(t);
        }
        let [lc, rc]: [String; 2] = self.operands(&[l, r])?.try_into().expect("two operands");
        if matches!(op, BinOp::Shl | BinOp::Shr) {
            let i = e.ty.int().ok_or("a shift of a non-integer")?;
            return Ok(self.shift(op == BinOp::Shr, i, &lc, &rc, &r.ty));
        }
        if op.is_cmp() && matches!(l.ty, Ty::Array(..) | Ty::Tuple(_)) {
            // aggregates compare lexicographically, as Rust's do
            let h = self.t.helper(&l.ty)?;
            return Ok(match op {
                BinOp::Eq => format!("{h}_eq({lc}, {rc})"),
                BinOp::Ne => format!("(!{h}_eq({lc}, {rc}))"),
                BinOp::Lt => format!("{h}_lt({lc}, {rc})"),
                BinOp::Gt => format!("{h}_lt({rc}, {lc})"),
                BinOp::Le => format!("(!{h}_lt({rc}, {lc}))"),
                _ => format!("(!{h}_lt({lc}, {rc}))"),
            });
        }
        let sym = match op {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::And | BinOp::Or | BinOp::Shl | BinOp::Shr => unreachable!("handled above"),
        };
        if op.is_cmp() {
            return Ok(format!("({lc} {sym} {rc})"));
        }
        if e.ty == Ty::Bool {
            // through int, where clang warns of a bitwise operator on bools
            return Ok(format!(
                "((bool)((int){} {sym} (int){}))",
                paren(&lc),
                paren(&rc)
            ));
        }
        let i = e.ty.int().ok_or("arithmetic on a non-integer")?;
        Ok(match op {
            // signed overflow is undefined in C, and an 8- or 16-bit product promotes to an
            // int that 0xffff * 0xffff overflows, so these wrap through the helpers
            BinOp::Add | BinOp::Sub | BinOp::Mul if i.signed() || i.bits() < 32 => {
                let h = match op {
                    BinOp::Add => "wadd",
                    BinOp::Sub => "wsub",
                    _ => "wmul",
                };
                format!("ws_{h}_{}({lc}, {rc})", sfx(i))
            }
            _ => narrow(i, format!("({lc} {sym} {rc})")),
        })
    }

    /// A shift of `lc` (type `i`) by `rc` (of type `amount`), masked to the width
    fn shift(&self, right: bool, i: Int, lc: &str, rc: &str, amount: &Ty) -> String {
        let n = if *amount == Ty::Int(Int::U32) {
            rc.to_string()
        } else {
            format!("(uint32_t){}", paren(rc))
        };
        let h = if right { "shr" } else { "shl" };
        format!("ws_{h}_{}({lc}, {n})", sfx(i))
    }

    fn intrinsic(&mut self, k: Intrinsic, args: &[Expr]) -> R<String> {
        let arity = match k {
            Intrinsic::Abs
            | Intrinsic::CountOnes
            | Intrinsic::TrailingZeros
            | Intrinsic::LeadingZeros
            | Intrinsic::ReverseBits => 1,
            _ => 2,
        };
        if args.len() != arity {
            return Err(format!("{k:?} with {} arguments", args.len()));
        }
        let i = args[0]
            .ty
            .int()
            .ok_or("an integer method of a non-integer")?;
        let cs = self.operands(&args.iter().collect::<Vec<_>>())?;
        if matches!(k, Intrinsic::WrappingShl | Intrinsic::WrappingShr) {
            return Ok(self.shift(k == Intrinsic::WrappingShr, i, &cs[0], &cs[1], &args[1].ty));
        }
        let h = match k {
            Intrinsic::DivEuclid => "div_euclid",
            Intrinsic::RemEuclid => "rem_euclid",
            Intrinsic::Min => "min",
            Intrinsic::Max => "max",
            Intrinsic::Abs if !i.signed() => return Err(format!("abs of a {i:?}")),
            Intrinsic::Abs => "abs",
            Intrinsic::CountOnes => "count_ones",
            Intrinsic::TrailingZeros => "trailing_zeros",
            Intrinsic::LeadingZeros => "leading_zeros",
            Intrinsic::ReverseBits => "reverse_bits",
            Intrinsic::WrappingShl | Intrinsic::WrappingShr => unreachable!("handled above"),
        };
        Ok(format!("ws_{h}_{}({})", sfx(i), cs.join(", ")))
    }
}

/// `code`, of integer type `i`, converted back to `i` when C would have promoted it to int
fn narrow(i: Int, code: String) -> String {
    if i.bits() < 32 {
        format!("(({}){code})", int_name(i))
    } else {
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C has no void objects, so an array or tuple of units is refused instead of emitted
    #[test]
    fn aggregates_of_units_are_refused() {
        let unit = Box::new(Ty::Unit);
        for t in [
            Ty::Array(unit.clone(), 0),
            Ty::Array(unit, 2),
            Ty::Tuple(vec![Ty::Int(Int::U8), Ty::Unit]),
        ] {
            let err = Types::default().name(&t).expect_err("refused");
            assert!(err.contains("unit values"), "{err}");
        }
        assert_eq!(
            Types::default().name(&Ty::Array(Box::new(Ty::Int(Int::U8)), 0)),
            Ok("ws_a0".to_string())
        );
    }
}

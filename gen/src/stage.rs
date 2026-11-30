//! Staged evaluation: TLA+ expressions to constants or Rust code over packed words
//!
//! With the cfg's constants known, most of a spec folds at generation time: quantifier
//! domains, function domains, record shapes and set universes are all constants. What
//! is left depends on the state and becomes Rust code. A value is either a constant
//! (`V::C`) or a runtime piece: an i64, a bool, an index into a finite universe, the
//! words of a bitset, or a packed sequence. Records and functions over constant domains
//! stay generation-time aggregates of runtime pieces, so every field offset is a literal
//!
//! Every runtime piece is bound to a fresh `let vN` in the current block, so code size
//! stays linear in the spec; LLVM removes what a block doesn't use and merges repeats

use crate::cv::{CV, R, Sym, Univ, set_eq};
use crate::ty::{Lay, Layout, Ty};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use tla_mc::ast::{Ast, Bound, Def, PathEl};

#[derive(Clone, Debug)]
pub enum V {
    C(CV),
    /// i64 expression
    I(String),
    /// bool expression
    B(String),
    /// u64 index into the universe
    E(Rc<Univ>, String),
    Rec(Vec<(String, V)>),
    Fun(Vec<(CV, V)>),
    Tup(Vec<V>),
    /// packed sequence of type `Ty::Seq`
    Seq(Rc<Ty>, String),
    /// bitset over the universe: per word, its code and the bits that may be set
    Set(Rc<Univ>, Vec<(String, u64)>),
    /// a set literal with runtime elements, not yet placed in a universe
    Elems(Vec<V>),
}

/// What a failed check means for a successor
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// outside a CONSTRAINT bound: generated, not explored
    Constrained,
    /// outside the encoding: the run must stop with an error
    Overflow,
}

/// One evaluation context: a block of statements, plus, in an action, the branch so far
#[derive(Clone, Default)]
pub struct Cx {
    pub stmts: Vec<String>,
    /// the state array the unprimed variables are read from
    pub src: Option<&'static str>,
    /// primed variables assigned so far (in Init: the variables themselves)
    pub assigns: BTreeMap<String, V>,
    pub init: bool,
    pub checks: Vec<(String, Kind)>,
    /// conditions of the runtime IF/CASE arms being evaluated, which guard checks
    pub conds: Vec<String>,
    pub used_prime: bool,
    /// guards over the current state
    pub pre: Vec<String>,
    /// guards that read primed variables
    pub post: Vec<String>,
    pub cache: HashMap<String, V>,
    pub label: Vec<String>,
    /// how many times the slot's successor is generated, as factors; TLC yields one
    /// successor per branch of a fork, so forks inside a primeless subformula count
    /// branches here instead of becoming one slot each
    pub mult: Vec<V>,
    /// nesting of LET-function bodies entered while counting branches
    pub fn_depth: usize,
}

impl Cx {
    pub fn on(src: &'static str) -> Cx {
        Cx {
            src: Some(src),
            ..Default::default()
        }
    }
}

#[derive(Clone)]
pub enum Bind<'a> {
    Val(V),
    Lazy(&'a Ast, Env<'a>),
    /// an operator: parameters, their arities (None for a LAMBDA), body and scope
    Op(&'a [String], Option<&'a [usize]>, &'a Ast, Env<'a>),
}

pub struct Frame<'a> {
    name: String,
    b: Bind<'a>,
    up: Env<'a>,
}

pub type Env<'a> = Option<Rc<Frame<'a>>>;

pub fn bind<'a>(env: &Env<'a>, name: &str, b: Bind<'a>) -> Env<'a> {
    Some(Rc::new(Frame {
        name: name.to_string(),
        b,
        up: env.clone(),
    }))
}

pub fn lookup<'e, 'a>(env: &'e Env<'a>, name: &str) -> Option<&'e Bind<'a>> {
    let mut e = env;
    while let Some(f) = e {
        if f.name == name {
            return Some(&f.b);
        }
        e = &f.up;
    }
    None
}

/// Standard-module operators, which are not loaded from source, plus CommunityModules
/// folds, whose definitions recurse through CHOOSE
const BUILTIN_OPS: &[&str] = &[
    "Len",
    "Head",
    "Tail",
    "Append",
    "Seq",
    "SubSeq",
    "Cardinality",
    "IsFiniteSet",
    "FoldFunctionOnSet",
    "FoldSet",
    "Range",
];

pub struct Gen<'a> {
    pub defs: HashMap<String, &'a Def>,
    pub vars: Vec<String>,
    pub consts: HashMap<String, CV>,
    pub subst: HashMap<String, String>,
    pub memo: RefCell<HashMap<String, CV>>,
    pub layout: Option<Layout>,
    pub tmp: Cell<usize>,
    /// temp name -> (state array, leaf id) for values read straight from a leaf
    pub reads: RefCell<HashMap<String, (&'static str, usize)>>,
    /// nesting of user operator calls being staged, to stop recursion that never folds
    pub depth: Cell<u32>,
    /// whether an operator (by name and body) calls itself
    pub rec_cache: RefCell<HashMap<(String, usize), bool>>,
}

/// Staging unrolls every call, so recursion must bottom out on generation-time values;
/// this many nested calls means it recurses on a runtime value and never will
const MAX_CALL_DEPTH: u32 = 256;
/// The most constant cases a recursive call's runtime arguments are split into
const MAX_SPLIT: usize = 256;

pub fn mask(width: u32) -> u64 {
    if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    }
}

fn bv(v: &V) -> R<String> {
    match v {
        V::C(CV::Bool(b)) => Ok(b.to_string()),
        V::B(c) => Ok(c.clone()),
        _ => Err(format!("expected a boolean, got {v:?}")),
    }
}

/// The product of a slot's branch-count factors as a u32 expression
pub fn mult_expr(vs: &[V]) -> R<String> {
    if vs.is_empty() {
        return Ok("1u32".into());
    }
    let parts: R<Vec<String>> = vs
        .iter()
        .map(|v| iv(v).map(|x| format!("(({x}) as u32)")))
        .collect();
    Ok(parts?.join(" * "))
}

fn iv(v: &V) -> R<String> {
    match v {
        V::C(CV::Int(i)) => Ok(format!("{i}i64")),
        V::I(c) => Ok(c.clone()),
        _ => Err(format!("expected an integer, got {v:?}")),
    }
}

pub fn is_const(v: &V) -> bool {
    matches!(v, V::C(_))
}

/// Folds an aggregate whose parts are all constant into a constant
fn norm(v: V) -> V {
    match v {
        V::Rec(fs) if fs.iter().all(|(_, v)| is_const(v)) => V::C(CV::rec(
            fs.into_iter()
                .map(|(k, v)| {
                    if let V::C(c) = v {
                        (k, c)
                    } else {
                        unreachable!()
                    }
                })
                .collect(),
        )),
        V::Fun(kv) if kv.iter().all(|(_, v)| is_const(v)) => V::C(CV::fun(
            kv.into_iter()
                .map(|(k, v)| {
                    if let V::C(c) = v {
                        (k, c)
                    } else {
                        unreachable!()
                    }
                })
                .collect(),
        )),
        V::Tup(xs) if xs.iter().all(is_const) => V::C(CV::Tup(
            xs.into_iter()
                .map(|v| if let V::C(c) = v { c } else { unreachable!() })
                .collect(),
        )),
        V::Elems(xs) if xs.iter().all(is_const) => V::C(CV::set(
            xs.into_iter()
                .map(|v| if let V::C(c) = v { c } else { unreachable!() })
                .collect(),
        )),
        v => v,
    }
}

thread_local! {
    /// Values a successor stored into an inferred universe that does not hold them, as
    /// (tag, value); the driver widens those universes and generates again
    pub static WIDEN: RefCell<Vec<(String, CV)>> = const { RefCell::new(Vec::new()) };
}

/// Files a request to widen `u` with `x`, when `u` was inferred and lacks it
pub fn want(u: &Univ, x: &CV) {
    if let Some(t) = &u.tag
        && !u.idx.contains_key(x)
    {
        WIDEN.with(|w| w.borrow_mut().push((t.clone(), x.clone())));
    }
}

/// Every constant a runtime value can take, when that is small and known: enums, Booleans,
/// and records or tuples of them; integers have no recorded range here, so they give None
fn possible(v: &V) -> Option<Vec<CV>> {
    const MAX: usize = 4096;
    Some(match v {
        V::C(c) => vec![c.clone()],
        V::E(u, _) => u.list.clone(),
        V::B(_) => vec![CV::Bool(false), CV::Bool(true)],
        V::Rec(fs) => {
            let mut acc: Vec<Vec<(String, CV)>> = vec![vec![]];
            for (k, f) in fs {
                let ps = possible(f)?;
                if acc.len() * ps.len() > MAX {
                    return None;
                }
                acc = acc
                    .into_iter()
                    .flat_map(|a| {
                        ps.iter()
                            .map(move |p| [a.clone(), vec![(k.clone(), p.clone())]].concat())
                    })
                    .collect();
            }
            acc.into_iter().map(CV::rec).collect()
        }
        V::Tup(xs) => {
            let mut acc: Vec<Vec<CV>> = vec![vec![]];
            for x in xs {
                let ps = possible(x)?;
                if acc.len() * ps.len() > MAX {
                    return None;
                }
                acc = acc
                    .into_iter()
                    .flat_map(|a| {
                        ps.iter()
                            .map(move |p| [a.clone(), vec![p.clone()]].concat())
                    })
                    .collect();
            }
            acc.into_iter().map(CV::Tup).collect()
        }
        _ => return None,
    })
}

/// The graph of a function-like value, constants lifted
fn graph(v: &V) -> Option<Vec<(CV, V)>> {
    match v {
        V::C(c) => c
            .graph()
            .map(|g| g.into_iter().map(|(k, v)| (k, V::C(v))).collect()),
        V::Fun(kv) => Some(kv.clone()),
        V::Rec(fs) => Some(
            fs.iter()
                .map(|(k, v)| (CV::Str(k.clone()), v.clone()))
                .collect(),
        ),
        V::Tup(xs) => Some(
            xs.iter()
                .enumerate()
                .map(|(i, v)| (CV::Int(i as i64 + 1), v.clone()))
                .collect(),
        ),
        _ => None,
    }
}

/// The graph of `v` when its domain is 1..n, so it is a sequence
fn seq_graph(v: &V) -> Option<Vec<(CV, V)>> {
    let g = graph(v)?;
    g.iter()
        .enumerate()
        .all(|(i, (k, _))| *k == CV::Int(i as i64 + 1))
        .then_some(g)
}

/// A function-like value of the same kind as `like`, from a graph
fn regraph(like: &V, g: Vec<(CV, V)>) -> V {
    let out = match like {
        V::Rec(_) | V::C(CV::Rec(_)) => V::Rec(
            g.into_iter()
                .map(|(k, v)| {
                    (
                        if let CV::Str(s) = k {
                            s
                        } else {
                            unreachable!()
                        },
                        v,
                    )
                })
                .collect(),
        ),
        V::Tup(_) | V::C(CV::Tup(_)) => V::Tup(g.into_iter().map(|(_, v)| v).collect()),
        _ => V::Fun(g),
    };
    norm(out)
}

impl<'a> Gen<'a> {
    pub fn t(&self, cx: &mut Cx, ty: &str, expr: String) -> String {
        let n = self.tmp.get();
        self.tmp.set(n + 1);
        cx.stmts.push(format!("let v{n}: {ty} = {expr};"));
        format!("v{n}")
    }

    fn check(&self, cx: &mut Cx, ok: String, kind: Kind) {
        if ok == "true" {
            return;
        }
        let ok = if cx.conds.is_empty() {
            ok
        } else {
            format!("!({}) || ({ok})", cx.conds.join(" && "))
        };
        cx.checks.push((ok, kind));
    }

    // ---- booleans and integers ---------------------------------------------

    pub fn and(&self, cx: &mut Cx, a: V, b: V) -> R<V> {
        Ok(match (&a, &b) {
            (V::C(CV::Bool(false)), _) | (_, V::C(CV::Bool(false))) => V::C(CV::Bool(false)),
            (V::C(CV::Bool(true)), _) => b,
            (_, V::C(CV::Bool(true))) => a,
            _ => V::B(self.t(cx, "bool", format!("{} & {}", bv(&a)?, bv(&b)?))),
        })
    }

    pub fn or(&self, cx: &mut Cx, a: V, b: V) -> R<V> {
        Ok(match (&a, &b) {
            (V::C(CV::Bool(true)), _) | (_, V::C(CV::Bool(true))) => V::C(CV::Bool(true)),
            (V::C(CV::Bool(false)), _) => b,
            (_, V::C(CV::Bool(false))) => a,
            _ => V::B(self.t(cx, "bool", format!("{} | {}", bv(&a)?, bv(&b)?))),
        })
    }

    pub fn not(&self, cx: &mut Cx, a: V) -> R<V> {
        Ok(match a {
            V::C(CV::Bool(b)) => V::C(CV::Bool(!b)),
            V::B(c) => V::B(self.t(cx, "bool", format!("!{c}"))),
            _ => return Err(format!("~ of a non-boolean {a:?}")),
        })
    }

    fn arith(&self, cx: &mut Cx, op: &str, a: V, b: V) -> R<V> {
        if let (V::C(CV::Int(x)), V::C(CV::Int(y))) = (&a, &b) {
            let (x, y) = (*x, *y);
            return Ok(V::C(match op {
                "+" => CV::Int(x + y),
                "-" => CV::Int(x - y),
                "*" => CV::Int(x * y),
                "\\div" => CV::Int(x.div_euclid(y)),
                "%" => CV::Int(x.rem_euclid(y)),
                "^" => CV::Int(x.pow(y as u32)),
                "<" => CV::Bool(x < y),
                "<=" | "=<" | "\\leq" => CV::Bool(x <= y),
                ">" => CV::Bool(x > y),
                ">=" | "\\geq" => CV::Bool(x >= y),
                _ => return Err(format!("unknown integer operator {op}")),
            }));
        }
        let (x, y) = (iv(&a)?, iv(&b)?);
        Ok(match op {
            "+" | "-" | "*" => V::I(self.t(
                cx,
                "i64",
                format!(
                    "{x}.wrapping_{}({y})",
                    match op {
                        "+" => "add",
                        "-" => "sub",
                        _ => "mul",
                    }
                ),
            )),
            // TLA+ \div and % floor towards minus infinity; a zero divisor yields 0 where TLC errors
            "\\div" => V::I(self.t(
                cx,
                "i64",
                format!("if {y} == 0 {{ 0 }} else {{ {x}.div_euclid({y}) }}"),
            )),
            "%" => V::I(self.t(
                cx,
                "i64",
                format!("if {y} == 0 {{ 0 }} else {{ {x}.rem_euclid({y}) }}"),
            )),
            "<" => V::B(self.t(cx, "bool", format!("{x} < {y}"))),
            "<=" | "=<" | "\\leq" => V::B(self.t(cx, "bool", format!("{x} <= {y}"))),
            ">" => V::B(self.t(cx, "bool", format!("{x} > {y}"))),
            ">=" | "\\geq" => V::B(self.t(cx, "bool", format!("{x} >= {y}"))),
            _ => return Err(format!("integer operator {op} on runtime values")),
        })
    }

    // ---- equality, selection, membership -------------------------------------

    pub fn eq(&self, cx: &mut Cx, a: &V, b: &V) -> R<V> {
        use V::*;
        Ok(match (a, b) {
            (C(x), C(y)) => C(CV::Bool(
                if matches!(x, CV::Sym(_)) || matches!(y, CV::Sym(_)) {
                    set_eq(x, y)?
                } else {
                    x == y
                },
            )),
            (I(_), I(_)) | (I(_), C(CV::Int(_))) | (C(CV::Int(_)), I(_)) => {
                B(self.t(cx, "bool", format!("{} == {}", iv(a)?, iv(b)?)))
            }
            (I(_), C(_)) | (C(_), I(_)) => C(CV::Bool(false)),
            (B(_), _) | (_, B(_)) => match (a, b) {
                (B(_), B(_)) | (B(_), C(CV::Bool(_))) | (C(CV::Bool(_)), B(_)) => {
                    B(self.t(cx, "bool", format!("{} == {}", bv(a)?, bv(b)?)))
                }
                _ => C(CV::Bool(false)),
            },
            (E(u, c), C(x)) | (C(x), E(u, c)) => match u.idx.get(x) {
                Some(i) => B(self.t(cx, "bool", format!("{c} == {i}"))),
                None => C(CV::Bool(false)),
            },
            (E(u, c), E(w, d)) if u == w => B(self.t(cx, "bool", format!("{c} == {d}"))),
            (E(u, c), other) | (other, E(u, c)) => {
                // compare element by element of the universe
                let mut acc = C(CV::Bool(false));
                for (i, x) in u.list.iter().enumerate() {
                    let hit = B(self.t(cx, "bool", format!("{c} == {i}")));
                    let same = self.eq(cx, &C(x.clone()), other)?;
                    let both = self.and(cx, hit, same)?;
                    acc = self.or(cx, acc, both)?;
                }
                acc
            }
            (Seq(t, c), Seq(t2, d)) if t == t2 => B(self.t(cx, "bool", format!("{c} == {d}"))),
            (Seq(t, c), Seq(t2, d)) if Self::seq_kin(t, t2) => {
                let w = Self::seq_wider(t, t2);
                let x = self.seq_cast(cx, t, c, &w);
                let y = self.seq_cast(cx, t2, d, &w);
                B(self.t(cx, "bool", format!("{x} == {y}")))
            }
            (Seq(t, c), other) | (other, Seq(t, c)) => {
                let Some(g) = graph(other) else {
                    return Ok(C(CV::Bool(false)));
                };
                let n = g.len();
                let Ty::Seq { cap, .. } = &**t else {
                    unreachable!()
                };
                if n > cap.unwrap() {
                    return Ok(C(CV::Bool(false)));
                }
                let len = self.seq_len(cx, t, c);
                let mut acc = self.eq(cx, &len, &C(CV::Int(n as i64)))?;
                for (i, (_, x)) in g.iter().enumerate() {
                    let e = self.seq_at(cx, t, c, &C(CV::Int(i as i64 + 1)))?;
                    let same = self.eq(cx, &e, x)?;
                    acc = self.and(cx, acc, same)?;
                }
                acc
            }
            (Set(u, _), _) | (_, Set(u, _)) => {
                let u = u.clone();
                // elements of either side outside the universe make them unequal
                if !self.fits(a, &u)? || !self.fits(b, &u)? {
                    return Ok(C(CV::Bool(false)));
                }
                let x = self.to_mask(cx, a, &u)?;
                let y = self.to_mask(cx, b, &u)?;
                let parts: Vec<String> = x
                    .iter()
                    .zip(&y)
                    .map(|((p, _), (q, _))| format!("({p} == {q})"))
                    .collect();
                B(self.t(cx, "bool", parts.join(" & ")))
            }
            (Elems(_), _) | (_, Elems(_)) => {
                return Err("equality on a set literal with runtime elements".into());
            }
            _ => {
                let (Some(g), Some(h)) = (graph(a), graph(b)) else {
                    return Err(format!("cannot compare {a:?} and {b:?}"));
                };
                let ka: Vec<&CV> = g.iter().map(|(k, _)| k).collect();
                let kb: Vec<&CV> = h.iter().map(|(k, _)| k).collect();
                if ka != kb {
                    return Ok(C(CV::Bool(false)));
                }
                let mut acc = C(CV::Bool(true));
                for ((_, x), (_, y)) in g.iter().zip(&h) {
                    let e = self.eq(cx, x, y)?;
                    acc = self.and(cx, acc, e)?;
                }
                acc
            }
        })
    }

    /// Whether a constant set's elements all lie in `u` (runtime sets are checked when built)
    fn fits(&self, v: &V, u: &Univ) -> R<bool> {
        Ok(match v {
            V::C(c) => c.elems()?.iter().all(|x| u.idx.contains_key(x)),
            _ => true,
        })
    }

    /// IF c THEN a ELSE b, with c a runtime boolean
    pub fn select(&self, cx: &mut Cx, c: &V, a: V, b: V) -> R<V> {
        use V::*;
        let cs = match c {
            C(CV::Bool(true)) => return Ok(a),
            C(CV::Bool(false)) => return Ok(b),
            _ => bv(c)?,
        };
        if let (C(x), C(y)) = (&a, &b)
            && x == y
        {
            return Ok(a);
        }
        Ok(match (&a, &b) {
            (I(_) | C(CV::Int(_)), I(_) | C(CV::Int(_))) => I(self.t(
                cx,
                "i64",
                format!("if {cs} {{ {} }} else {{ {} }}", iv(&a)?, iv(&b)?),
            )),
            (B(_) | C(CV::Bool(_)), B(_) | C(CV::Bool(_))) => B(self.t(
                cx,
                "bool",
                format!("if {cs} {{ {} }} else {{ {} }}", bv(&a)?, bv(&b)?),
            )),
            (E(..), _) | (_, E(..)) => {
                // the two sides can come from different universes: select in their union
                let u = match (&a, &b) {
                    (E(u, _), E(w, _)) if u == w => u.clone(),
                    _ => {
                        let mut list = Vec::new();
                        for v in [&a, &b] {
                            match v {
                                E(w, _) => list.extend(w.list.iter().cloned()),
                                C(x) => list.push(x.clone()),
                                _ => return Err(format!("cannot select between {a:?} and {b:?}")),
                            }
                        }
                        let CV::Set(list) = CV::set(list) else {
                            unreachable!()
                        };
                        Rc::new(Univ::new(list))
                    }
                };
                let x = self.enum_code(cx, &a, &u)?;
                let y = self.enum_code(cx, &b, &u)?;
                E(
                    u,
                    self.t(cx, "u64", format!("if {cs} {{ {x} }} else {{ {y} }}")),
                )
            }
            (C(CV::Str(_) | CV::Model(_)), C(CV::Str(_) | CV::Model(_))) => {
                let CV::Set(list) = CV::set(vec![
                    if let C(x) = &a {
                        x.clone()
                    } else {
                        unreachable!()
                    },
                    if let C(y) = &b {
                        y.clone()
                    } else {
                        unreachable!()
                    },
                ]) else {
                    unreachable!()
                };
                let u = Rc::new(Univ::new(list));
                let x = self.enum_code(cx, &a, &u)?;
                let y = self.enum_code(cx, &b, &u)?;
                E(
                    u,
                    self.t(cx, "u64", format!("if {cs} {{ {x} }} else {{ {y} }}")),
                )
            }
            (Seq(t, _), _) | (_, Seq(t, _)) => {
                // the wider of two sequence types, so neither branch's cast checks a length
                let t = match (&a, &b) {
                    (Seq(x, _), Seq(y, _)) if Self::seq_kin(x, y) => Self::seq_wider(x, y),
                    _ => t.clone(),
                };
                // a literal arm longer than that type widens it, so the store checks the
                // length against the variable's own bound and a CONSTRAINT prunes the state
                let t = [&a, &b]
                    .into_iter()
                    .filter(|v| !matches!(v, Seq(..)))
                    .filter_map(seq_graph)
                    .fold(t, |t, g| Self::seq_room(&t, g.len()));
                let x = Self::under(cx, &cs, true, |cx| self.encode(cx, &t, &a))?;
                let y = Self::under(cx, &cs, false, |cx| self.encode(cx, &t, &b))?;
                Seq(
                    t,
                    self.t(cx, "u64", format!("if {cs} {{ {x} }} else {{ {y} }}")),
                )
            }
            (Set(u, _), _) | (_, Set(u, _)) => {
                let u = u.clone();
                self.select_set(cx, &cs, &a, &b, u)?
            }
            (C(CV::Set(x)), C(CV::Set(y))) => {
                let u = Rc::new(Univ::new(
                    if let CV::Set(l) = CV::set(x.iter().chain(y).cloned().collect()) {
                        l
                    } else {
                        unreachable!()
                    },
                ));
                self.select_set(cx, &cs, &a, &b, u)?
            }
            _ => {
                let (Some(g), Some(h)) = (graph(&a), graph(&b)) else {
                    return Err(format!("cannot select between {a:?} and {b:?}"));
                };
                if g.iter().map(|(k, _)| k).ne(h.iter().map(|(k, _)| k)) {
                    return Err("IF between functions with different domains".into());
                }
                let mut out = Vec::new();
                for ((k, x), (_, y)) in g.into_iter().zip(h) {
                    out.push((k, self.select(cx, c, x, y)?));
                }
                regraph(&a, out)
            }
        })
    }

    /// Runs `f` with the checks it records guarded by `cs` (or by its negation when `taken`
    /// is false), so converting the arm an IF does not take cannot fail the state
    fn under<T>(cx: &mut Cx, cs: &str, taken: bool, f: impl FnOnce(&mut Cx) -> T) -> T {
        cx.conds.push(if taken {
            cs.to_string()
        } else {
            format!("!{cs}")
        });
        let r = f(cx);
        cx.conds.pop();
        r
    }

    fn select_set(&self, cx: &mut Cx, cs: &str, a: &V, b: &V, u: Rc<Univ>) -> R<V> {
        let x = Self::under(cx, cs, true, |cx| self.to_mask(cx, a, &u))?;
        let y = Self::under(cx, cs, false, |cx| self.to_mask(cx, b, &u))?;
        let mut ws = Vec::new();
        for ((p, m), (q, n)) in x.into_iter().zip(y) {
            ws.push((
                self.t(cx, "u64", format!("if {cs} {{ {p} }} else {{ {q} }}")),
                m | n,
            ));
        }
        Ok(V::Set(u, ws))
    }

    /// The index of an enum-like value in `u`
    fn enum_code(&self, cx: &mut Cx, v: &V, u: &Rc<Univ>) -> R<String> {
        match v {
            V::C(x) => match u.idx.get(x) {
                Some(i) => Ok(format!("{i}u64")),
                None => Err(format!("{x} is outside the universe {:?}", u.list)),
            },
            V::E(w, c) if w == u => Ok(c.clone()),
            V::E(w, c) => {
                // remap each index; one outside u cannot be encoded
                w.list.iter().for_each(|x| want(u, x));
                let mut e = "u64::MAX".to_string();
                for (i, x) in w.list.iter().enumerate().rev() {
                    let j = u
                        .idx
                        .get(x)
                        .map(|j| format!("{j}u64"))
                        .unwrap_or("u64::MAX".into());
                    e = format!("if {c} == {i} {{ {j} }} else {{ {e} }}");
                }
                let r = self.t(cx, "u64", e);
                self.check(cx, format!("{r} != u64::MAX"), Kind::Overflow);
                Ok(r)
            }
            _ => Err(format!("expected a value of {:?}, got {v:?}", u.list)),
        }
    }

    /// The words of a set over universe `u`
    pub fn to_mask(&self, cx: &mut Cx, v: &V, u: &Rc<Univ>) -> R<Vec<(String, u64)>> {
        let nw = u.words();
        match v {
            V::C(c) => {
                let mut ws = vec![0u64; nw];
                for x in c.elems()? {
                    match u.idx.get(&x) {
                        Some(i) => ws[i / 64] |= 1 << (i % 64),
                        None => {
                            want(u, &x);
                            self.check(cx, "false".into(), Kind::Overflow)
                        }
                    }
                }
                Ok(ws.into_iter().map(|w| (format!("{w:#x}u64"), w)).collect())
            }
            V::Set(w, ws) if w == u => Ok(ws.clone()),
            V::Set(w, ws) => {
                let mut terms: Vec<Vec<String>> = vec![vec![]; nw];
                let mut may = vec![0u64; nw];
                for (i, x) in w.list.iter().enumerate() {
                    let (code, m) = &ws[i / 64];
                    if m >> (i % 64) & 1 == 0 {
                        continue;
                    }
                    let bit = format!("(({code} >> {}) & 1)", i % 64);
                    match u.idx.get(x) {
                        Some(j) => {
                            terms[j / 64].push(format!("({bit} << {})", j % 64));
                            may[j / 64] |= 1 << (j % 64);
                        }
                        None => {
                            want(u, x);
                            self.check(cx, format!("{bit} == 0"), Kind::Overflow)
                        }
                    }
                }
                Ok(terms
                    .into_iter()
                    .zip(may)
                    .map(|(t, m)| {
                        if t.is_empty() {
                            ("0u64".to_string(), 0)
                        } else {
                            (self.t(cx, "u64", t.join(" | ")), m)
                        }
                    })
                    .collect())
            }
            V::Elems(xs) => {
                for x in xs {
                    possible(x).into_iter().flatten().for_each(|p| want(u, &p));
                }
                let mut terms: Vec<Vec<String>> = vec![vec![]; nw];
                let mut may = vec![0u64; nw];
                for x in xs {
                    let mut any = V::C(CV::Bool(false));
                    for (j, y) in u.list.iter().enumerate() {
                        let hit = self.eq(cx, x, &V::C(y.clone()))?;
                        match &hit {
                            V::C(CV::Bool(false)) => continue,
                            V::C(CV::Bool(true)) => {
                                terms[j / 64].push(format!("{:#x}u64", 1u64 << (j % 64)))
                            }
                            V::B(c) => terms[j / 64].push(format!("(({c} as u64) << {})", j % 64)),
                            _ => unreachable!(),
                        }
                        may[j / 64] |= 1 << (j % 64);
                        any = self.or(cx, any, hit)?;
                    }
                    let ok = bv(&any)?;
                    self.check(cx, ok, Kind::Overflow);
                }
                Ok(terms
                    .into_iter()
                    .zip(may)
                    .map(|(t, m)| {
                        if t.is_empty() {
                            ("0u64".to_string(), 0)
                        } else {
                            (self.t(cx, "u64", t.join(" | ")), m)
                        }
                    })
                    .collect())
            }
            _ => Err(format!("expected a set, got {v:?}")),
        }
    }

    /// The universe for an operation on sets: the first runtime operand's
    fn set_univ(&self, a: &V, b: &V) -> Option<Rc<Univ>> {
        match (a, b) {
            (V::Set(u, _), V::Set(w, _)) if u != w => {
                let CV::Set(l) = CV::set(u.list.iter().chain(&w.list).cloned().collect()) else {
                    unreachable!()
                };
                Some(Rc::new(Univ::new(l)))
            }
            (V::Set(u, _), _) | (_, V::Set(u, _)) => Some(u.clone()),
            _ => None,
        }
    }

    fn set_op(&self, cx: &mut Cx, op: &str, a: V, b: V) -> R<V> {
        if let (V::C(x), V::C(y)) = (&a, &b) {
            let (x, y) = (x.elems()?, y.elems()?);
            return Ok(V::C(CV::set(match op {
                "\\cup" => x.into_iter().chain(y).collect(),
                "\\cap" => x.into_iter().filter(|e| y.contains(e)).collect(),
                _ => x.into_iter().filter(|e| !y.contains(e)).collect(),
            })));
        }
        let Some(u) = self.set_univ(&a, &b) else {
            // literal sets with runtime elements: only union is closed without a universe
            if op == "\\cup" {
                let mut xs = match a {
                    V::Elems(xs) => xs,
                    V::C(c) => c.elems()?.into_iter().map(V::C).collect(),
                    _ => return Err("union of a non-set".into()),
                };
                match b {
                    V::Elems(ys) => xs.extend(ys),
                    V::C(c) => xs.extend(c.elems()?.into_iter().map(V::C)),
                    _ => return Err("union of a non-set".into()),
                }
                return Ok(V::Elems(xs));
            }
            return Err(format!("{op} on set literals with runtime elements"));
        };
        let x = self.to_mask(cx, &a, &u)?;
        // a \ b and a \cap b ignore elements of b outside the universe
        let y = if op == "\\cup" {
            self.to_mask(cx, &b, &u)?
        } else {
            self.to_mask_lenient(cx, &b, &u)?
        };
        let mut ws = Vec::new();
        for ((p, m), (q, n)) in x.into_iter().zip(y) {
            let (e, may) = match op {
                "\\cup" => (format!("{p} | {q}"), m | n),
                "\\cap" => (format!("{p} & {q}"), m & n),
                _ => (format!("{p} & !{q}"), m),
            };
            ws.push((
                if may == 0 {
                    "0u64".into()
                } else {
                    self.t(cx, "u64", e)
                },
                may,
            ));
        }
        Ok(V::Set(u, ws))
    }

    fn to_mask_lenient(&self, cx: &mut Cx, v: &V, u: &Rc<Univ>) -> R<Vec<(String, u64)>> {
        match v {
            V::C(c) => {
                let inside: Vec<CV> = c
                    .elems()?
                    .into_iter()
                    .filter(|x| u.idx.contains_key(x))
                    .collect();
                self.to_mask(cx, &V::C(CV::set(inside)), u)
            }
            _ => {
                let n = cx.checks.len();
                let r = self.to_mask(cx, v, u)?;
                cx.checks.truncate(n);
                Ok(r)
            }
        }
    }

    /// x \in s
    pub fn mem(&self, cx: &mut Cx, x: &V, s: &V) -> R<V> {
        use V::*;
        match s {
            C(sc) => {
                if let C(xc) = x {
                    return Ok(C(CV::Bool(xc.member(sc)?)));
                }
                if let CV::Sym(sym) = sc {
                    return self.mem_sym(cx, x, sym);
                }
                let xs = sc.elems()?;
                match x {
                    I(c) => {
                        let ints: Vec<i64> = xs
                            .iter()
                            .filter_map(|v| if let CV::Int(i) = v { Some(*i) } else { None })
                            .collect();
                        if ints.is_empty() {
                            return Ok(C(CV::Bool(false)));
                        }
                        let (lo, hi) = (*ints.iter().min().unwrap(), *ints.iter().max().unwrap());
                        if (hi - lo + 1) as usize == ints.len() {
                            return Ok(B(self.t(
                                cx,
                                "bool",
                                format!("({c} >= {lo}) & ({c} <= {hi})"),
                            )));
                        }
                    }
                    E(u, c) if u.len() <= 64 => {
                        let mut m = 0u64;
                        for (i, v) in u.list.iter().enumerate() {
                            if xs.binary_search(v).is_ok() {
                                m |= 1 << i;
                            }
                        }
                        return Ok(B(self.t(
                            cx,
                            "bool",
                            format!("({m:#x}u64 >> {c}) & 1 != 0"),
                        )));
                    }
                    _ => {}
                }
                let mut acc = C(CV::Bool(false));
                for y in xs {
                    let e = self.eq(cx, x, &C(y))?;
                    acc = self.or(cx, acc, e)?;
                }
                Ok(acc)
            }
            Set(u, ws) => {
                if let C(xc) = x {
                    return Ok(match u.idx.get(xc) {
                        Some(i) => {
                            let (code, m) = &ws[i / 64];
                            if m >> (i % 64) & 1 == 0 {
                                C(CV::Bool(false))
                            } else {
                                B(self.t(cx, "bool", format!("({code} >> {}) & 1 != 0", i % 64)))
                            }
                        }
                        None => C(CV::Bool(false)),
                    });
                }
                let mut acc = C(CV::Bool(false));
                for (i, y) in u.list.iter().enumerate() {
                    let (code, m) = &ws[i / 64];
                    if m >> (i % 64) & 1 == 0 {
                        continue;
                    }
                    let e = self.eq(cx, x, &C(y.clone()))?;
                    if matches!(e, C(CV::Bool(false))) {
                        continue;
                    }
                    let bit = B(self.t(cx, "bool", format!("({code} >> {}) & 1 != 0", i % 64)));
                    let both = self.and(cx, e, bit)?;
                    acc = self.or(cx, acc, both)?;
                }
                Ok(acc)
            }
            Elems(xs) => {
                let mut acc = C(CV::Bool(false));
                for y in xs {
                    let e = self.eq(cx, x, y)?;
                    acc = self.or(cx, acc, e)?;
                }
                Ok(acc)
            }
            _ => Err(format!("membership in a non-set {s:?}")),
        }
    }

    fn mem_sym(&self, cx: &mut Cx, x: &V, sym: &Sym) -> R<V> {
        use V::*;
        Ok(match sym {
            Sym::Int => C(CV::Bool(matches!(x, I(_)))),
            Sym::Nat => match x {
                I(c) => B(self.t(cx, "bool", format!("{c} >= 0"))),
                _ => C(CV::Bool(false)),
            },
            Sym::Str => C(CV::Bool(
                matches!(x, E(u, _) if u.list.iter().all(|v| matches!(v, CV::Str(_)))),
            )),
            Sym::Seq(e) => match x {
                Seq(t, c) => {
                    let Ty::Seq { cap, .. } = &**t else {
                        unreachable!()
                    };
                    let len = self.seq_len(cx, t, c);
                    let mut acc = C(CV::Bool(true));
                    for k in 1..=cap.unwrap() {
                        let el = self.seq_at(cx, t, c, &C(CV::Int(k as i64)))?;
                        let inside = self.mem(cx, &el, &C(e.clone()))?;
                        let past = self.arith(cx, "<", len.clone(), C(CV::Int(k as i64)))?;
                        let ok = self.or(cx, past, inside)?;
                        acc = self.and(cx, acc, ok)?;
                    }
                    acc
                }
                _ => match graph(x) {
                    Some(g)
                        if g.iter()
                            .enumerate()
                            .all(|(i, (k, _))| *k == CV::Int(i as i64 + 1)) =>
                    {
                        let mut acc = C(CV::Bool(true));
                        for (_, v) in g {
                            let inside = self.mem(cx, &v, &C(e.clone()))?;
                            acc = self.and(cx, acc, inside)?;
                        }
                        acc
                    }
                    _ => C(CV::Bool(false)),
                },
            },
            Sym::FuncSet(d, c) => {
                let Some(g) = graph(x) else {
                    return Ok(C(CV::Bool(false)));
                };
                if !set_eq(&CV::set(g.iter().map(|(k, _)| k.clone()).collect()), d)? {
                    return Ok(C(CV::Bool(false)));
                }
                let mut acc = C(CV::Bool(true));
                for (_, v) in g {
                    let inside = self.mem(cx, &v, &C(c.clone()))?;
                    acc = self.and(cx, acc, inside)?;
                }
                acc
            }
            Sym::Subset(b) => match x {
                Set(u, ws) => {
                    let base = b.elems()?;
                    let mut acc = C(CV::Bool(true));
                    for (w, (code, m)) in ws.iter().enumerate() {
                        let mut outside = 0u64;
                        for i in 0..64.min(u.len() - 64 * w) {
                            if m >> i & 1 == 1 && base.binary_search(&u.list[64 * w + i]).is_err() {
                                outside |= 1 << i;
                            }
                        }
                        if outside != 0 {
                            let ok =
                                B(self.t(cx, "bool", format!("{code} & {outside:#x}u64 == 0")));
                            acc = self.and(cx, acc, ok)?;
                        }
                    }
                    acc
                }
                Elems(xs) => {
                    let mut acc = C(CV::Bool(true));
                    for y in xs {
                        let inside = self.mem(cx, y, &C(b.clone()))?;
                        acc = self.and(cx, acc, inside)?;
                    }
                    acc
                }
                _ => C(CV::Bool(false)),
            },
            Sym::RecSet(fs) => match x {
                Rec(rf) => {
                    let mut sorted = fs.clone();
                    sorted.sort_by(|a, b| a.0.cmp(&b.0));
                    if rf.len() != sorted.len()
                        || rf.iter().zip(&sorted).any(|((a, _), (b, _))| a != b)
                    {
                        return Ok(C(CV::Bool(false)));
                    }
                    let mut acc = C(CV::Bool(true));
                    for ((_, v), (_, s)) in rf.iter().zip(&sorted) {
                        let inside = self.mem(cx, v, &C(s.clone()))?;
                        acc = self.and(cx, acc, inside)?;
                    }
                    acc
                }
                E(..) => {
                    let s = CV::Sym(Box::new(sym.clone()));
                    let u = if let E(u, _) = x {
                        u.clone()
                    } else {
                        unreachable!()
                    };
                    let sub: Vec<CV> = u
                        .list
                        .iter()
                        .filter(|v| v.member(&s).unwrap_or(false))
                        .cloned()
                        .collect();
                    return self.mem(cx, x, &C(CV::set(sub)));
                }
                _ => C(CV::Bool(false)),
            },
            Sym::Product(ss) => {
                let Some(g) = graph(x) else {
                    return Ok(C(CV::Bool(false)));
                };
                if g.len() != ss.len() {
                    return Ok(C(CV::Bool(false)));
                }
                let mut acc = C(CV::Bool(true));
                for ((_, v), s) in g.iter().zip(ss) {
                    let inside = self.mem(cx, v, &C(s.clone()))?;
                    acc = self.and(cx, acc, inside)?;
                }
                acc
            }
        })
    }

    // ---- packed values ---------------------------------------------------------

    fn seq_parts(t: &Ty) -> (u32, u32, usize) {
        let Ty::Seq { elem, cap, .. } = t else {
            unreachable!()
        };
        let cap = cap.unwrap();
        (
            crate::ty::clog2(cap as u128 + 1),
            elem.width().unwrap(),
            cap,
        )
    }

    pub fn seq_len(&self, cx: &mut Cx, t: &Ty, c: &str) -> V {
        let (lw, _, _) = Self::seq_parts(t);
        V::I(self.t(cx, "i64", format!("({c} & {:#x}) as i64", mask(lw))))
    }

    /// s[i], 1-based; out of range reads padding, which TLC would report as an error
    pub fn seq_at(&self, cx: &mut Cx, t: &Ty, c: &str, i: &V) -> R<V> {
        let (lw, ew, _) = Self::seq_parts(t);
        let Ty::Seq { elem, .. } = t else {
            unreachable!()
        };
        let raw = match i {
            V::C(CV::Int(k)) => self.t(
                cx,
                "u64",
                format!(
                    "({c} >> {}) & {:#x}",
                    lw as i64 + ew as i64 * (k - 1),
                    mask(ew)
                ),
            ),
            _ => {
                let k = iv(i)?;
                self.t(
                    cx,
                    "u64",
                    format!(
                        "{c}.wrapping_shr(({lw} + {ew} * ({k} - 1)) as u32) & {:#x}",
                        mask(ew)
                    ),
                )
            }
        };
        self.decode(cx, elem, &raw)
    }

    fn seq_tail(&self, cx: &mut Cx, t: &Rc<Ty>, c: &str) -> V {
        let (lw, ew, _) = Self::seq_parts(t);
        let m = mask(lw);
        V::Seq(
            t.clone(),
            self.t(
                cx,
                "u64",
                format!(
                    "(({c} >> {}) << {lw}) | (({c} & {m:#x}).wrapping_sub(1) & {m:#x})",
                    lw + ew
                ),
            ),
        )
    }

    fn seq_append(&self, cx: &mut Cx, t: &Rc<Ty>, c: &str, x: &V) -> R<V> {
        let (lw, ew, cap) = Self::seq_parts(t);
        let Ty::Seq { elem, cap_c, .. } = &**t else {
            unreachable!()
        };
        let raw = self.encode(cx, elem, x)?;
        // the result gets one more slot when it still fits a word, so an Append that a Tail
        // trims back (`IF Len(s) > L THEN Tail(s) ELSE s`) stays in range; storing it into a
        // variable checks the length against that variable's cap and kind. The wider type is
        // no CONSTRAINT bound, so a further Append past its physical room is an overflow
        let wide = Ty::Seq {
            elem: elem.clone(),
            cap: Some(cap + 1),
            cap_c: false,
        };
        let (wl, _, _) = Self::seq_parts(&wide);
        if wl + ew * (cap as u32 + 1) <= 64 {
            let c = self.seq_cast(cx, t, c, &wide);
            let len = self.t(cx, "u64", format!("{c} & {:#x}", mask(wl)));
            let full = mask(wl + ew * (cap as u32 + 1));
            return Ok(V::Seq(Rc::new(wide), self.t(cx, "u64", format!("((({c} & !{:#x}) | ({raw}).wrapping_shl(({wl} + {ew} * {len}) as u32)) | ({len} + 1)) & {full:#x}", mask(wl)))));
        }
        // no room for another slot: past a CONSTRAINT cap the successor is pruned, which is
        // exact when the result is stored as is; a Tail that trims it back in the same action
        // would lose a state, and only a wider word would keep it
        let len = self.t(cx, "u64", format!("{c} & {:#x}", mask(lw)));
        self.check(
            cx,
            format!("{len} < {cap}"),
            if *cap_c {
                Kind::Constrained
            } else {
                Kind::Overflow
            },
        );
        let full = mask(lw + ew * cap as u32);
        Ok(V::Seq(t.clone(), self.t(cx, "u64", format!("((({c} & !{:#x}) | ({raw}).wrapping_shl(({lw} + {ew} * {len}) as u32)) | ({len} + 1)) & {full:#x}", mask(lw)))))
    }

    /// Whether two packed sequence types differ only in their cap
    fn seq_kin(a: &Ty, b: &Ty) -> bool {
        matches!((a, b), (Ty::Seq { elem: x, .. }, Ty::Seq { elem: y, .. }) if x == y)
    }

    /// The wider of two packed sequence types with the same element type
    fn seq_wider(a: &Rc<Ty>, b: &Rc<Ty>) -> Rc<Ty> {
        if Self::seq_parts(b).2 > Self::seq_parts(a).2 {
            b.clone()
        } else {
            a.clone()
        }
    }

    /// `t` with room for `n` elements while that still fits a word. Past a word the value
    /// can't be held, and a later `Tail` could have brought it back in range, so the type
    /// keeps `t`'s cap as an overflow bound rather than a CONSTRAINT that would prune it
    fn seq_room(t: &Rc<Ty>, n: usize) -> Rc<Ty> {
        let Ty::Seq {
            elem,
            cap: Some(cap),
            ..
        } = &**t
        else {
            return t.clone();
        };
        if n <= *cap {
            return t.clone();
        }

        let wide = Ty::Seq {
            elem: elem.clone(),
            cap: Some(n),
            cap_c: false,
        };
        if wide.width().is_ok_and(|w| w <= 64) {
            Rc::new(wide)
        } else {
            Rc::new(Ty::Seq {
                elem: elem.clone(),
                cap: Some(*cap),
                cap_c: false,
            })
        }
    }

    /// `c`, a packed sequence of type `from`, repacked as `to`, a type with the same element
    /// type; a value longer than `to` holds fails a check of `to`'s kind
    fn seq_cast(&self, cx: &mut Cx, from: &Ty, c: &str, to: &Ty) -> String {
        let (fl, ew, fcap) = Self::seq_parts(from);
        let (tl, _, tcap) = Self::seq_parts(to);
        if fl == tl && fcap <= tcap {
            return c.to_string();
        }
        let len = self.t(cx, "u64", format!("{c} & {:#x}", mask(fl)));
        if fcap > tcap {
            let Ty::Seq { cap_c, .. } = to else {
                unreachable!()
            };
            self.check(
                cx,
                format!("{len} <= {tcap}"),
                if *cap_c {
                    Kind::Constrained
                } else {
                    Kind::Overflow
                },
            );
        }
        let body = mask(ew * fcap.min(tcap) as u32);
        if fl == tl {
            // same length field, so only the slots past `to`'s cap go
            return self.t(
                cx,
                "u64",
                format!("{c} & {:#x}", mask(tl + ew * tcap as u32)),
            );
        }
        self.t(
            cx,
            "u64",
            format!("((({c} >> {fl}) & {body:#x}) << {tl}) | {len}"),
        )
    }

    /// A value read from `raw`, a u64 holding exactly `t.width()` bits
    pub fn decode(&self, cx: &mut Cx, t: &Ty, raw: &str) -> R<V> {
        let w = t.width()?;
        Ok(match t {
            Ty::Int { lo, .. } if w == 0 => V::C(CV::Int(lo.unwrap())),
            Ty::Int { lo, .. } => {
                V::I(self.t(cx, "i64", format!("({raw} as i64) + {}", lo.unwrap())))
            }
            Ty::Bool => V::B(self.t(cx, "bool", format!("{raw} != 0"))),
            Ty::Enum(u) if w == 0 => V::C(u.list[0].clone()),
            Ty::Enum(u) => V::E(u.clone(), raw.to_string()),
            Ty::Set(u) => V::Set(u.clone(), vec![(raw.to_string(), mask(u.len() as u32))]),
            Ty::Seq { .. } => V::Seq(Rc::new(t.clone()), raw.to_string()),
            Ty::Rec(fs) => {
                let mut off = 0;
                let mut out = Vec::new();
                for (n, ft) in fs {
                    let fw = ft.width()?;
                    let sub = if fw == 0 {
                        "0u64".to_string()
                    } else {
                        self.t(cx, "u64", format!("({raw} >> {off}) & {:#x}", mask(fw)))
                    };
                    out.push((n.clone(), self.decode(cx, ft, &sub)?));
                    off += fw;
                }
                norm(V::Rec(out))
            }
            Ty::Fun(kv) => {
                let mut off = 0;
                let mut out = Vec::new();
                for (k, ft) in kv {
                    let fw = ft.width()?;
                    let sub = if fw == 0 {
                        "0u64".to_string()
                    } else {
                        self.t(cx, "u64", format!("({raw} >> {off}) & {:#x}", mask(fw)))
                    };
                    out.push((k.clone(), self.decode(cx, ft, &sub)?));
                    off += fw;
                }
                norm(V::Fun(out))
            }
        })
    }

    /// The `t.width()` bits that encode `v`, recording range checks
    pub fn encode(&self, cx: &mut Cx, t: &Ty, v: &V) -> R<String> {
        let w = t.width()?;
        Ok(match t {
            Ty::Int { lo, hi, lo_c, hi_c } => {
                let (lo, hi) = (lo.unwrap(), hi.unwrap());
                let kind = |c: bool| if c { Kind::Constrained } else { Kind::Overflow };
                match v {
                    V::C(CV::Int(x)) => {
                        if *x < lo {
                            self.check(cx, "false".into(), kind(*lo_c));
                        }
                        if *x > hi {
                            self.check(cx, "false".into(), kind(*hi_c));
                        }
                        format!("{}u64", (x - lo).clamp(0, hi - lo))
                    }
                    V::I(c) => {
                        self.check(cx, format!("{c} >= {lo}"), kind(*lo_c));
                        self.check(cx, format!("{c} <= {hi}"), kind(*hi_c));
                        if w == 0 {
                            "0u64".into()
                        } else {
                            format!("(({c} - {lo}) as u64)")
                        }
                    }
                    _ => return Err(format!("expected an integer for {t:?}, got {v:?}")),
                }
            }
            Ty::Bool => match v {
                V::C(CV::Bool(b)) => format!("{}u64", *b as u64),
                V::B(c) => format!("({c} as u64)"),
                _ => return Err(format!("expected a boolean, got {v:?}")),
            },
            Ty::Enum(u) => {
                let code = match v {
                    V::C(x) if !u.idx.contains_key(x) => {
                        want(u, x);
                        self.check(cx, "false".into(), Kind::Overflow);
                        "0u64".into()
                    }
                    _ => self.enum_code(cx, v, u)?,
                };
                if w == 0 { "0u64".into() } else { code }
            }
            Ty::Set(u) => {
                let ws = self.to_mask(cx, v, u)?;
                ws[0].0.clone()
            }
            Ty::Seq { elem, cap, cap_c } => match v {
                V::Seq(t2, c) if **t2 == *t => c.clone(),
                V::Seq(t2, c) if Self::seq_kin(t2, t) => self.seq_cast(cx, t2, c, t),
                _ => {
                    let (lw, ew, _) = Self::seq_parts(t);
                    let Some(g) = graph(v) else {
                        return Err(format!("expected a sequence, got {v:?}"));
                    };
                    // a record or a function on another domain is no sequence, and packing its
                    // values as one would make it equal to one
                    if seq_graph(v).is_none() {
                        self.check(cx, "false".into(), Kind::Overflow);
                        return Ok("0u64".into());
                    }

                    if g.len() > cap.unwrap() {
                        self.check(
                            cx,
                            "false".into(),
                            if *cap_c {
                                Kind::Constrained
                            } else {
                                Kind::Overflow
                            },
                        );
                        return Ok("0u64".into());
                    }
                    let mut parts = vec![format!("{}u64", g.len())];
                    for (i, (_, x)) in g.iter().enumerate() {
                        let e = self.encode(cx, elem, x)?;
                        parts.push(format!("({e} << {})", lw + ew * i as u32));
                    }
                    format!("({})", parts.join(" | "))
                }
            },
            Ty::Rec(_) | Ty::Fun(_) => {
                let kv: Vec<(CV, Ty)> = match t {
                    Ty::Rec(fs) => fs
                        .iter()
                        .map(|(n, t)| (CV::Str(n.clone()), t.clone()))
                        .collect(),
                    Ty::Fun(kv) => kv.clone(),
                    _ => unreachable!(),
                };
                let Some(g) = graph(v) else {
                    return Err(format!("expected an aggregate for {t:?}, got {v:?}"));
                };
                if g.len() != kv.len() || g.iter().zip(&kv).any(|((a, _), (b, _))| a != b) {
                    self.check(cx, "false".into(), Kind::Overflow);
                    return Ok("0u64".into());
                }
                let mut off = 0;
                let mut parts = Vec::new();
                for ((_, x), (_, ft)) in g.iter().zip(&kv) {
                    let fw = ft.width()?;
                    let e = self.encode(cx, ft, x)?;
                    if fw > 0 {
                        parts.push(format!("({e} << {off})"));
                    }
                    off += fw;
                }
                if parts.is_empty() {
                    "0u64".into()
                } else {
                    format!("({})", parts.join(" | "))
                }
            }
        })
    }

    /// The constant bits of `v` (generation time, for initial states)
    pub fn encode_const(&self, t: &Ty, v: &CV) -> R<u64> {
        let bad = || format!("initial value {v} does not fit {t:?}");
        Ok(match t {
            Ty::Int { lo, hi, .. } => {
                let x = v.as_int()?;
                if x < lo.unwrap() || x > hi.unwrap() {
                    return Err(bad());
                }
                (x - lo.unwrap()) as u64
            }
            Ty::Bool => v.as_bool()? as u64,
            Ty::Enum(u) => *u.idx.get(v).ok_or_else(bad)? as u64,
            Ty::Set(u) => {
                let mut m = 0u64;
                for x in v.elems()? {
                    m |= 1 << u.idx.get(&x).ok_or_else(bad)?;
                }
                m
            }
            Ty::Seq { elem, cap, .. } => {
                let (lw, ew, _) = Self::seq_parts(t);
                let g = v.graph().ok_or_else(bad)?;
                if g.len() > cap.unwrap() {
                    return Err(bad());
                }
                let mut m = g.len() as u64;
                for (i, (_, x)) in g.iter().enumerate() {
                    m |= self.encode_const(elem, x)? << (lw + ew * i as u32);
                }
                m
            }
            Ty::Rec(_) | Ty::Fun(_) => {
                let kv: Vec<(CV, Ty)> = match t {
                    Ty::Rec(fs) => fs
                        .iter()
                        .map(|(n, t)| (CV::Str(n.clone()), t.clone()))
                        .collect(),
                    Ty::Fun(kv) => kv.clone(),
                    _ => unreachable!(),
                };
                let g = v.graph().ok_or_else(bad)?;
                if g.len() != kv.len() || g.iter().zip(&kv).any(|((a, _), (b, _))| a != b) {
                    return Err(bad());
                }
                let mut off = 0;
                let mut m = 0u64;
                for ((_, x), (_, ft)) in g.iter().zip(&kv) {
                    m |= self.encode_const(ft, x)? << off;
                    off += ft.width()?;
                }
                m
            }
        })
    }

    /// Packs a constant variable value into `words`
    pub fn pack_const(&self, lay: &Lay, v: &CV, words: &mut [u64]) -> R<()> {
        match lay {
            Lay::Leaf(p, t) => {
                let bits = self.encode_const(t, v)?;
                if p.width > 0 {
                    words[p.w] |= bits << p.off;
                }
            }
            Lay::Set(u, ps) => {
                for x in v.elems()? {
                    let i = *u
                        .idx
                        .get(&x)
                        .ok_or(format!("{x} outside the set's universe"))?;
                    let p = ps[i / 64];
                    words[p.w] |= 1 << (p.off + (i % 64) as u32);
                }
            }
            Lay::Rec(_) | Lay::Fun(_) => {
                let kl: Vec<(CV, &Lay)> = match lay {
                    Lay::Rec(fs) => fs.iter().map(|(n, l)| (CV::Str(n.clone()), l)).collect(),
                    Lay::Fun(kv) => kv.iter().map(|(k, l)| (k.clone(), l)).collect(),
                    _ => unreachable!(),
                };
                let g = v.graph().ok_or(format!("{v} is not an aggregate"))?;
                if g.len() != kl.len() || g.iter().zip(&kl).any(|((a, _), (b, _))| a != b) {
                    return Err(format!("{v} does not match its layout"));
                }
                for ((_, x), (_, l)) in g.iter().zip(kl) {
                    self.pack_const(l, x, words)?;
                }
            }
        }
        Ok(())
    }

    // ---- state variables ------------------------------------------------------

    pub fn read_var(&self, cx: &mut Cx, v: &str) -> R<V> {
        if cx.init {
            return cx
                .assigns
                .get(v)
                .cloned()
                .ok_or(format!("{v} read before Init assigns it"));
        }
        let src = cx.src.ok_or(format!("{v} read where there is no state"))?;
        let key = format!("{src}.{v}");
        if let Some(x) = cx.cache.get(&key) {
            return Ok(x.clone());
        }
        let lay = self
            .layout
            .as_ref()
            .ok_or("state read before the layout exists")?
            .vars
            .iter()
            .find(|(n, _)| n == v)
            .unwrap()
            .1
            .clone();
        let x = self.read_lay(cx, src, &lay)?;
        cx.cache.insert(key, x.clone());
        Ok(x)
    }

    fn read_lay(&self, cx: &mut Cx, src: &'static str, lay: &Lay) -> R<V> {
        Ok(match lay {
            Lay::Leaf(p, t) => {
                if p.width == 0 {
                    return self.decode(cx, t, "0u64");
                }
                let raw = self.t(
                    cx,
                    "u64",
                    format!("({src}[{}] >> {}) & {:#x}", p.w, p.off, mask(p.width)),
                );
                let v = self.decode(cx, t, &raw)?;
                if let V::I(c) | V::B(c) | V::E(_, c) | V::Seq(_, c) = &v {
                    self.reads.borrow_mut().insert(c.clone(), (src, p.id));
                }
                v
            }
            Lay::Set(u, ps) => {
                let mut ws = Vec::new();
                for p in ps {
                    let c = self.t(
                        cx,
                        "u64",
                        format!("({src}[{}] >> {}) & {:#x}", p.w, p.off, mask(p.width)),
                    );
                    self.reads.borrow_mut().insert(c.clone(), (src, p.id));
                    ws.push((c, mask(p.width)));
                }
                V::Set(u.clone(), ws)
            }
            Lay::Rec(fs) => V::Rec(
                fs.iter()
                    .map(|(n, l)| Ok((n.clone(), self.read_lay(cx, src, l)?)))
                    .collect::<R<_>>()?,
            ),
            Lay::Fun(kv) => norm(V::Fun(
                kv.iter()
                    .map(|(k, l)| Ok((k.clone(), self.read_lay(cx, src, l)?)))
                    .collect::<R<_>>()?,
            )),
        })
    }

    fn is_read(&self, code: &str, id: usize) -> bool {
        self.reads.borrow().get(code) == Some(&("s", id))
    }

    /// Writes of `v` into `t`, skipping leaves that still hold what was read from `s`
    pub fn write_lay(
        &self,
        cx: &mut Cx,
        lay: &Lay,
        v: &V,
        out: &mut Vec<(usize, u32, u32, String)>,
    ) -> R<()> {
        match lay {
            Lay::Leaf(p, t) => {
                if let V::I(c) | V::B(c) | V::E(_, c) | V::Seq(_, c) = v
                    && self.is_read(c, p.id)
                {
                    return Ok(());
                }
                let raw = self.encode(cx, t, v)?;
                if p.width > 0 {
                    out.push((p.w, p.off, p.width, raw));
                }
            }
            Lay::Set(u, ps) => {
                let ws = self.to_mask(cx, v, u)?;
                for ((code, _), p) in ws.iter().zip(ps) {
                    if !self.is_read(code, p.id) {
                        out.push((p.w, p.off, p.width, code.clone()));
                    }
                }
            }
            Lay::Rec(_) | Lay::Fun(_) => {
                let kl: Vec<(CV, &Lay)> = match lay {
                    Lay::Rec(fs) => fs.iter().map(|(n, l)| (CV::Str(n.clone()), l)).collect(),
                    Lay::Fun(kv) => kv.iter().map(|(k, l)| (k.clone(), l)).collect(),
                    _ => unreachable!(),
                };
                let Some(g) = graph(v) else {
                    return Err(format!("expected an aggregate, got {v:?}"));
                };
                if g.len() != kl.len() || g.iter().zip(&kl).any(|((a, _), (b, _))| a != b) {
                    self.check(cx, "false".into(), Kind::Overflow);
                    return Ok(());
                }
                for ((_, x), (_, l)) in g.iter().zip(kl) {
                    self.write_lay(cx, l, x, out)?;
                }
            }
        }
        Ok(())
    }

    // ---- names and operators ----------------------------------------------------

    fn ident(&self, cx: &mut Cx, env: &Env<'a>, n: &str) -> R<V> {
        if let Some(b) = lookup(env, n) {
            return match b.clone() {
                Bind::Val(v) => Ok(v),
                Bind::Lazy(a, e) => self.ev(cx, &e, a),
                Bind::Op(..) => Err(format!("operator {n} used as a value")),
            };
        }
        if self.vars.iter().any(|v| v == n) {
            return self.read_var(cx, n);
        }
        if let Some(r) = self.subst.get(n)
            && r != n
        {
            return self.ident(cx, &None, r);
        }
        if let Some(c) = self.consts.get(n) {
            return Ok(V::C(c.clone()));
        }
        if let Some(d) = self.defs.get(n).copied() {
            if !d.params.is_empty() {
                return Err(format!("operator {n} used without arguments"));
            }
            if let Some(c) = self.memo.borrow().get(n) {
                return Ok(V::C(c.clone()));
            }
            let v = self.ev(cx, &None, &d.body)?;
            if let V::C(c) = &v {
                self.memo.borrow_mut().insert(n.to_string(), c.clone());
            }
            return Ok(v);
        }
        Ok(V::C(match n {
            "Nat" => CV::Sym(Box::new(Sym::Nat)),
            "Int" => CV::Sym(Box::new(Sym::Int)),
            "STRING" => CV::Sym(Box::new(Sym::Str)),
            "BOOLEAN" => CV::set(vec![CV::Bool(false), CV::Bool(true)]),
            _ => return Err(format!("unknown name {n}")),
        }))
    }

    /// The operator an argument names, for an operator parameter
    fn op_arg(&self, env: &Env<'a>, a: &'a Ast) -> R<Bind<'a>> {
        match a {
            Ast::Lambda(ps, body) => Ok(Bind::Op(ps, None, body, env.clone())),
            Ast::Ident(n) | Ast::Apply(n, _) => {
                if let Some(b @ Bind::Op(..)) = lookup(env, n) {
                    return Ok(b.clone());
                }
                let d = self
                    .defs
                    .get(n.as_str())
                    .ok_or(format!("unknown operator {n}"))?;
                Ok(Bind::Op(&d.params, Some(&d.op_arity), &d.body, None))
            }
            _ => Err(format!("{a:?} passed as an operator")),
        }
    }

    /// The scope a call's body runs in: the operator's own scope plus its parameters
    pub fn bind_call(
        &self,
        callee: &Env<'a>,
        params: &'a [String],
        arity: Option<&'a [usize]>,
        args: &'a [Ast],
        caller: &Env<'a>,
    ) -> R<Env<'a>> {
        if params.len() != args.len() {
            return Err(format!(
                "{} arguments for {} parameters",
                args.len(),
                params.len()
            ));
        }
        let mut env = callee.clone();
        for (i, (p, a)) in params.iter().zip(args).enumerate() {
            let b = if arity.map(|ar| ar[i] > 0).unwrap_or(false) {
                self.op_arg(caller, a)?
            } else {
                Bind::Lazy(a, caller.clone())
            };
            env = bind(&env, p, b);
        }
        Ok(env)
    }

    /// Whether `e` reads no primed variable and has no UNCHANGED, so every branch TLC
    /// forks it into yields the same successor; unknown names count as primeless
    pub fn is_primeless(&self, e: &'a Ast, env: &Env<'a>) -> bool {
        fn walk<'a>(g: &Gen<'a>, a: &'a Ast, env: &Env<'a>, seen: &mut Vec<usize>) -> bool {
            match a {
                Ast::Prime(_) | Ast::Unchanged(_) => false,
                Ast::Ident(n) | Ast::Apply(n, _) => {
                    let body: Option<&'a Ast> = match lookup(env, n) {
                        Some(Bind::Lazy(b, _)) | Some(Bind::Op(_, _, b, _)) => Some(*b),
                        Some(Bind::Val(_)) => None,
                        None => g
                            .defs
                            .get(g.subst.get(n.as_str()).map(|s| s.as_str()).unwrap_or(n))
                            .map(|d| &d.body),
                    };
                    if let Some(b) = body {
                        let k = b as *const Ast as usize;
                        if !seen.contains(&k) {
                            seen.push(k);
                            if !walk(g, b, env, seen) {
                                return false;
                            }
                        }
                    }
                    tla_mc::compile::children(a)
                        .into_iter()
                        .all(|c| walk(g, c, env, seen))
                }
                _ => tla_mc::compile::children(a)
                    .into_iter()
                    .all(|c| walk(g, c, env, seen)),
            }
        }
        walk(self, e, env, &mut Vec::new())
    }

    /// The number of branches TLC's successor walk forks a primeless `e` into: `\/`
    /// adds, `/\` and `\A` multiply, `\E` sums over its witnesses, IF and CASE take
    /// their arm (Tool.java getNextStates); any other formula is 1 if true, else 0
    pub fn mult(&self, cx: &mut Cx, env: &Env<'a>, e: &'a Ast) -> R<V> {
        use V::C;
        let one = || C(CV::Int(1));
        let zero = || C(CV::Int(0));
        Ok(match e {
            Ast::And(xs) => {
                let mut acc = one();
                for x in xs {
                    let m = self.mult(cx, env, x)?;
                    acc = self.arith(cx, "*", acc, m)?;
                    if matches!(acc, C(CV::Int(0))) {
                        break;
                    }
                }
                acc
            }
            Ast::Or(xs) => {
                let mut acc = zero();
                for x in xs {
                    let m = self.mult(cx, env, x)?;
                    acc = self.arith(cx, "+", acc, m)?;
                }
                acc
            }
            Ast::Quant(all, bounds, body) => {
                let mut acc = if *all { one() } else { zero() };
                for (e2, g, _) in self.bindings(cx, env, bounds)? {
                    if matches!(g, C(CV::Bool(false))) {
                        continue;
                    }
                    let m = self.mult(cx, &e2, body)?;
                    let m = self.select(cx, &g, m, if *all { one() } else { zero() })?;
                    acc = self.arith(cx, if *all { "*" } else { "+" }, acc, m)?;
                }
                acc
            }
            Ast::If(c, a, b) => {
                let cv = self.ev(cx, env, c)?;
                match cv {
                    C(CV::Bool(true)) => self.mult(cx, env, a)?,
                    C(CV::Bool(false)) => self.mult(cx, env, b)?,
                    _ => {
                        let x = self.mult(cx, env, a)?;
                        let y = self.mult(cx, env, b)?;
                        self.select(cx, &cv, x, y)?
                    }
                }
            }
            Ast::Case(arms, other) => {
                let mut acc = match other {
                    Some(o) => self.mult(cx, env, o)?,
                    None => zero(),
                };
                for (c, x) in arms.iter().rev() {
                    let cv = self.ev(cx, env, c)?;
                    let m = self.mult(cx, env, x)?;
                    acc = self.select(cx, &cv, m, acc)?;
                }
                acc
            }
            Ast::Let(defs, body) => {
                let env2 = self.bind_let(env, defs);
                self.mult(cx, &env2, body)?
            }
            // TLC walks Q as an action when P holds (Tool.java getNextStates, OPCODE_implies)
            Ast::Bin("=>", p, q) => {
                let pv = self.ev(cx, env, p)?;
                match pv {
                    C(CV::Bool(false)) => one(),
                    C(CV::Bool(true)) => self.mult(cx, env, q)?,
                    _ => {
                        let m = self.mult(cx, env, q)?;
                        self.select(cx, &pv, m, one())?
                    }
                }
            }
            Ast::Apply(n, args)
                if self.op_named(env, n).is_some() && !self.is_recursive_name(env, n) =>
            {
                match self.user_call(env, n, args)? {
                    Some((body, e2)) => self.mult(cx, &e2, body)?,
                    None => self.mult_leaf(cx, env, e)?,
                }
            }
            // TLC walks a recursive operator's body as an action too; with constant
            // arguments each level unrolls here, and the depth cap stops a runaway
            Ast::Apply(n, args) if cx.fn_depth < 64 && self.op_named(env, n).is_some() => {
                let Some(op) = self.op_named(env, n) else {
                    unreachable!()
                };
                let Bind::Op(ps, _, body, e2) = op.clone() else {
                    unreachable!()
                };
                let mut ks = Vec::new();
                for a in args {
                    let mut probe = cx.clone();
                    match self.ev(&mut probe, env, a) {
                        Ok(k @ C(_)) => ks.push(k),
                        _ => break,
                    }
                }
                if ks.len() != ps.len() || ps.len() != args.len() {
                    self.mult_leaf(cx, env, e)?
                } else {
                    let mut e3 = bind(&e2, n, op.clone());
                    for (p, k) in ps.iter().zip(ks) {
                        e3 = bind(&e3, p, Bind::Val(k));
                    }
                    cx.fn_depth += 1;
                    let m = self.mult(cx, &e3, body);
                    cx.fn_depth -= 1;
                    m?
                }
            }
            // TLC enters the body of a function not yet built as a record, as LET makes
            // one, when it is applied in an action, so a \/ or \E there forks
            // (Tool.java getNextStates, case OPCODE_fa); a top-level constant function is
            // left to evaluate, as TLC may have built it already
            Ast::App(f, args) if args.len() == 1 && matches!(&**f, Ast::Ident(_)) => {
                let Ast::Ident(fname) = &**f else {
                    unreachable!()
                };
                let app = format!("{fname}!app");
                let lazy = self.let_fn(env, fname);
                let mut probe = cx.clone();
                match (lazy, self.ev(&mut probe, env, &args[0])) {
                    (Some((x, body, e2, op)), Ok(k @ C(_))) if cx.fn_depth < 64 => {
                        // a recursive function sees itself in its body
                        let e3 = match op {
                            Some(op) => bind(&e2, &app, op),
                            None => e2,
                        };
                        let e3 = bind(&e3, x, Bind::Val(k));
                        cx.fn_depth += 1;
                        let m = self.mult(cx, &e3, body);
                        cx.fn_depth -= 1;
                        m?
                    }
                    _ => self.mult_leaf(cx, env, e)?,
                }
            }
            Ast::Ident(n) => match lookup(env, n) {
                Some(Bind::Lazy(a, e2)) => {
                    let e2 = e2.clone();
                    self.mult(cx, &e2, a)?
                }
                None if !self.vars.contains(n) && !self.consts.contains_key(n) => match self
                    .defs
                    .get(self.subst.get(n.as_str()).map(|s| s.as_str()).unwrap_or(n))
                {
                    Some(d) if d.params.is_empty() => self.mult(cx, &None, &d.body)?,
                    _ => self.mult_leaf(cx, env, e)?,
                },
                _ => self.mult_leaf(cx, env, e)?,
            },
            _ => self.mult_leaf(cx, env, e)?,
        })
    }

    /// For a function LET defines, recursive or not: its bound variable, body, scope, and
    /// for a recursive one the `f!app` operator its body calls
    #[allow(clippy::type_complexity)]
    fn let_fn(
        &self,
        env: &Env<'a>,
        fname: &str,
    ) -> Option<(&'a str, &'a Ast, Env<'a>, Option<Bind<'a>>)> {
        match lookup(env, fname) {
            Some(Bind::Lazy(Ast::FuncCons(bs, body), e2))
                if bs.len() == 1 && bs[0].names.len() == 1 && !bs[0].tuple =>
            {
                Some((bs[0].names[0].as_str(), &**body, e2.clone(), None))
            }
            _ => match lookup(env, &format!("{fname}!app")) {
                Some(op @ Bind::Op(ps, _, body, e2)) if ps.len() == 1 => {
                    Some((ps[0].as_str(), *body, e2.clone(), Some(op.clone())))
                }
                _ => None,
            },
        }
    }

    /// Whether `e` applies a LET-defined function, whose body TLC walks as an action
    pub fn is_let_fn_app(&self, env: &Env<'a>, e: &Ast) -> bool {
        matches!(e, Ast::App(f, args) if args.len() == 1 && matches!(&**f, Ast::Ident(n) if self.let_fn(env, n).is_some()))
    }

    fn mult_leaf(&self, cx: &mut Cx, env: &Env<'a>, e: &'a Ast) -> R<V> {
        let v = self.ev(cx, env, e)?;
        self.select(cx, &v, V::C(CV::Int(1)), V::C(CV::Int(0)))
    }

    fn is_recursive_name(&self, env: &Env<'a>, n: &str) -> bool {
        match self.op_named(env, n) {
            Some(Bind::Op(_, _, body, _)) => self.is_recursive(n, body),
            _ => false,
        }
    }

    /// `a > 0` for a branch count
    pub fn positive(&self, cx: &mut Cx, a: V) -> R<V> {
        self.arith(cx, ">", a, V::C(CV::Int(0)))
    }

    /// The operator `n` names in scope
    fn op_named(&self, env: &Env<'a>, n: &str) -> Option<Bind<'a>> {
        match lookup(env, n) {
            Some(b @ Bind::Op(..)) => return Some(b.clone()),
            Some(_) => return None,
            None => {}
        }
        if BUILTIN_OPS.contains(&n) {
            return None;
        }
        let n = self.subst.get(n).map(|s| s.as_str()).unwrap_or(n);
        self.defs
            .get(n)
            .filter(|d| !d.params.is_empty())
            .map(|d| Bind::Op(&d.params, Some(&d.op_arity), &d.body, None))
    }

    /// Whether the body of operator `n` calls `n`
    fn is_recursive(&self, n: &str, body: &Ast) -> bool {
        fn mentions(a: &Ast, n: &str) -> bool {
            match a {
                Ast::Ident(x) | Ast::Apply(x, _) if x == n => true,
                _ => tla_mc::compile::children(a)
                    .into_iter()
                    .any(|c| mentions(c, n)),
            }
        }
        let key = (n.to_string(), body as *const Ast as usize);
        if let Some(&r) = self.rec_cache.borrow().get(&key) {
            return r;
        }
        let r = mentions(body, n);
        self.rec_cache.borrow_mut().insert(key, r);
        r
    }

    /// Every value a runtime argument can take, when there are few: a set's subsets
    /// of its maybe-present elements, a Boolean, an enum
    fn small_space(&self, v: &V) -> Option<Vec<CV>> {
        match v {
            V::Set(u, ws) => {
                let may: Vec<usize> = ws
                    .iter()
                    .enumerate()
                    .flat_map(|(c, (_, m))| {
                        (0..64)
                            .filter(move |b| m >> b & 1 == 1)
                            .map(move |b| c * 64 + b)
                    })
                    .collect();
                if may.len() > 8 {
                    return None;
                }
                Some(
                    (0..1u32 << may.len())
                        .map(|bits| {
                            CV::set(
                                may.iter()
                                    .enumerate()
                                    .filter(|(k, _)| bits >> k & 1 == 1)
                                    .map(|(_, &e)| u.list[e].clone())
                                    .collect(),
                            )
                        })
                        .collect(),
                )
            }
            V::B(_) => Some(vec![CV::Bool(false), CV::Bool(true)]),
            V::E(u, _) if u.len() <= 16 => Some(u.list.clone()),
            _ => None,
        }
    }

    /// Calls a recursive operator. Its recursion has to bottom out at generation time,
    /// so a small runtime argument is split into cases: the call is staged once per
    /// constant value the argument can take, and the results are selected between
    fn call_rec(&self, cx: &mut Cx, op: &Bind<'a>, n: &str, args: Vec<V>) -> R<V> {
        let d = self.depth.get();
        if d >= MAX_CALL_DEPTH {
            return Err(format!(
                "{n}: calls nest past {MAX_CALL_DEPTH}; RECURSIVE over a runtime value with too many cases does not unroll at generation time"
            ));
        }
        // a LET-bound operator's scope is the one before its own definition, so bind
        // it in for the calls its body makes to itself
        let op = match op {
            Bind::Op(ps, ar, body, e) if lookup(e, n).is_none() && !self.defs.contains_key(n) => {
                Bind::Op(ps, *ar, body, bind(e, n, op.clone()))
            }
            _ => op.clone(),
        };
        self.depth.set(d + 1);
        let r = self.call_split(cx, &op, args);
        self.depth.set(d);
        r
    }

    fn call_split(&self, cx: &mut Cx, op: &Bind<'a>, args: Vec<V>) -> R<V> {
        let spaces: Vec<Option<Vec<CV>>> = args
            .iter()
            .map(|v| {
                if matches!(v, V::C(_)) {
                    None
                } else {
                    self.small_space(v)
                }
            })
            .collect();
        let total: usize = spaces.iter().flatten().map(Vec::len).product();
        if spaces.iter().all(Option::is_none) || total > MAX_SPLIT {
            return self.call_vals(cx, op, args);
        }
        let mut combos: Vec<Vec<(usize, CV)>> = vec![vec![]];
        for (i, sp) in spaces.iter().enumerate() {
            let Some(sp) = sp else { continue };
            combos = combos
                .into_iter()
                .flat_map(|c| {
                    sp.iter()
                        .map(move |x| [c.clone(), vec![(i, x.clone())]].concat())
                })
                .collect();
        }
        let mut acc: Option<V> = None;
        for combo in combos.into_iter().rev() {
            let mut cond = V::C(CV::Bool(true));
            let mut a2 = args.clone();
            for (i, x) in combo {
                let e = self.eq(cx, &args[i], &V::C(x.clone()))?;
                cond = self.and(cx, cond, e)?;
                a2[i] = V::C(x);
            }
            // checks staged inside a case hold only on that case's path
            let pushed = if let V::B(c) = &cond {
                cx.conds.push(c.clone());
                true
            } else {
                false
            };
            let v = self.call_vals(cx, op, a2);
            if pushed {
                cx.conds.pop();
            }
            let v = v?;
            acc = Some(match acc {
                None => v,
                Some(rest) => self.select(cx, &cond, v, rest)?,
            });
        }
        acc.ok_or_else(|| "empty case split".into())
    }

    /// Calls an operator with already-evaluated arguments
    fn call_vals(&self, cx: &mut Cx, op: &Bind<'a>, args: Vec<V>) -> R<V> {
        let Bind::Op(ps, _, body, e) = op else {
            return Err("not an operator".into());
        };
        let mut env = e.clone();
        for (p, v) in ps.iter().zip(args) {
            env = bind(&env, p, Bind::Val(v));
        }
        self.ev(cx, &env, body)
    }

    /// The body and scope of a user operator call, if `n` names one
    pub fn user_call(
        &self,
        env: &Env<'a>,
        n: &str,
        args: &'a [Ast],
    ) -> R<Option<(&'a Ast, Env<'a>)>> {
        if let Some(Bind::Op(ps, ar, body, e)) = lookup(env, n).cloned() {
            return Ok(Some((body, self.bind_call(&e, ps, ar, args, env)?)));
        }
        if lookup(env, n).is_some() || BUILTIN_OPS.contains(&n) {
            return Ok(None);
        }
        let n = self.subst.get(n).map(|s| s.as_str()).unwrap_or(n);
        match self.defs.get(n) {
            Some(d) if !d.params.is_empty() => Ok(Some((
                &d.body,
                self.bind_call(&None, &d.params, Some(&d.op_arity), args, env)?,
            ))),
            _ => Ok(None),
        }
    }

    fn apply_op(&self, cx: &mut Cx, env: &Env<'a>, n: &str, args: &'a [Ast]) -> R<V> {
        if let Some(op) = self.op_named(env, n)
            && let Bind::Op(ps, ar, body, _) = &op
        {
            let ops = ar.map(|ar| ar.iter().any(|&k| k > 0)).unwrap_or(false);
            if !ops && ps.len() == args.len() && self.is_recursive(n, body) {
                // a recursive call takes its arguments as values: left lazy, each level
                // would re-stage the whole chain of arguments above it
                let mut vs = Vec::new();
                for a in args {
                    vs.push(self.ev(cx, env, a)?);
                }
                return self.call_rec(cx, &op, n, vs);
            }
        }
        if let Some((body, e)) = self.user_call(env, n, args)? {
            let d = self.depth.get();
            if d >= MAX_CALL_DEPTH {
                return Err(format!("{n}: calls nest past {MAX_CALL_DEPTH}"));
            }
            self.depth.set(d + 1);
            let r = self.ev(cx, &e, body);
            self.depth.set(d);
            return r;
        }
        let mut a = Vec::new();
        let ev_args = |cx: &mut Cx, a: &mut Vec<V>| -> R<()> {
            for x in args {
                a.push(self.ev(cx, env, x)?);
            }
            Ok(())
        };
        match n {
            "FoldFunctionOnSet" | "FoldSet" => {
                let op = self.op_arg(env, &args[0])?;
                let mut acc = self.ev(cx, env, &args[1])?;
                let (f, set) = if n == "FoldSet" {
                    (None, &args[2])
                } else {
                    (Some(self.ev(cx, env, &args[2])?), &args[3])
                };
                let dom = self.domain(cx, env, set)?;
                for (x, g) in dom {
                    let item = match &f {
                        Some(f) => self.apply(cx, f, &V::C(x))?,
                        None => V::C(x),
                    };
                    // the fold's order doesn't matter for the commutative ops TLC requires here
                    let next = self.call_vals(cx, &op, vec![item, acc.clone()])?;
                    acc = self.select(cx, &g, next, acc)?;
                }
                return Ok(acc);
            }
            _ => {}
        }
        ev_args(cx, &mut a)?;
        match (n, a.as_slice()) {
            ("Len", [s]) => match s {
                V::Seq(t, c) => Ok(self.seq_len(cx, t, c)),
                _ => Ok(V::C(CV::Int(
                    graph(s).ok_or("Len of a non-sequence")?.len() as i64,
                ))),
            },
            ("Head", [s]) => match s {
                V::Seq(t, c) => self.seq_at(cx, t, c, &V::C(CV::Int(1))),
                _ => Ok(graph(s)
                    .ok_or("Head of a non-sequence")?
                    .into_iter()
                    .next()
                    .ok_or("Head of <<>>")?
                    .1),
            },
            ("Tail", [s]) => match s {
                V::Seq(t, c) => Ok(self.seq_tail(cx, t, c)),
                _ => Ok(norm(V::Tup(
                    graph(s)
                        .ok_or("Tail of a non-sequence")?
                        .into_iter()
                        .skip(1)
                        .map(|(_, v)| v)
                        .collect(),
                ))),
            },
            ("Append", [s, x]) => match s {
                V::Seq(t, c) => self.seq_append(cx, t, c, x),
                _ => {
                    let mut xs: Vec<V> = graph(s)
                        .ok_or("Append to a non-sequence")?
                        .into_iter()
                        .map(|(_, v)| v)
                        .collect();
                    xs.push(x.clone());
                    Ok(norm(V::Tup(xs)))
                }
            },
            ("Seq", [V::C(s)]) => Ok(V::C(CV::Sym(Box::new(Sym::Seq(s.clone()))))),
            ("SubSeq", [V::C(s), V::C(CV::Int(m)), V::C(CV::Int(k))]) => {
                let xs = s.graph().ok_or("SubSeq of a non-sequence")?;
                Ok(V::C(CV::Tup(
                    xs.into_iter()
                        .skip(*m as usize - 1)
                        .take((k - m + 1).max(0) as usize)
                        .map(|(_, v)| v)
                        .collect(),
                )))
            }
            ("Cardinality", [s]) => match s {
                V::C(c) => Ok(V::C(CV::Int(c.elems()?.len() as i64))),
                V::Set(_, ws) => {
                    let parts: Vec<String> = ws
                        .iter()
                        .map(|(c, _)| format!("({c}.count_ones() as i64)"))
                        .collect();
                    Ok(V::I(self.t(cx, "i64", parts.join(" + "))))
                }
                _ => Err("Cardinality of a set literal with runtime elements".into()),
            },
            ("IsFiniteSet", [_]) => Ok(V::C(CV::Bool(true))),
            ("Range", [f]) => {
                let g = graph(f).ok_or("Range of a non-function")?;
                Ok(norm(V::Elems(g.into_iter().map(|(_, v)| v).collect())))
            }
            _ => Err(format!("unsupported operator {n} on {a:?}")),
        }
    }

    // ---- sets as domains --------------------------------------------------------

    /// The elements a bound ranges over, each with the condition that it is in the set
    pub fn domain(&self, cx: &mut Cx, env: &Env<'a>, set: &'a Ast) -> R<Vec<(CV, V)>> {
        let s = self.ev(cx, env, set)?;
        self.domain_of(cx, &s)
    }

    pub fn domain_of(&self, cx: &mut Cx, s: &V) -> R<Vec<(CV, V)>> {
        match s {
            V::C(c) => Ok(c
                .elems()?
                .into_iter()
                .map(|x| (x, V::C(CV::Bool(true))))
                .collect()),
            V::Set(u, _) => {
                let mut out = Vec::new();
                for x in u.list.clone() {
                    let g = self.mem(cx, &V::C(x.clone()), s)?;
                    if !matches!(g, V::C(CV::Bool(false))) {
                        out.push((x, g));
                    }
                }
                Ok(out)
            }
            _ => Err(format!(
                "cannot range over {s:?}: its elements are not constants"
            )),
        }
    }

    /// Every combination of the bounds' values, with its scope and membership condition
    pub fn bindings(
        &self,
        cx: &mut Cx,
        env: &Env<'a>,
        bounds: &'a [Bound],
    ) -> R<Vec<(Env<'a>, V, Vec<String>)>> {
        let mut out = vec![(env.clone(), V::C(CV::Bool(true)), vec![])];
        for b in bounds {
            let names: Vec<&String> = b.names.iter().collect();
            let groups = if b.tuple { 1 } else { names.len() };
            for gi in 0..groups {
                let mut next = Vec::new();
                for (e, g, lab) in out {
                    let dom = self.domain(cx, &e, &b.set)?;
                    for (x, gx) in dom {
                        let mut e2 = e.clone();
                        let mut l2 = lab.clone();
                        if b.tuple {
                            let CV::Tup(parts) = &x else {
                                return Err("tuple bound over non-tuples".into());
                            };
                            for (n, p) in names.iter().zip(parts) {
                                e2 = bind(&e2, n, Bind::Val(V::C(p.clone())));
                                l2.push(format!("{n}={p}"));
                            }
                        } else {
                            e2 = bind(&e2, names[gi], Bind::Val(V::C(x.clone())));
                            l2.push(format!("{}={x}", names[gi]));
                        }
                        let g2 = self.and(cx, g.clone(), gx)?;
                        next.push((e2, g2, l2));
                    }
                }
                out = next;
            }
        }
        Ok(out)
    }

    // ---- functions and records -------------------------------------------------

    pub fn apply(&self, cx: &mut Cx, f: &V, k: &V) -> R<V> {
        if let (V::C(fc), V::C(kc)) = (f, k) {
            return Ok(V::C(fc.apply(kc)?));
        }
        if let V::Seq(t, c) = f {
            return self.seq_at(cx, t, c, k);
        }
        if let V::E(u, c) = f {
            let mut acc = None;
            for (i, x) in u.list.iter().enumerate().rev() {
                let v = self.apply(cx, &V::C(x.clone()), k)?;
                acc = Some(match acc {
                    None => v,
                    Some(rest) => {
                        let hit = V::B(self.t(cx, "bool", format!("{c} == {i}")));
                        self.select(cx, &hit, v, rest)?
                    }
                });
            }
            return acc.ok_or("application of an empty universe".into());
        }
        let g = graph(f).ok_or(format!("application of a non-function {f:?}"))?;
        if let V::C(kc) = k {
            return g
                .into_iter()
                .find(|(d, _)| d == kc)
                .map(|(_, v)| v)
                .ok_or(format!("{kc} outside the domain"));
        }
        // runtime argument: a chain over the domain; outside it reads the last entry
        let mut acc: Option<V> = None;
        for (d, v) in g.into_iter().rev() {
            acc = Some(match acc {
                None => v,
                Some(rest) => {
                    let hit = self.eq(cx, k, &V::C(d))?;
                    self.select(cx, &hit, v, rest)?
                }
            });
        }
        acc.ok_or("application of an empty function".into())
    }

    fn field(&self, cx: &mut Cx, r: &V, f: &str) -> R<V> {
        match r {
            V::Rec(fs) => fs
                .iter()
                .find(|(n, _)| n == f)
                .map(|(_, v)| v.clone())
                .ok_or(format!("no field {f}")),
            V::C(c) => Ok(V::C(c.field(f)?)),
            V::E(..) => self.apply(cx, r, &V::C(CV::Str(f.to_string()))),
            _ => Err(format!("field {f} of {r:?}")),
        }
    }

    fn except(&self, cx: &mut Cx, env: &Env<'a>, v: V, path: &'a [PathEl], e: &'a Ast) -> R<V> {
        let Some((first, rest)) = path.split_first() else {
            let env2 = bind(env, "@", Bind::Val(v));
            return self.ev(cx, &env2, e);
        };
        let key = match first {
            PathEl::Field(f) => V::C(CV::Str(f.clone())),
            PathEl::Idx(args) => {
                let mut ks = Vec::new();
                for a in args {
                    ks.push(self.ev(cx, env, a)?);
                }
                if ks.len() == 1 {
                    ks.pop().unwrap()
                } else {
                    norm(V::Tup(ks))
                }
            }
        };
        if let V::Seq(..) = v {
            return Err("EXCEPT on a packed sequence".into());
        }
        let g = graph(&v).ok_or(format!("EXCEPT on a non-function {v:?}"))?;
        let mut out = Vec::new();
        for (d, old) in g {
            let hit = self.eq(cx, &key, &V::C(d.clone()))?;
            let new = match hit {
                V::C(CV::Bool(false)) => old,
                V::C(CV::Bool(true)) => self.except(cx, env, old, rest, e)?,
                _ => {
                    cx.conds.push(bv(&hit)?);
                    let upd = self.except(cx, env, old.clone(), rest, e);
                    cx.conds.pop();
                    self.select(cx, &hit, upd?, old)?
                }
            };
            out.push((d, new));
        }
        Ok(regraph(&v, out))
    }

    // ---- the evaluator ------------------------------------------------------------

    pub fn ev(&self, cx: &mut Cx, env: &Env<'a>, e: &'a Ast) -> R<V> {
        use V::C;
        Ok(match e {
            Ast::Num(i) => C(CV::Int(*i)),
            Ast::Str(s) => C(CV::Str(s.clone())),
            Ast::Bool(b) => C(CV::Bool(*b)),
            Ast::Ident(n) => self.ident(cx, env, n)?,
            Ast::Apply(n, args) => self.apply_op(cx, env, n, args)?,
            Ast::At => match lookup(env, "@") {
                Some(Bind::Val(v)) => v.clone(),
                _ => return Err("@ outside EXCEPT".into()),
            },
            Ast::Prime(x) => match &**x {
                Ast::Ident(v) if self.vars.contains(v) => {
                    cx.used_prime = true;
                    cx.assigns
                        .get(v)
                        .cloned()
                        .ok_or(format!("{v}' read before it is assigned"))?
                }
                _ => return Err(format!("prime of {x:?}")),
            },
            Ast::Unchanged(x) => {
                let mut acc = C(CV::Bool(true));
                for v in self.unchanged_vars(env, x)? {
                    cx.used_prime = true;
                    let new = cx
                        .assigns
                        .get(&v)
                        .cloned()
                        .ok_or(format!("{v}' read before it is assigned"))?;
                    let old = self.read_var(cx, &v)?;
                    let same = self.eq(cx, &new, &old)?;
                    acc = self.and(cx, acc, same)?;
                }
                acc
            }
            Ast::Not(x) => {
                let v = self.ev(cx, env, x)?;
                self.not(cx, v)?
            }
            Ast::Neg(x) => {
                let v = self.ev(cx, env, x)?;
                self.arith(cx, "-", C(CV::Int(0)), v)?
            }
            Ast::And(xs) => {
                let mut acc = C(CV::Bool(true));
                for x in xs {
                    let v = self.ev(cx, env, x)?;
                    acc = self.and(cx, acc, v)?;
                    if matches!(acc, C(CV::Bool(false))) {
                        break;
                    }
                }
                acc
            }
            Ast::Or(xs) => {
                let mut acc = C(CV::Bool(false));
                for x in xs {
                    let v = self.ev(cx, env, x)?;
                    acc = self.or(cx, acc, v)?;
                    if matches!(acc, C(CV::Bool(true))) {
                        break;
                    }
                }
                acc
            }
            Ast::Bin(op, a, b) => self.bin(cx, env, op, a, b)?,
            Ast::Product(xs) => {
                let mut ss = Vec::new();
                for x in xs {
                    match self.ev(cx, env, x)? {
                        C(c) => ss.push(c),
                        _ => return Err("\\X of a runtime set".into()),
                    }
                }
                C(CV::Sym(Box::new(Sym::Product(ss))))
            }
            Ast::Prefix(op, x) => {
                let v = self.ev(cx, env, x)?;
                match (*op, v) {
                    ("SUBSET", C(c)) => C(CV::Sym(Box::new(Sym::Subset(c)))),
                    ("UNION", C(c)) => C(CV::set(
                        c.elems()?
                            .iter()
                            .map(|s| s.elems())
                            .collect::<R<Vec<_>>>()?
                            .concat(),
                    )),
                    ("DOMAIN", v) => match &v {
                        V::Seq(..) => return Err("DOMAIN of a packed sequence".into()),
                        _ => C(CV::set(
                            graph(&v)
                                .ok_or("DOMAIN of a non-function")?
                                .into_iter()
                                .map(|(k, _)| k)
                                .collect(),
                        )),
                    },
                    (op, v) => return Err(format!("{op} of {v:?}")),
                }
            }
            Ast::If(c, a, b) => {
                let cv = self.ev(cx, env, c)?;
                match cv {
                    C(CV::Bool(true)) => self.ev(cx, env, a)?,
                    C(CV::Bool(false)) => self.ev(cx, env, b)?,
                    _ => {
                        let cs = bv(&cv)?;
                        cx.conds.push(cs.clone());
                        let x = self.ev(cx, env, a);
                        cx.conds.pop();
                        cx.conds.push(format!("!{cs}"));
                        let y = self.ev(cx, env, b);
                        cx.conds.pop();
                        self.select(cx, &cv, x?, y?)?
                    }
                }
            }
            Ast::Case(arms, other) => {
                // the first true arm, as TLC evaluates CASE; no true arm is a TLC error,
                // which here reads the last arm
                let mut conds = Vec::new();
                for (c, _) in arms {
                    conds.push(self.ev(cx, env, c)?);
                }
                let mut acc = match other {
                    Some(o) => Some(self.ev(cx, env, o)?),
                    None => None,
                };
                for ((_, x), c) in arms.iter().zip(conds).rev() {
                    if matches!(c, C(CV::Bool(false))) {
                        continue;
                    }
                    let v = self.ev(cx, env, x)?;
                    acc = Some(match acc {
                        None => v,
                        Some(rest) => self.select(cx, &c, v, rest)?,
                    });
                }
                acc.ok_or("CASE with no arm that can hold")?
            }
            Ast::Let(defs, body) => {
                let env2 = self.bind_let(env, defs);
                self.ev(cx, &env2, body)?
            }
            Ast::Quant(forall, bounds, body) => {
                let mut acc = C(CV::Bool(*forall));
                for (e2, g, _) in self.bindings(cx, env, bounds)? {
                    let v = self.ev(cx, &e2, body)?;
                    if *forall {
                        let ng = self.not(cx, g)?;
                        let ok = self.or(cx, ng, v)?;
                        acc = self.and(cx, acc, ok)?;
                        if matches!(acc, C(CV::Bool(false))) {
                            break;
                        }
                    } else {
                        let ok = self.and(cx, g, v)?;
                        acc = self.or(cx, acc, ok)?;
                        if matches!(acc, C(CV::Bool(true))) {
                            break;
                        }
                    }
                }
                acc
            }
            Ast::Choose(b, body) => {
                // the first element in value order that satisfies the body; TLC picks by its
                // own order, which agrees for integers and whenever the choice is unique
                let mut cands = Vec::new();
                for (e2, g, _) in self.bindings(cx, env, std::slice::from_ref(&**b))? {
                    let v = self.ev(cx, &e2, body)?;
                    let ok = self.and(cx, g, v)?;
                    if matches!(ok, C(CV::Bool(false))) {
                        continue;
                    }
                    let x = match lookup(&e2, &b.names[0]) {
                        Some(Bind::Val(x)) => x.clone(),
                        _ => unreachable!(),
                    };
                    let done = matches!(ok, C(CV::Bool(true)));
                    cands.push((ok, x));
                    if done {
                        break;
                    }
                }
                let mut acc: Option<V> = None;
                for (ok, x) in cands.into_iter().rev() {
                    acc = Some(match acc {
                        None => x,
                        Some(rest) => self.select(cx, &ok, x, rest)?,
                    });
                }
                acc.ok_or("CHOOSE with no element that can satisfy it")?
            }
            Ast::SetEnum(xs) => {
                let mut vs = Vec::new();
                for x in xs {
                    vs.push(self.ev(cx, env, x)?);
                }
                norm(V::Elems(vs))
            }
            Ast::SetFilter(b, pred) => {
                let s = self.ev(cx, env, &b.set)?;
                let mut picked = Vec::new();
                for (e2, g, _) in self.bindings(cx, env, std::slice::from_ref(&**b))? {
                    let v = self.ev(cx, &e2, pred)?;
                    let ok = self.and(cx, g, v)?;
                    if b.tuple {
                        return Err("tuple bound in a set filter".into());
                    }
                    let Some(Bind::Val(V::C(x))) = lookup(&e2, &b.names[0]) else {
                        unreachable!()
                    };
                    let x = x.clone();
                    picked.push((x, ok));
                }
                self.set_from_bits(cx, &s, picked)?
            }
            Ast::SetMap(x, bounds) => {
                let mut picked: Vec<(V, V)> = Vec::new();
                for (e2, g, _) in self.bindings(cx, env, bounds)? {
                    let v = self.ev(cx, &e2, x)?;
                    picked.push((v, g));
                }
                if picked.iter().all(|(v, g)| is_const(v) && is_const(g)) {
                    C(CV::set(
                        picked
                            .into_iter()
                            .filter(|(_, g)| matches!(g, C(CV::Bool(true))))
                            .map(|(v, _)| if let C(c) = v { c } else { unreachable!() })
                            .collect(),
                    ))
                } else if picked.iter().all(|(v, _)| is_const(v)) {
                    // constant images of runtime members: a bitset over the images
                    let CV::Set(list) = CV::set(
                        picked
                            .iter()
                            .map(|(v, _)| {
                                if let C(c) = v {
                                    c.clone()
                                } else {
                                    unreachable!()
                                }
                            })
                            .collect(),
                    ) else {
                        unreachable!()
                    };
                    let u = Rc::new(Univ::new(list));
                    let mut bits: Vec<V> = vec![C(CV::Bool(false)); u.len()];
                    for (v, g) in picked {
                        let C(c) = v else { unreachable!() };
                        let i = u.idx[&c];
                        let old = std::mem::replace(&mut bits[i], C(CV::Bool(false)));
                        bits[i] = self.or(cx, old, g)?;
                    }
                    self.bits_to_set(cx, u, bits)?
                } else if picked.iter().all(|(_, g)| matches!(g, C(CV::Bool(true)))) {
                    norm(V::Elems(picked.into_iter().map(|(v, _)| v).collect()))
                } else {
                    return Err("set map with runtime images over a runtime set".into());
                }
            }
            Ast::FuncCons(bounds, body) => {
                let mut kv = Vec::new();
                for (e2, g, _) in self.bindings(cx, env, bounds)? {
                    if !matches!(g, C(CV::Bool(true))) {
                        return Err("function over a runtime domain".into());
                    }
                    let mut key = Vec::new();
                    for b in bounds {
                        for n in &b.names {
                            match lookup(&e2, n) {
                                Some(Bind::Val(V::C(x))) => key.push(x.clone()),
                                _ => unreachable!(),
                            }
                        }
                    }
                    let k = if key.len() == 1 {
                        key.pop().unwrap()
                    } else {
                        CV::Tup(key)
                    };
                    kv.push((k, self.ev(cx, &e2, body)?));
                }
                kv.sort_by(|a, b| a.0.cmp(&b.0));
                let like = if kv
                    .iter()
                    .enumerate()
                    .all(|(i, (k, _))| *k == CV::Int(i as i64 + 1))
                {
                    V::Tup(vec![])
                } else {
                    V::Fun(vec![])
                };
                regraph(&like, kv)
            }
            Ast::FuncSet(d, c) => match (self.ev(cx, env, d)?, self.ev(cx, env, c)?) {
                (C(d), C(c)) => C(CV::Sym(Box::new(Sym::FuncSet(d, c)))),
                _ => return Err("function set over runtime sets".into()),
            },
            Ast::Record(fs) => {
                let mut out = Vec::new();
                for (n, x) in fs {
                    out.push((n.clone(), self.ev(cx, env, x)?));
                }
                out.sort_by(|a, b| a.0.cmp(&b.0));
                norm(V::Rec(out))
            }
            Ast::RecordSet(fs) => {
                let mut out = Vec::new();
                for (n, x) in fs {
                    match self.ev(cx, env, x)? {
                        C(c) => out.push((n.clone(), c)),
                        _ => return Err("record set over runtime sets".into()),
                    }
                }
                // sorted like record values, so [x : S, y : T] and [y : T, x : S] are one set
                out.sort_by(|a, b| a.0.cmp(&b.0));
                C(CV::Sym(Box::new(Sym::RecSet(out))))
            }
            Ast::Except(f, ups) => {
                let mut v = self.ev(cx, env, f)?;
                for (path, x) in ups {
                    v = self.except(cx, env, v, path, x)?;
                }
                v
            }
            Ast::App(f, args) => {
                // a recursive function f[x \in S] == e is the operator f!app; applying it
                // directly skips building the whole function, whose domain may be runtime
                if let (Ast::Ident(fname), [a]) = (&**f, &args[..]) {
                    let app = format!("{fname}!app");
                    if let Some(op) = self.op_named(env, &app) {
                        let k = self.ev(cx, env, a)?;
                        return self.call_rec(cx, &op, &app, vec![k]);
                    }
                }
                let fv = self.ev(cx, env, f)?;
                let mut ks = Vec::new();
                for a in args {
                    ks.push(self.ev(cx, env, a)?);
                }
                let k = if ks.len() == 1 {
                    ks.pop().unwrap()
                } else {
                    norm(V::Tup(ks))
                };
                self.apply(cx, &fv, &k)?
            }
            Ast::Field(r, f) => {
                let rv = self.ev(cx, env, r)?;
                self.field(cx, &rv, f)?
            }
            Ast::Tuple(xs) => {
                let mut vs = Vec::new();
                for x in xs {
                    vs.push(self.ev(cx, env, x)?);
                }
                norm(V::Tup(vs))
            }
            Ast::Lambda(..) => return Err("LAMBDA as a value".into()),
            Ast::BoxAction(..) | Ast::Temporal(..) => {
                return Err("temporal formula outside SPECIFICATION".into());
            }
        })
    }

    pub fn bind_let(&self, env: &Env<'a>, defs: &'a [Rc<Def>]) -> Env<'a> {
        let mut env2 = env.clone();
        for d in defs {
            let b = if d.params.is_empty() {
                Bind::Lazy(&d.body, env2.clone())
            } else {
                Bind::Op(&d.params, Some(&d.op_arity), &d.body, env2.clone())
            };
            env2 = bind(&env2, &d.name, b);
        }
        env2
    }

    /// A set from a per-element condition over the elements of `s`
    fn set_from_bits(&self, cx: &mut Cx, s: &V, picked: Vec<(CV, V)>) -> R<V> {
        if picked.iter().all(|(_, g)| is_const(g)) {
            return Ok(V::C(CV::set(
                picked
                    .into_iter()
                    .filter(|(_, g)| matches!(g, V::C(CV::Bool(true))))
                    .map(|(x, _)| x)
                    .collect(),
            )));
        }
        let list: Vec<CV> = match s {
            V::Set(u, _) => u.list.clone(),
            V::C(c) => c.elems()?,
            _ => return Err("filter over a set literal with runtime elements".into()),
        };
        let u = Rc::new(Univ::new(list));
        let mut bits = vec![V::C(CV::Bool(false)); u.len()];
        for (x, g) in picked {
            bits[u.idx[&x]] = g;
        }
        self.bits_to_set(cx, u, bits)
    }

    fn bits_to_set(&self, cx: &mut Cx, u: Rc<Univ>, bits: Vec<V>) -> R<V> {
        let mut ws = Vec::new();
        for w in 0..u.words() {
            let mut cm = 0u64;
            let mut may = 0u64;
            let mut terms = Vec::new();
            for i in 0..64.min(u.len() - 64 * w) {
                match &bits[64 * w + i] {
                    V::C(CV::Bool(false)) => {}
                    V::C(CV::Bool(true)) => {
                        cm |= 1 << i;
                        may |= 1 << i;
                    }
                    V::B(c) => {
                        terms.push(format!("(({c} as u64) << {i})"));
                        may |= 1 << i;
                    }
                    _ => unreachable!(),
                }
            }
            if cm != 0 || terms.is_empty() {
                terms.push(format!("{cm:#x}u64"));
            }
            ws.push((
                if may == cm {
                    format!("{cm:#x}u64")
                } else {
                    self.t(cx, "u64", terms.join(" | "))
                },
                may,
            ));
        }
        Ok(V::Set(u, ws))
    }

    fn bin(&self, cx: &mut Cx, env: &Env<'a>, op: &str, a: &'a Ast, b: &'a Ast) -> R<V> {
        use V::C;
        // x \in SUBSET y is x \subseteq y, which needs no SUBSET of a runtime y
        if let ("\\in" | "\\notin", Ast::Prefix("SUBSET", y)) = (op, b) {
            let yv = self.ev(cx, env, y)?;
            if !matches!(yv, C(_)) {
                let x = self.ev(cx, env, a)?;
                let r = self.set_op(cx, "\\", x, yv)?;
                let r = self.eq(cx, &r, &C(CV::Set(vec![])))?;
                return if op == "\\in" { Ok(r) } else { self.not(cx, r) };
            }
        }
        // short-circuit forms first: TLC evaluates `=>` lazily
        if op == "=>" {
            let x = self.ev(cx, env, a)?;
            if matches!(x, C(CV::Bool(false))) {
                return Ok(C(CV::Bool(true)));
            }
            let nx = self.not(cx, x)?;
            let y = self.ev(cx, env, b)?;
            return self.or(cx, nx, y);
        }
        let x = self.ev(cx, env, a)?;
        let y = self.ev(cx, env, b)?;
        match op {
            "=" => self.eq(cx, &x, &y),
            "#" | "/=" => {
                let e = self.eq(cx, &x, &y)?;
                self.not(cx, e)
            }
            "<=>" | "\\equiv" => self.eq(cx, &x, &y),
            "\\in" => self.mem(cx, &x, &y),
            "\\notin" => {
                let m = self.mem(cx, &x, &y)?;
                self.not(cx, m)
            }
            "+" | "-" | "*" | "\\div" | "%" | "^" | "<" | "<=" | "=<" | ">" | ">=" | "\\leq"
            | "\\geq" => self.arith(cx, op, x, y),
            ".." => {
                let (C(CV::Int(lo)), C(CV::Int(hi))) = (&x, &y) else {
                    return Err("a..b with runtime bounds".into());
                };
                Ok(C(CV::set((*lo..=*hi).map(CV::Int).collect())))
            }
            "\\cup" | "\\cap" | "\\" => self.set_op(cx, op, x, y),
            "\\subseteq" => {
                // x \subseteq y  <=>  x \ y = {}
                if let (C(p), C(q)) = (&x, &y) {
                    let qs = q.elems()?;
                    return Ok(C(CV::Bool(p.elems()?.iter().all(|e| qs.contains(e)))));
                }
                let d = self.set_op(cx, "\\", x, y)?;
                self.eq(cx, &d, &C(CV::Set(vec![])))
            }
            "\\o" => {
                let (Some(g), Some(h)) = (graph(&x), graph(&y)) else {
                    return Err("\\o on packed sequences".into());
                };
                Ok(norm(V::Tup(
                    g.into_iter().chain(h).map(|(_, v)| v).collect(),
                )))
            }
            ":>" => match x {
                C(k) => Ok(norm(V::Fun(vec![(k, y)]))),
                _ => Err(":> with a runtime key".into()),
            },
            "@@" => {
                let (Some(g), Some(h)) = (graph(&x), graph(&y)) else {
                    return Err("@@ of non-functions".into());
                };
                let mut kv = g;
                for (k, v) in h {
                    if !kv.iter().any(|(d, _)| *d == k) {
                        kv.push((k, v));
                    }
                }
                kv.sort_by(|a, b| a.0.cmp(&b.0));
                Ok(norm(V::Fun(kv)))
            }
            _ => Err(format!("unsupported operator {op}")),
        }
    }

    /// The variables an UNCHANGED names
    pub fn unchanged_vars(&self, env: &Env<'a>, x: &'a Ast) -> R<Vec<String>> {
        match x {
            Ast::Ident(n) if self.vars.contains(n) => Ok(vec![n.clone()]),
            Ast::Ident(n) => match lookup(env, n) {
                Some(Bind::Lazy(a, e)) => {
                    let e = e.clone();
                    self.unchanged_vars(&e, a)
                }
                _ => match self.defs.get(n.as_str()) {
                    Some(d) if d.params.is_empty() => self.unchanged_vars(&None, &d.body),
                    _ => Err(format!("UNCHANGED {n}: not a variable")),
                },
            },
            Ast::Tuple(xs) => Ok(xs
                .iter()
                .map(|x| self.unchanged_vars(env, x))
                .collect::<R<Vec<_>>>()?
                .concat()),
            _ => Err(format!("UNCHANGED of {x:?}")),
        }
    }
}

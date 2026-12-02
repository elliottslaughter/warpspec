//! Constant TLA+ values, known when the model is generated
//!
//! Sets are kept sorted and deduplicated, records sorted by field name, and a function
//! whose domain is 1..n is stored as a tuple, so derived equality is TLA+ equality.
//! Infinite or large sets that are only ever tested for membership stay symbolic

use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CV {
    Bool(bool),
    Int(i64),
    Str(String),
    /// a model value from the cfg
    Model(String),
    /// a sequence, or any function with domain 1..n
    Tup(Vec<CV>),
    Rec(Vec<(String, CV)>),
    Fun(Vec<(CV, CV)>),
    Set(Vec<CV>),
    Sym(Box<Sym>),
}

/// A set described rather than listed
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sym {
    Nat,
    Int,
    Str,
    Seq(CV),
    FuncSet(CV, CV),
    Subset(CV),
    RecSet(Vec<(String, CV)>),
    Product(Vec<CV>),
    /// a union with an infinite operand, such as `Int \cup {NULL}`: two or more sets, none of
    /// them itself a union, which is only ever tested for membership
    Cup(Vec<CV>),
    /// `a \ b` with `a` infinite and `b` listed, such as `Nat \ {0}`, which is only ever
    /// tested for membership, as TLC tests it: in `a` and not in `b`
    Diff(CV, CV),
}

pub type R<T> = Result<T, String>;

/// The start of a message for an error TLC's evaluation reports too, such as applying a
/// function outside its domain, as opposed to something the generator cannot lower
pub const EVAL_ERROR: &str = "evaluation error: ";

pub fn eval_error(m: String) -> String {
    format!("{EVAL_ERROR}{m}")
}

/// The type of a typed model value: TLC types a model value whose name is longer than two
/// characters with `_` second, such as `a_1`, by its first character, and stops when it
/// compares one with a value of another type
pub fn model_type(m: &str) -> Option<char> {
    let mut cs = m.chars();
    match (cs.next(), cs.next(), cs.next()) {
        (Some(c), Some('_'), Some(_)) => Some(c),
        _ => None,
    }
}

impl CV {
    pub fn set(mut xs: Vec<CV>) -> CV {
        xs.sort();
        xs.dedup();
        CV::Set(xs)
    }

    /// The union of two constant sets, kept described when either is infinite
    pub fn cup(a: CV, b: CV) -> R<CV> {
        if let (Ok(x), Ok(y)) = (a.elems(), b.elems()) {
            return Ok(CV::set(x.into_iter().chain(y).collect()));
        }
        let mut parts = Vec::new();
        for s in [a, b] {
            match s {
                CV::Sym(sym) => match *sym {
                    Sym::Cup(xs) => parts.extend(xs),
                    sym => parts.push(CV::Sym(Box::new(sym))),
                },
                CV::Set(ref xs) if xs.is_empty() => {}
                CV::Set(_) => parts.push(s),
                _ => return Err(format!("union of a non-set {s}")),
            }
        }
        parts.sort();
        parts.dedup();
        if parts.len() == 1 {
            return Ok(parts.pop().unwrap());
        }
        Ok(CV::Sym(Box::new(Sym::Cup(parts))))
    }

    pub fn rec(mut fs: Vec<(String, CV)>) -> CV {
        fs.sort_by(|a, b| a.0.cmp(&b.0));
        CV::Rec(fs)
    }

    /// A function from its graph; domain 1..n (or empty) becomes a tuple
    pub fn fun(mut kv: Vec<(CV, CV)>) -> CV {
        kv.sort_by(|a, b| a.0.cmp(&b.0));
        kv.dedup_by(|a, b| a.0 == b.0);
        let is_seq = kv
            .iter()
            .enumerate()
            .all(|(i, (k, _))| *k == CV::Int(i as i64 + 1));
        if is_seq {
            CV::Tup(kv.into_iter().map(|(_, v)| v).collect())
        } else {
            CV::Fun(kv)
        }
    }

    pub fn as_int(&self) -> R<i64> {
        match self {
            CV::Int(i) => Ok(*i),
            _ => Err(format!("expected an integer, got {self}")),
        }
    }

    pub fn as_bool(&self) -> R<bool> {
        match self {
            CV::Bool(b) => Ok(*b),
            _ => Err(format!("expected a boolean, got {self}")),
        }
    }

    /// The function's graph, viewing a tuple as a function on 1..n
    pub fn graph(&self) -> Option<Vec<(CV, CV)>> {
        match self {
            CV::Fun(kv) => Some(kv.clone()),
            CV::Tup(xs) => Some(
                xs.iter()
                    .enumerate()
                    .map(|(i, v)| (CV::Int(i as i64 + 1), v.clone()))
                    .collect(),
            ),
            CV::Rec(fs) => Some(
                fs.iter()
                    .map(|(k, v)| (CV::Str(k.clone()), v.clone()))
                    .collect(),
            ),
            _ => None,
        }
    }

    pub fn apply(&self, arg: &CV) -> R<CV> {
        match (self, arg) {
            (CV::Tup(xs), CV::Int(i)) if *i >= 1 && (*i as usize) <= xs.len() => {
                Ok(xs[*i as usize - 1].clone())
            }
            (CV::Rec(fs), CV::Str(k)) => fs
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.clone())
                .ok_or(eval_error(format!("no field {k}"))),
            (CV::Fun(kv), _) => kv
                .iter()
                .find(|(k, _)| k == arg)
                .map(|(_, v)| v.clone())
                .ok_or(eval_error(format!("{arg} not in the domain of {self}"))),
            _ => Err(eval_error(format!("cannot apply {self} to {arg}"))),
        }
    }

    pub fn field(&self, f: &str) -> R<CV> {
        match self {
            CV::Rec(fs) => fs
                .iter()
                .find(|(n, _)| n == f)
                .map(|(_, v)| v.clone())
                .ok_or(format!("no field {f} in {self}")),
            _ => Err(format!("field {f} of a non-record {self}")),
        }
    }

    /// The elements of a finite set, enumerating symbolic sets when they are finite
    pub fn elems(&self) -> R<Vec<CV>> {
        match self {
            CV::Set(xs) => Ok(xs.clone()),
            CV::Sym(s) => match &**s {
                Sym::FuncSet(d, c) => {
                    let d = d.elems()?;
                    let c = c.elems()?;
                    let mut out = vec![vec![]];
                    for k in &d {
                        let mut next = Vec::new();
                        for partial in &out {
                            for v in &c {
                                let mut p: Vec<(CV, CV)> = partial.clone();
                                p.push((k.clone(), v.clone()));
                                next.push(p);
                            }
                        }
                        out = next;
                    }
                    Ok(CV::set(out.into_iter().map(CV::fun).collect())).map(|s| {
                        if let CV::Set(xs) = s {
                            xs
                        } else {
                            unreachable!()
                        }
                    })
                }
                Sym::RecSet(fs) => {
                    let mut out: Vec<Vec<(String, CV)>> = vec![vec![]];
                    for (n, s) in fs {
                        let vs = s.elems()?;
                        let mut next = Vec::new();
                        for partial in &out {
                            for v in &vs {
                                let mut p = partial.clone();
                                p.push((n.clone(), v.clone()));
                                next.push(p);
                            }
                        }
                        out = next;
                    }
                    let CV::Set(xs) = CV::set(out.into_iter().map(CV::rec).collect()) else {
                        unreachable!()
                    };
                    Ok(xs)
                }
                Sym::Subset(s) => {
                    let base = s.elems()?;
                    if base.len() > 20 {
                        return Err(format!(
                            "SUBSET of {} elements is too large to enumerate",
                            base.len()
                        ));
                    }
                    let mut out = Vec::new();
                    for m in 0u64..(1 << base.len()) {
                        out.push(CV::set(
                            base.iter()
                                .enumerate()
                                .filter(|(i, _)| m >> i & 1 == 1)
                                .map(|(_, v)| v.clone())
                                .collect(),
                        ));
                    }
                    let CV::Set(xs) = CV::set(out) else {
                        unreachable!()
                    };
                    Ok(xs)
                }
                Sym::Product(ss) => {
                    let mut out: Vec<Vec<CV>> = vec![vec![]];
                    for s in ss {
                        let vs = s.elems()?;
                        let mut next = Vec::new();
                        for partial in &out {
                            for v in &vs {
                                let mut p = partial.clone();
                                p.push(v.clone());
                                next.push(p);
                            }
                        }
                        out = next;
                    }
                    let CV::Set(xs) = CV::set(out.into_iter().map(CV::Tup).collect()) else {
                        unreachable!()
                    };
                    Ok(xs)
                }
                Sym::Nat | Sym::Int | Sym::Str | Sym::Seq(_) | Sym::Cup(_) | Sym::Diff(..) => {
                    Err(format!("cannot enumerate the infinite set {self}"))
                }
            },
            _ => Err(format!("expected a set, got {self}")),
        }
    }

    /// Whether a constant set is finite, as TLC's IsFiniteSet
    pub fn finite(&self) -> R<bool> {
        Ok(match self {
            CV::Set(_) => true,
            CV::Sym(sym) => match &**sym {
                Sym::Nat | Sym::Int | Sym::Str => false,
                // only <<>> is a sequence over the empty set
                Sym::Seq(e) => e.elems().is_ok_and(|x| x.is_empty()),
                Sym::FuncSet(d, c) => {
                    let empty = |x: &CV| x.elems().is_ok_and(|x| x.is_empty());
                    empty(d) || empty(c) || (d.finite()? && c.finite()?)
                }
                Sym::Subset(b) => b.finite()?,
                Sym::RecSet(fs) => {
                    let mut all = true;
                    for (_, x) in fs {
                        if x.elems().is_ok_and(|x| x.is_empty()) {
                            return Ok(true);
                        }
                        all &= x.finite()?;
                    }
                    all
                }
                Sym::Product(xs) => {
                    let mut all = true;
                    for x in xs {
                        if x.elems().is_ok_and(|x| x.is_empty()) {
                            return Ok(true);
                        }
                        all &= x.finite()?;
                    }
                    all
                }
                Sym::Cup(xs) => {
                    let mut all = true;
                    for x in xs {
                        all &= x.finite()?;
                    }
                    all
                }
                // an infinite set less finitely many elements
                Sym::Diff(..) => false,
            },
            _ => return Err(eval_error(format!("IsFiniteSet of a non-set {self}"))),
        })
    }

    /// Membership in a constant set, symbolic or listed
    pub fn member(&self, s: &CV) -> R<bool> {
        match s {
            CV::Set(xs) => Ok(xs.binary_search(self).is_ok()),
            CV::Sym(sym) => match &**sym {
                // TLC compares a model value with anything, and stops on any other value of
                // the wrong kind
                Sym::Nat | Sym::Int | Sym::Str => match (&**sym, self) {
                    (Sym::Nat, CV::Int(i)) => Ok(*i >= 0),
                    (Sym::Int, CV::Int(_)) | (Sym::Str, CV::Str(_)) => Ok(true),
                    (_, CV::Model(_)) => Ok(false),
                    _ => Err(eval_error(format!(
                        "{self} compared with the members of {s}"
                    ))),
                },
                Sym::Seq(e) => match self {
                    CV::Tup(xs) => {
                        for x in xs {
                            if !x.member(e)? {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                },
                Sym::FuncSet(d, c) => {
                    let Some(g) = self.graph() else {
                        return Ok(false);
                    };
                    let dom = CV::set(g.iter().map(|(k, _)| k.clone()).collect());
                    if !set_eq(&dom, d)? {
                        return Ok(false);
                    }
                    for (_, v) in &g {
                        if !v.member(c)? {
                            return Ok(false);
                        }
                    }
                    Ok(true)
                }
                Sym::Subset(b) => match self {
                    CV::Set(xs) => {
                        for x in xs {
                            if !x.member(b)? {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                },
                Sym::RecSet(fs) => match self {
                    CV::Rec(rf) => {
                        if rf.len() != fs.len() {
                            return Ok(false);
                        }
                        let mut sorted = fs.clone();
                        sorted.sort_by(|a, b| a.0.cmp(&b.0));
                        for ((n, v), (m, s)) in rf.iter().zip(&sorted) {
                            if n != m || !v.member(s)? {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                },
                Sym::Cup(ss) => {
                    for s in ss {
                        if self.member(s)? {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                }
                Sym::Diff(a, b) => Ok(self.member(a)? && !self.member(b)?),
                Sym::Product(ss) => match self {
                    CV::Tup(xs) if xs.len() == ss.len() => {
                        for (x, s) in xs.iter().zip(ss) {
                            if !x.member(s)? {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                },
            },
            _ => Err(format!("membership in a non-set {s}")),
        }
    }
}

/// Set equality where either side may be symbolic but finite
pub fn set_eq(a: &CV, b: &CV) -> R<bool> {
    if a == b {
        return Ok(true);
    }
    Ok(a.elems()? == b.elems()?)
}

impl fmt::Display for CV {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            CV::Bool(b) => write!(f, "{}", if *b { "TRUE" } else { "FALSE" }),
            CV::Int(i) => write!(f, "{i}"),
            CV::Str(s) => write!(f, "\"{s}\""),
            CV::Model(s) => write!(f, "{s}"),
            CV::Tup(xs) => write!(
                f,
                "<<{}>>",
                xs.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            CV::Rec(fs) => write!(
                f,
                "[{}]",
                fs.iter()
                    .map(|(k, v)| format!("{k} |-> {v}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            CV::Fun(kv) => write!(
                f,
                "({})",
                kv.iter()
                    .map(|(k, v)| format!("{k} :> {v}"))
                    .collect::<Vec<_>>()
                    .join(" @@ ")
            ),
            CV::Set(xs) => write!(
                f,
                "{{{}}}",
                xs.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            CV::Sym(s) => write!(f, "{s:?}"),
        }
    }
}

/// A finite universe of constants with an index, for enums and bitsets
#[derive(Debug)]
pub struct Univ {
    pub list: Vec<CV>,
    pub idx: BTreeMap<CV, usize>,
    /// For a universe inferred from Init rather than declared by TypeOK, the name that
    /// a request to widen it is filed under (see `stage::WIDEN`)
    pub tag: Option<String>,
}

impl Univ {
    pub fn new(list: Vec<CV>) -> Self {
        let idx = list
            .iter()
            .enumerate()
            .map(|(i, v)| (v.clone(), i))
            .collect();
        Univ {
            list,
            idx,
            tag: None,
        }
    }

    pub fn tagged(list: Vec<CV>, tag: String) -> Self {
        Univ {
            tag: Some(tag),
            ..Univ::new(list)
        }
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn words(&self) -> usize {
        self.list.len().div_ceil(64)
    }
}

impl PartialEq for Univ {
    fn eq(&self, o: &Self) -> bool {
        self.list == o.list
    }
}

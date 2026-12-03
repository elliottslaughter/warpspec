//! SYMMETRY: the cfg's permutations of model values, closed into the group they generate
//! as TLC does (`tlc2/value/impl/MVPerms.java`, `permutationSubgroup`), and lowered to one
//! word-to-word map per group element over the packed layout. `fingerprint` hashes the
//! least of a state and its images, which is constant on each orbit, so the distinct
//! states found are the orbits TLC's least-value representative finds, whatever order
//! either side compares in

use crate::cv::{CV, R, Sym, Univ};
use crate::ty::{Edge, Lay, Layout, Pos, Ty};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;

/// A permutation of model values; points it fixes are left out
pub type Perm = BTreeMap<String, String>;

/// Above this many group elements the per-state cost (one map per element) is too high
const MAX_GROUP: usize = 40320;

/// The adjacent transpositions of `vals`, which generate every permutation of it
pub fn generators(vals: &[CV]) -> R<Vec<Perm>> {
    let names: Vec<String> = vals
        .iter()
        .map(|v| match v {
            CV::Model(m) => Ok(m.clone()),
            v => Err(format!("SYMMETRY permutes model values only, not {v}")),
        })
        .collect::<R<_>>()?;
    Ok(names
        .windows(2)
        .map(|w| Perm::from([(w[0].clone(), w[1].clone()), (w[1].clone(), w[0].clone())]))
        .collect())
}

/// A permutation given as a constant function from model values to model values
pub fn from_fun(f: &CV) -> R<Perm> {
    let g = f
        .graph()
        .ok_or(format!("SYMMETRY: {f} is not a function"))?;
    let mut p = Perm::new();
    for (k, v) in g {
        match (k, v) {
            (CV::Model(a), CV::Model(b)) if a != b => {
                p.insert(a, b);
            }
            (CV::Model(_), CV::Model(_)) => {}
            (k, v) => {
                return Err(format!(
                    "SYMMETRY: {k} :> {v} does not map a model value to one"
                ));
            }
        }
    }
    Ok(p)
}

/// `a` after `b`: x -> a(b(x))
fn compose(a: &Perm, b: &Perm) -> Perm {
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let mut out = Perm::new();
    for k in keys {
        let mid = b.get(k).unwrap_or(k);
        let img = a.get(mid).unwrap_or(mid);
        if img != k {
            out.insert(k.clone(), img.clone());
        }
    }
    out
}

/// The group the generators generate, without the identity
pub fn group(gens: &[Perm]) -> R<Vec<Perm>> {
    let gens: Vec<&Perm> = gens.iter().filter(|p| !p.is_empty()).collect();
    let mut seen: BTreeSet<Perm> = gens.iter().map(|p| (*p).clone()).collect();
    let mut out: Vec<Perm> = seen.iter().cloned().collect();
    let mut frontier = out.clone();
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for p in &frontier {
            for g in &gens {
                let q = compose(g, p);
                if !q.is_empty() && seen.insert(q.clone()) {
                    if seen.len() > MAX_GROUP {
                        return Err(format!("SYMMETRY group has over {MAX_GROUP} elements"));
                    }
                    next.push(q);
                }
            }
        }
        out.extend(next.iter().cloned());
        frontier = next;
    }
    Ok(out)
}

/// `c` with every model value renamed by `p`
pub fn apply(c: &CV, p: &Perm) -> CV {
    match c {
        CV::Model(m) => CV::Model(p.get(m).unwrap_or(m).clone()),
        CV::Tup(xs) => CV::Tup(xs.iter().map(|x| apply(x, p)).collect()),
        CV::Rec(fs) => CV::rec(fs.iter().map(|(n, x)| (n.clone(), apply(x, p))).collect()),
        CV::Fun(kv) => CV::fun(kv.iter().map(|(k, v)| (apply(k, p), apply(v, p))).collect()),
        CV::Set(xs) => CV::set(xs.iter().map(|x| apply(x, p)).collect()),
        CV::Sym(s) => CV::Sym(Box::new(apply_sym(s, p))),
        CV::Bool(_) | CV::Int(_) | CV::Str(_) => c.clone(),
    }
}

/// A described set with every model value in its parameters renamed by `p`, so that
/// `SUBSET {a}` and `[{a} -> BOOLEAN]` move with `a` the way their elements would
fn apply_sym(s: &Sym, p: &Perm) -> Sym {
    match s {
        Sym::Nat | Sym::Int | Sym::Str => s.clone(),
        Sym::Seq(x) => Sym::Seq(apply(x, p)),
        Sym::FuncSet(d, r) => Sym::FuncSet(apply(d, p), apply(r, p)),
        Sym::Subset(x) => Sym::Subset(apply(x, p)),
        Sym::RecSet(fs) => Sym::RecSet(fs.iter().map(|(n, x)| (n.clone(), apply(x, p))).collect()),
        Sym::Product(xs) => Sym::Product(xs.iter().map(|x| apply(x, p)).collect()),
        Sym::Cup(xs) => Sym::Cup(xs.iter().map(|x| apply(x, p)).collect()),
        Sym::Diff(a, b) => Sym::Diff(apply(a, p), apply(b, p)),
    }
}

/// `t` without where its bounds came from: that changes what crossing a bound means, not how
/// a value is stored, so two leaves that differ only in it can trade bits
fn encoding(t: &Ty) -> Ty {
    match t {
        Ty::Int { lo, hi, .. } => Ty::Int {
            lo: *lo,
            hi: *hi,
            lo_e: Edge::Encoding,
            hi_e: Edge::Encoding,
        },
        Ty::Rec(fs) => Ty::Rec(fs.iter().map(|(n, t)| (n.clone(), encoding(t))).collect()),
        Ty::Var { shapes, fields } => Ty::Var {
            shapes: shapes.clone(),
            fields: fields
                .iter()
                .map(|(n, t)| (n.clone(), encoding(t)))
                .collect(),
        },
        Ty::Fun(kv) => Ty::Fun(kv.iter().map(|(k, t)| (k.clone(), encoding(t))).collect()),
        Ty::Seq { elem, cap, .. } => Ty::Seq {
            elem: Box::new(encoding(elem)),
            cap: *cap,
            cap_c: false,
        },
        Ty::Map { keys, val } => Ty::Map {
            keys: keys.clone(),
            val: Box::new(encoding(val)),
        },
        Ty::Bool | Ty::Enum(_) | Ty::Set(_) => t.clone(),
    }
}

/// Where each element of `u` goes under `p`, by index
fn remap(u: &Univ, p: &Perm, path: &str) -> R<Vec<usize>> {
    u.list
        .iter()
        .map(|x| {
            let y = apply(x, p);
            u.idx.get(&y).copied().ok_or_else(|| {
                crate::stage::want(u, &y);
                format!(
                    "{path}: holds {x} but not its symmetric image {y}, so SYMMETRY does not apply"
                )
            })
        })
        .collect()
}

fn is_id(m: &[usize]) -> bool {
    m.iter().enumerate().all(|(i, j)| i == *j)
}

/// One field copied from `s` into the permuted state, optionally through a remap table,
/// and only when a length field exceeds `cmin` (a sequence position past its length stays 0)
#[derive(Clone, Copy)]
struct Move {
    src: Pos,
    dst: Pos,
    /// offset into the flat table, or u32::MAX for none
    tab: u32,
    /// (word, bit, width) of the length field the move depends on, and its threshold
    cond: (usize, u32, u32, i64),
}

const NO_COND: (usize, u32, u32, i64) = (0, 0, 0, -1);

/// The moves for one group element: bits kept in place, and the rest
struct Emit<'a> {
    p: &'a Perm,
    keep: Vec<u64>,
    moves: Vec<Move>,
    /// remap tables, flat, shared across leaves and permutations by contents
    tables: &'a mut HashMap<Vec<u64>, u32>,
    flat: &'a mut Vec<u64>,
}

fn bits(p: &Pos) -> u64 {
    crate::stage::mask(p.width) << p.off
}

impl Emit<'_> {
    fn copy(&mut self, a: &Pos, b: &Pos, tab: u32, cond: (usize, u32, u32, i64)) {
        if a.width == 0 {
            return;
        }
        if tab == u32::MAX && cond == NO_COND && a.w == b.w && a.off == b.off {
            self.keep[a.w] |= bits(a);
        } else {
            self.moves.push(Move {
                src: *a,
                dst: *b,
                tab,
                cond,
            });
        }
    }

    fn table(&mut self, m: &[usize], width: u32) -> u32 {
        // padded to every code the leaf can hold, so a lookup never goes out of bounds
        let mut v: Vec<u64> = (0..1u64 << width).collect();
        for (i, j) in m.iter().enumerate() {
            v[i] = *j as u64;
        }
        if let Some(o) = self.tables.get(&v) {
            return *o;
        }
        let o = self.flat.len() as u32;
        self.flat.extend(&v);
        self.tables.insert(v, o);
        o
    }

    /// Whether `p` leaves every value of `t` unchanged
    fn fixed(&self, t: &Ty, path: &str) -> R<bool> {
        Ok(match t {
            Ty::Int { .. } | Ty::Bool => true,
            Ty::Enum(u) | Ty::Set(u) => is_id(&remap(u, self.p, path)?),
            Ty::Rec(fs) => fs
                .iter()
                .map(|(_, t)| self.fixed(t, path))
                .collect::<R<Vec<_>>>()?
                .into_iter()
                .all(|x| x),
            Ty::Fun(kv) => {
                kv.iter().all(|(k, _)| apply(k, self.p) == *k)
                    && kv
                        .iter()
                        .map(|(_, t)| self.fixed(t, path))
                        .collect::<R<Vec<_>>>()?
                        .into_iter()
                        .all(|x| x)
            }
            Ty::Seq { elem, .. } => self.fixed(elem, path)?,
            // a variant record's fields share bits between shapes, which no per-leaf table
            // remaps, so only one the permutation leaves alone is supported
            Ty::Var { fields, .. } => {
                for (n, t) in fields {
                    if !self.fixed(t, path)? {
                        return Err(format!(
                            "{path}: SYMMETRY permutes field {n} of a record whose fields vary, which is not supported"
                        ));
                    }
                }
                true
            }
            Ty::Map { keys, val } => is_id(&remap(keys, self.p, path)?) && self.fixed(val, path)?,
        })
    }

    /// Moves the image of the value at `src` into `dst`, which has the same type
    fn mv(&mut self, src: &Lay, dst: &Lay, path: &str) -> R<()> {
        match (src, dst) {
            // a field and its image can have different encodings (bounds inferred per
            // argument, say 0..2 at f[a] and 1..3 at f[b]); copying bits between them would
            // give symmetric states different images, so they must be stored the same way
            (Lay::Leaf(_, t), Lay::Leaf(_, t2)) if encoding(t) != encoding(t2) => {
                return Err(format!(
                    "{path}: its type differs from its symmetric image's ({t:?} against {t2:?}), so SYMMETRY does not apply"
                ));
            }
            (Lay::Set(u, _), Lay::Set(u2, _)) if u != u2 => {
                return Err(format!(
                    "{path}: a set over a different universe than its symmetric image's, so SYMMETRY does not apply"
                ));
            }
            (Lay::Rec(fs), Lay::Rec(gs))
                if fs.len() != gs.len() || fs.iter().zip(gs).any(|((n, _), (m, _))| n != m) =>
            {
                return Err(format!(
                    "{path}: record fields differ from its symmetric image's, so SYMMETRY does not apply"
                ));
            }
            (Lay::Leaf(a, t), Lay::Leaf(b, _)) => {
                if a.width == 0 || self.fixed(t, path)? {
                    self.copy(a, b, u32::MAX, NO_COND);
                    return Ok(());
                }
                match t {
                    Ty::Enum(u) => {
                        let m = remap(u, self.p, path)?;
                        let tab = self.table(&m, a.width);
                        self.copy(a, b, tab, NO_COND);
                    }
                    Ty::Seq {
                        elem,
                        cap: Some(cap),
                        ..
                    } => {
                        let Ty::Enum(u) = &**elem else {
                            return Err(format!(
                                "{path}: SYMMETRY over a sequence of {elem:?} is not supported"
                            ));
                        };
                        let m = remap(u, self.p, path)?;
                        let ew = elem.width()?;
                        let tab = self.table(&m, ew);
                        let lw = crate::ty::clog2(*cap as u128 + 1);
                        let at = |p: &Pos, off: u32, width: u32| Pos {
                            id: p.id,
                            w: p.w,
                            off: p.off + off,
                            width,
                        };
                        self.copy(&at(a, 0, lw), &at(b, 0, lw), u32::MAX, NO_COND);
                        // only positions below the length are remapped; padding stays 0
                        for i in 0..*cap {
                            let off = lw + ew * i as u32;
                            self.copy(
                                &at(a, off, ew),
                                &at(b, off, ew),
                                tab,
                                (a.w, a.off, lw, i as i64),
                            );
                        }
                    }
                    t => {
                        return Err(format!(
                            "{path}: SYMMETRY over a leaf of {t:?} is not supported"
                        ));
                    }
                }
            }
            (Lay::Wide(a0, a1, t), Lay::Wide(b0, b1, t2)) => {
                if encoding(t) != encoding(t2) {
                    return Err(format!(
                        "{path}: its type differs from its symmetric image's ({t:?} against {t2:?}), so SYMMETRY does not apply"
                    ));
                }
                if !self.fixed(t, path)? {
                    return Err(format!(
                        "{path}: SYMMETRY over a sequence wider than a word whose elements it permutes is not supported"
                    ));
                }
                self.copy(a0, b0, u32::MAX, NO_COND);
                self.copy(a1, b1, u32::MAX, NO_COND);
            }
            (Lay::Set(u, ps), Lay::Set(_, qs)) => {
                let m = remap(u, self.p, path)?;
                for (i, j) in m.iter().enumerate() {
                    let (pa, pb) = (&ps[i / 64], &qs[j / 64]);
                    let a = Pos {
                        id: pa.id,
                        w: pa.w,
                        off: pa.off + (i % 64) as u32,
                        width: 1,
                    };
                    let b = Pos {
                        id: pb.id,
                        w: pb.w,
                        off: pb.off + (j % 64) as u32,
                        width: 1,
                    };
                    self.copy(&a, &b, u32::MAX, NO_COND);
                }
            }
            (Lay::Map { keys: u, .. }, Lay::Map { keys: u2, .. }) if u != u2 => {
                return Err(format!(
                    "{path}: a function over different keys than its symmetric image's, so SYMMETRY does not apply"
                ));
            }
            // values copy bit for bit, so both maps must store them the same way
            (Lay::Map { val: t, .. }, Lay::Map { val: t2, .. }) if encoding(t) != encoding(t2) => {
                return Err(format!(
                    "{path}: its values' type differs from its symmetric image's ({t:?} against {t2:?}), so SYMMETRY does not apply"
                ));
            }
            (
                Lay::Map {
                    keys,
                    dom,
                    vals,
                    val,
                },
                Lay::Map {
                    dom: dom2,
                    vals: vals2,
                    ..
                },
            ) => {
                // a key's domain bit and value move to its image's; a value is remapped only
                // where its key is present, so an absent key's zero bits stay zero
                let m = remap(keys, self.p, path)?;
                let fixed = val.width()? == 0 || self.fixed(val, path)?;
                let tab = match (fixed, val) {
                    (true, _) => u32::MAX,
                    (false, Ty::Enum(u)) => {
                        let r = remap(u, self.p, path)?;
                        self.table(&r, val.width()?)
                    }
                    (false, t) => {
                        return Err(format!(
                            "{path}: SYMMETRY over function values of {t:?} is not supported"
                        ));
                    }
                };
                let bit = |ps: &[Pos], i: usize| Pos {
                    id: ps[i / 64].id,
                    w: ps[i / 64].w,
                    off: ps[i / 64].off + (i % 64) as u32,
                    width: 1,
                };
                for (i, j) in m.iter().enumerate() {
                    let (a, b) = (bit(dom, i), bit(dom2, *j));
                    self.copy(&a, &b, u32::MAX, NO_COND);
                    let cond = if tab == u32::MAX {
                        NO_COND
                    } else {
                        (a.w, a.off, 1, 0)
                    };
                    self.copy(&vals[i], &vals2[*j], tab, cond);
                }
            }
            (Lay::Rec(fs), Lay::Rec(gs)) => {
                for ((n, a), (_, b)) in fs.iter().zip(gs) {
                    self.mv(a, b, &format!("{path}.{n}"))?;
                }
            }
            (Lay::Fun(kv), Lay::Fun(kv2)) => {
                for (k, a) in kv {
                    let k2 = apply(k, self.p);
                    let b = kv2
                        .iter()
                        .find(|(k, _)| *k == k2)
                        .map(|(_, l)| l)
                        .ok_or(format!(
                            "{path}: domain holds {k} but not its symmetric image {k2}"
                        ))?;
                    self.mv(a, b, &format!("{path}[{k}]"))?;
                }
            }
            _ => return Err(format!("{path}: layouts differ under SYMMETRY")),
        }
        Ok(())
    }
}

/// Rust source for `canon`, the least of a state and its images under `group`. The images
/// come from tables rather than unrolled code: per element, a mask of bits that stay put
/// and a list of field moves, so code size does not grow with the group
pub fn canon_src(layout: &Layout, group: &[Perm]) -> R<String> {
    let mut tables = HashMap::new();
    let mut flat = Vec::new();
    let mut keeps = Vec::new();
    let mut moves = Vec::new();
    let mut start = vec![0usize];
    for p in group {
        let mut e = Emit {
            p,
            keep: vec![0; layout.words],
            moves: Vec::new(),
            tables: &mut tables,
            flat: &mut flat,
        };
        for (n, l) in &layout.vars {
            e.mv(l, l, n)?;
        }
        keeps.push(e.keep);
        moves.extend(e.moves);
        start.push(moves.len());
    }
    let mut o = String::new();
    let row = |xs: &[u64]| {
        xs.iter()
            .map(|x| format!("{x:#x}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    writeln!(
        o,
        "/// SYMMETRY: per group element, the bits that stay in place"
    )
    .unwrap();
    writeln!(
        o,
        "const SYM_KEEP: [[u64; W]; {}] = [{}];",
        group.len(),
        keeps
            .iter()
            .map(|k| format!("[{}]", row(k)))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    writeln!(o, "/// Where each group element's moves start in SYM_MOVES").unwrap();
    writeln!(o, "const SYM_START: [u32; {}] = {:?};", start.len(), start).unwrap();
    writeln!(o, "/// (src word, src bit, width, dst word, dst bit, table offset or u32::MAX, length word, bit, width, threshold)").unwrap();
    let mv: Vec<String> = moves
        .iter()
        .map(|m| {
            format!(
                "({}, {}, {}, {}, {}, {}, {}, {}, {}, {})",
                m.src.w,
                m.src.off,
                m.src.width,
                m.dst.w,
                m.dst.off,
                m.tab,
                m.cond.0,
                m.cond.1,
                m.cond.2,
                m.cond.3
            )
        })
        .collect();
    writeln!(
        o,
        "const SYM_MOVES: [(u32, u32, u32, u32, u32, u32, u32, u32, u32, i64); {}] = [{}];",
        mv.len(),
        mv.join(", ")
    )
    .unwrap();
    writeln!(o, "/// Enum remap tables, flat").unwrap();
    writeln!(
        o,
        "const SYM_TAB: [u64; {}] = [{}];",
        flat.len().max(1),
        if flat.is_empty() {
            "0".into()
        } else {
            row(&flat)
        }
    )
    .unwrap();
    o.push_str(
        r#"
#[inline(always)]
fn sym_field(s: &State, w: u32, off: u32, width: u32) -> u64 {
    let m = if width >= 64 { u64::MAX } else { (1u64 << width) - 1 };
    (s[w as usize] >> off) & m
}

/// The least of `s` and its images under the other elements of the SYMMETRY group, which
/// TLC fingerprints. Inlined because the GPU build allows no calls in the PTX; the body is
/// a walk over the tables, so each copy stays small whatever the group's size
#[inline(always)]
pub fn canon(s: &State) -> State {
    let mut m = *s;
    let mut k = 0;
    while k < SYM_KEEP.len() {
        let mut t = [0u64; W];
        let mut w = 0;
        while w < W {
            t[w] = s[w] & SYM_KEEP[k][w];
            w += 1;
        }
        let mut i = SYM_START[k] as usize;
        while i < SYM_START[k + 1] as usize {
            let (sw, so, width, dw, dof, tab, cw, co, cwidth, cmin) = SYM_MOVES[i];
            if sym_field(s, cw, co, cwidth) as i64 > cmin {
                let mut x = sym_field(s, sw, so, width);
                if tab != u32::MAX {
                    x = SYM_TAB[tab as usize + x as usize];
                }
                t[dw as usize] |= x << dof;
            }
            i += 1;
        }
        if t < m {
            m = t;
        }
        k += 1;
    }
    m
}

"#,
    );
    Ok(o)
}

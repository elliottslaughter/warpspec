//! SYMMETRY: the cfg's permutations of model values, closed into the group they generate
//! as TLC does (`tlc2/value/impl/MVPerms.java`, `permutationSubgroup`), and lowered per
//! group element to masked shifts and table lookups over the packed layout. `fingerprint`
//! hashes the least of a state and its images, which is constant on each orbit, so the
//! distinct states found are the orbits TLC's least-value representative finds, whatever
//! order either side compares in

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
        .ok_or_else(|| format!("SYMMETRY: {f} is not a function"))?;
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
        Sym::Nat | Sym::Int | Sym::Str | Sym::Any => s.clone(),
        Sym::Seq(x) => Sym::Seq(apply(x, p)),
        Sym::FuncSet(d, r) => Sym::FuncSet(apply(d, p), apply(r, p)),
        Sym::Subset(x) => Sym::Subset(apply(x, p)),
        Sym::RecSet(fs) => Sym::RecSet(fs.iter().map(|(n, x)| (n.clone(), apply(x, p))).collect()),
        Sym::Product(xs) => Sym::Product(xs.iter().map(|x| apply(x, p)).collect()),
        Sym::Cup(xs) => Sym::Cup(xs.iter().map(|x| apply(x, p)).collect()),
        Sym::Diff(a, b) => Sym::Diff(apply(a, p), apply(b, p)),
        Sym::Perms(b) => Sym::Perms(apply(b, p)),
    }
}

/// `t` without where its bounds came from: that changes what crossing a bound means, not how
/// a value is stored, so two leaves that differ only in it can trade bits
fn encoding(t: &Ty) -> Ty {
    match t {
        Ty::Dyn => Ty::Dyn,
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
        Ty::Bool | Ty::Enum(_) | Ty::Set(_) | Ty::Sparse { .. } => t.clone(),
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

/// A test on the source state that a remapped field is present: the code at (word, bit,
/// width) is one of the bits of `mask`. A sequence position past the length and a field
/// a variant record's shape lacks are packed as zero bits, which must stay zero in the
/// image rather than be remapped as if they held the code 0
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Cond {
    w: usize,
    off: u32,
    width: u32,
    mask: u64,
}

/// A field read from the source state, remapped through a table, and written to the image,
/// when every one of `conds` holds
struct Look {
    src: Pos,
    dst: Pos,
    tab: u32,
    conds: Vec<Cond>,
}

/// The image of one group element over the packed layout: bit runs copied by a shift, which
/// merge into one masked shift per (source word, destination word, distance), and fields
/// remapped through tables
struct Emit<'a> {
    p: &'a Perm,
    /// (destination word, source word, distance) -> the source bits moved that far
    shifts: BTreeMap<(usize, usize, i32), u64>,
    looks: Vec<Look>,
    /// handles into the interned arena, permuted there (`tab` unused)
    dyns: Vec<Look>,
    /// remap tables, flat, shared across fields and elements by contents
    tables: &'a mut HashMap<Vec<u64>, u32>,
    flat: &'a mut Vec<u64>,
}

/// The `width` bits at `off` within the field at `p`
fn sub(p: &Pos, off: u32, width: u32) -> Pos {
    Pos {
        id: p.id,
        w: p.w,
        off: p.off + off,
        width,
    }
}

impl Emit<'_> {
    fn copy(&mut self, a: &Pos, b: &Pos) {
        if a.width == 0 {
            return;
        }
        let d = b.off as i32 - a.off as i32;
        *self.shifts.entry((b.w, a.w, d)).or_default() |= crate::stage::mask(a.width) << a.off;
    }

    /// Offset of the table mapping each code of a `width`-bit field through `m`, and whether
    /// it maps 0 to itself
    fn table(&mut self, m: &[usize], width: u32) -> (u32, bool) {
        // padded to every code the field can hold, so a lookup never goes out of bounds
        let mut v: Vec<u64> = (0..1u64 << width).collect();
        for (i, j) in m.iter().enumerate() {
            v[i] = *j as u64;
        }
        let zero = v[0] == 0;
        if let Some(o) = self.tables.get(&v) {
            return (*o, zero);
        }
        let o = self.flat.len() as u32;
        self.flat.extend(&v);
        self.tables.insert(v, o);
        (o, zero)
    }

    /// Whether `p` leaves every value of `t` unchanged; an error when it takes some value of
    /// `t` outside `t`. Every part is checked, a zero-width one included, since a part `p`
    /// fixes can still be one whose image is missing
    fn fixed(&self, t: &Ty, path: &str) -> R<bool> {
        Ok(match t {
            // a handle's value is only in the arena, which `canon` permutes at run time
            Ty::Dyn => false,
            Ty::Int { .. } | Ty::Bool => true,
            Ty::Enum(u) | Ty::Set(u) => is_id(&remap(u, self.p, path)?),
            // a shape that is a model value, rather than a field set, moves with its image
            Ty::Var { shapes, fields } => {
                let mut all = is_id(&remap(shapes, self.p, path)?);
                for (n, t) in fields {
                    all &= self.fixed(t, &format!("{path}.{n}"))?;
                }
                all
            }
            Ty::Rec(fs) => {
                let mut all = true;
                for (n, t) in fs {
                    all &= self.fixed(t, &format!("{path}.{n}"))?;
                }
                all
            }
            Ty::Fun(kv) => {
                let mut all = true;
                for (k, t) in kv {
                    let k2 = apply(k, self.p);
                    if !kv.iter().any(|(k, _)| *k == k2) {
                        return Err(format!(
                            "{path}: domain holds {k} but not its symmetric image {k2}"
                        ));
                    }
                    all &= k2 == *k;
                    all &= self.fixed(t, &format!("{path}[{k}]"))?;
                }
                all
            }
            Ty::Map { keys, val } => is_id(&remap(keys, self.p, path)?) && self.fixed(val, path)?,
            // a sequence bounded to length 0 is only `<<>>`, so its element type holds nothing
            Ty::Seq { cap: Some(0), .. } => true,
            Ty::Seq { elem, .. } | Ty::Sparse { elem, .. } => self.fixed(elem, path)?,
        })
    }

    /// Whether the image of a value of type `t` reads the conditions `leaf` is given: whether
    /// a lookup in it could turn the zero bits of an absent value into nonzero ones. Shifts,
    /// and a set's moved bits, keep zero bits zero, and so does a table that maps 0 to itself
    fn reads_conds(&self, t: &Ty, path: &str) -> R<bool> {
        if t.width()? == 0 || self.fixed(t, path)? {
            return Ok(false);
        }
        Ok(match t {
            Ty::Int { .. } | Ty::Bool | Ty::Set(_) => false,
            // the image of handle 0 is some other value's handle
            Ty::Dyn => true,
            Ty::Enum(u) => remap(u, self.p, path)?.first().is_some_and(|&j| j != 0),
            Ty::Var { shapes, fields } => {
                let mut any = remap(shapes, self.p, path)?
                    .first()
                    .is_some_and(|&j| j != 0);
                for (n, t) in fields {
                    any |= self.reads_conds(t, &format!("{path}.{n}"))?;
                }
                any
            }
            Ty::Rec(fs) => {
                let mut any = false;
                for (n, t) in fs {
                    any |= self.reads_conds(t, &format!("{path}.{n}"))?;
                }
                any
            }
            Ty::Fun(kv) => {
                let mut any = false;
                for (k, t) in kv {
                    any |= self.reads_conds(t, &format!("{path}[{k}]"))?;
                }
                any
            }
            Ty::Seq { elem, .. } | Ty::Sparse { elem, .. } => self.reads_conds(elem, path)?,
            // `leaf` refuses a map it would have to remap
            Ty::Map { .. } => false,
        })
    }

    /// Moves the image of the value of type `t` packed at `a` into `b`, inside one leaf;
    /// `conds` say when the value is present at all
    fn leaf(&mut self, t: &Ty, a: &Pos, b: &Pos, conds: &[Cond], path: &str) -> R<()> {
        // a zero-width value has no bits to move, but its type must still hold its image
        if self.fixed(t, path)? || a.width == 0 {
            self.copy(a, b);
            return Ok(());
        }
        match t {
            Ty::Int { .. } | Ty::Bool => self.copy(a, b),
            Ty::Dyn => self.dyns.push(Look {
                src: *a,
                dst: *b,
                tab: 0,
                conds: conds.to_vec(),
            }),
            Ty::Enum(u) => {
                let m = remap(u, self.p, path)?;
                let (tab, zero) = self.table(&m, a.width);
                // absent bits are zero, and a table that keeps 0 keeps them so
                let conds = if zero { Vec::new() } else { conds.to_vec() };
                self.looks.push(Look {
                    src: *a,
                    dst: *b,
                    tab,
                    conds,
                });
            }
            Ty::Set(u) => {
                for (i, j) in remap(u, self.p, path)?.into_iter().enumerate() {
                    self.copy(&sub(a, i as u32, 1), &sub(b, j as u32, 1));
                }
            }
            Ty::Rec(fs) => {
                let mut off = 0;
                for (n, ft) in fs {
                    let fw = ft.width()?;
                    let (x, y) = (sub(a, off, fw), sub(b, off, fw));
                    self.leaf(ft, &x, &y, conds, &format!("{path}.{n}"))?;
                    off += fw;
                }
            }
            Ty::Fun(kv) => {
                let mut offs = Vec::with_capacity(kv.len());
                let mut off = 0;
                for (_, ft) in kv {
                    offs.push(off);
                    off += ft.width()?;
                }
                for (i, (k, ft)) in kv.iter().enumerate() {
                    let k2 = apply(k, self.p);
                    let j = kv.iter().position(|(k, _)| *k == k2).ok_or_else(|| {
                        format!("{path}: domain holds {k} but not its symmetric image {k2}")
                    })?;
                    if encoding(ft) != encoding(&kv[j].1) {
                        return Err(format!(
                            "{path}[{k}]: its type differs from its symmetric image's ({ft:?} against {:?}), so SYMMETRY does not apply",
                            kv[j].1
                        ));
                    }
                    let fw = ft.width()?;
                    let (x, y) = (sub(a, offs[i], fw), sub(b, offs[j], fw));
                    self.leaf(ft, &x, &y, conds, &format!("{path}[{k}]"))?;
                }
            }
            Ty::Seq {
                elem,
                cap: Some(cap),
                ..
            } => {
                let lw = crate::ty::clog2(*cap as u128 + 1);
                let ew = elem.width()?;
                self.copy(&sub(a, 0, lw), &sub(b, 0, lw));
                if ew == 0 {
                    // only the length is stored, and `fixed` has checked the elements' images
                    return Ok(());
                }
                for i in 0..*cap as u32 {
                    // a sequence of nonzero-width elements fits one word, so its length is
                    // below 64 and every length code has a bit in the mask
                    let longer = (i as u64 + 1..=*cap as u64).fold(0u64, |m, n| m | 1 << n);
                    let mut c = conds.to_vec();
                    c.push(Cond {
                        w: a.w,
                        off: a.off,
                        width: lw,
                        mask: longer,
                    });
                    let off = lw + ew * i;
                    let (x, y) = (sub(a, off, ew), sub(b, off, ew));
                    self.leaf(elem, &x, &y, &c, &format!("{path}[{}]", i + 1))?;
                }
            }
            Ty::Seq { .. } => return Err(format!("{path}: a sequence without a length bound")),
            Ty::Map { .. } => {
                return Err(format!(
                    "{path}: SYMMETRY over a function whose domain varies, held in another value, is not supported"
                ));
            }
            // a permuted member would move to another slot to keep the slots sorted, which
            // no per-leaf table does
            Ty::Sparse { .. } => {
                return Err(format!(
                    "{path}: SYMMETRY permutes the members of a sparse set, which is not supported"
                ));
            }
            Ty::Var { shapes, fields } => {
                let sw = crate::ty::clog2(shapes.len() as u128);
                let m = remap(shapes, self.p, path)?;
                if is_id(&m) {
                    self.copy(&sub(a, 0, sw), &sub(b, 0, sw));
                } else {
                    // a shape that is a symmetric model value takes its image's index, as
                    // an enum's code does; field sets name strings, which stay put
                    let (tab, zero) = self.table(&m, sw);
                    let conds = if zero { Vec::new() } else { conds.to_vec() };
                    self.looks.push(Look {
                        src: sub(a, 0, sw),
                        dst: sub(b, 0, sw),
                        tab,
                        conds,
                    });
                }
                let mut off = sw;
                for (n, ft) in fields {
                    let fw = ft.width()?;
                    let has: Vec<bool> = shapes
                        .list
                        .iter()
                        .map(|s| s.elems().is_ok_and(|xs| xs.contains(&CV::Str(n.clone()))))
                        .collect();
                    let mut c = conds.to_vec();
                    let path_n = format!("{path}.{n}");
                    // an absent field's zero bits stay zero under a shift or a table that
                    // keeps 0, so only a field remapped through another table needs the test
                    // that it is present
                    if has.iter().any(|h| !h) && self.reads_conds(ft, &path_n)? {
                        if shapes.len() > 64 {
                            return Err(format!(
                                "{path}: SYMMETRY permutes field {n} of a record with over 64 shapes, which is not supported"
                            ));
                        }
                        let mask = has
                            .iter()
                            .enumerate()
                            .filter(|(_, h)| **h)
                            .fold(0u64, |m, (i, _)| m | 1 << i);
                        c.push(Cond {
                            w: a.w,
                            off: a.off,
                            width: sw,
                            mask,
                        });
                    }
                    let (x, y) = (sub(a, off, fw), sub(b, off, fw));
                    self.leaf(ft, &x, &y, &c, &path_n)?;
                    off += fw;
                }
            }
        }
        Ok(())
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
            (Lay::Sparse(t, ..), Lay::Sparse(t2, ..)) if encoding(t) != encoding(t2) => {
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
            (Lay::Leaf(a, t), Lay::Leaf(b, _)) => self.leaf(t, a, b, &[], path)?,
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
                self.copy(a0, b0);
                self.copy(a1, b1);
            }
            (Lay::Set(u, ps), Lay::Set(_, qs)) => {
                let m = remap(u, self.p, path)?;
                for (i, j) in m.iter().enumerate() {
                    let a = sub(&ps[i / 64], (i % 64) as u32, 1);
                    let b = sub(&qs[j / 64], (j % 64) as u32, 1);
                    self.copy(&a, &b);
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
                    (true, _) => None,
                    (false, Ty::Enum(u)) => {
                        let r = remap(u, self.p, path)?;
                        Some(self.table(&r, val.width()?))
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
                    self.copy(&a, &b);
                    let Some((tab, zero)) = tab else {
                        self.copy(&vals[i], &vals2[*j]);
                        continue;
                    };
                    // the value is looked up only where its key's domain bit is 1, unless the
                    // table keeps an absent value's 0
                    let conds = if zero {
                        Vec::new()
                    } else {
                        vec![Cond {
                            w: a.w,
                            off: a.off,
                            width: 1,
                            mask: 1 << 1,
                        }]
                    };
                    self.looks.push(Look {
                        src: vals[i],
                        dst: vals2[*j],
                        tab,
                        conds,
                    });
                }
            }
            // a permuted member would move to another slot to keep the slots sorted, which
            // no per-leaf table does, so only a set the permutation leaves alone is supported
            (Lay::Sparse(t, n, ps), Lay::Sparse(_, m, qs)) => {
                if !self.fixed(t, path)? {
                    return Err(format!(
                        "{path}: SYMMETRY permutes the members of a sparse set, which is not supported"
                    ));
                }
                self.copy(n, m);
                for (a, b) in ps.iter().zip(qs) {
                    self.copy(a, b);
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
                        .ok_or_else(|| {
                            format!("{path}: domain holds {k} but not its symmetric image {k2}")
                        })?;
                    self.mv(a, b, &format!("{path}[{k}]"))?;
                }
            }
            _ => return Err(format!("{path}: layouts differ under SYMMETRY")),
        }
        Ok(())
    }
}

/// The tables `canon` walks, grouped by (group element, destination word)
#[derive(Default)]
struct Tables {
    /// where each group's masked shifts start; one more entry than there are groups
    shift_at: Vec<usize>,
    /// (source word, left shift, right shift, source mask)
    shifts: Vec<(usize, u32, u32, u64)>,
    look_at: Vec<usize>,
    /// (source word, source bit, width, destination bit, table, first condition, end)
    looks: Vec<(usize, u32, u32, u32, u32, usize, usize)>,
    dyn_at: Vec<usize>,
    /// (source word, source bit, destination bit, first condition, end)
    dyns: Vec<(usize, u32, u32, usize, usize)>,
    conds: Vec<Cond>,
    cond_ix: HashMap<Vec<Cond>, usize>,
}

impl Tables {
    /// The range of `cs` in the flat condition list, shared by every look with the same list
    fn conds(&mut self, cs: &[Cond]) -> (usize, usize) {
        if cs.is_empty() {
            return (0, 0);
        }
        let at = match self.cond_ix.get(cs) {
            Some(&at) => at,
            None => {
                let at = self.conds.len();
                self.conds.extend_from_slice(cs);
                self.cond_ix.insert(cs.to_vec(), at);
                at
            }
        };
        (at, at + cs.len())
    }

    fn push(&mut self, e: Emit, words: usize) {
        for w in 0..words {
            self.shift_at.push(self.shifts.len());
            self.look_at.push(self.looks.len());
            self.dyn_at.push(self.dyns.len());
            for (&(_, sw, d), &mask) in e.shifts.range((w, 0, i32::MIN)..=(w, usize::MAX, i32::MAX))
            {
                let (l, r) = if d >= 0 {
                    (d as u32, 0)
                } else {
                    (0, d.unsigned_abs())
                };
                self.shifts.push((sw, l, r, mask));
            }
            for l in e.looks.iter().filter(|l| l.dst.w == w) {
                let (c0, c1) = self.conds(&l.conds);
                self.looks
                    .push((l.src.w, l.src.off, l.src.width, l.dst.off, l.tab, c0, c1));
            }
            for l in e.dyns.iter().filter(|l| l.dst.w == w) {
                let (c0, c1) = self.conds(&l.conds);
                self.dyns.push((l.src.w, l.src.off, l.dst.off, c0, c1));
            }
        }
    }
}

fn row<T: std::fmt::Debug>(xs: impl IntoIterator<Item = T>) -> String {
    xs.into_iter()
        .map(|x| format!("{x:?}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A `const` array of `items`, or of the single `zero` when there are none: the `_AT` bounds
/// never reach that entry, and the C-family lowerings have no type for an empty array
fn table_const(name: &str, ty: &str, items: Vec<String>, zero: &str) -> String {
    let items = if items.is_empty() {
        vec![zero.to_string()]
    } else {
        items
    };
    format!(
        "const {name}: [{ty}; {}] = [{}];\n",
        items.len(),
        items.join(", ")
    )
}

/// Rust source for `canon`, the least of a state and its images under `group`. Each image
/// is a few masked shifts and table lookups per word, read from tables rather than unrolled,
/// so code size does not grow with the group. Images are built a word at a time and
/// compared with the least so far as they go, so most stop after their first word
pub fn canon_src(layout: &Layout, group: &[Perm]) -> R<String> {
    let mut tables = HashMap::new();
    let mut flat = Vec::new();
    let mut t = Tables::default();
    for p in group {
        let mut e = Emit {
            p,
            shifts: BTreeMap::new(),
            looks: Vec::new(),
            dyns: Vec::new(),
            tables: &mut tables,
            flat: &mut flat,
        };
        for (n, l) in &layout.vars {
            e.mv(l, l, n)?;
        }
        t.push(e, layout.words);
    }
    t.shift_at.push(t.shifts.len());
    t.look_at.push(t.looks.len());
    t.dyn_at.push(t.dyns.len());
    let interned = !t.dyns.is_empty();

    let mut o = String::new();
    let hex = |m: u64| format!("{m:#x}");
    writeln!(
        o,
        "/// SYMMETRY: the group's elements other than the identity"
    )
    .unwrap();
    writeln!(o, "const SYM_N: usize = {};", group.len()).unwrap();
    writeln!(
        o,
        "/// Where the masked shifts building word w of element k's image start: entry k * W + w"
    )
    .unwrap();
    writeln!(
        o,
        "const SYM_SHIFT_AT: [u32; {}] = [{}];",
        t.shift_at.len(),
        row(&t.shift_at)
    )
    .unwrap();
    writeln!(o, "/// (source word, left shift, right shift, source mask)").unwrap();
    o.push_str(&table_const(
        "SYM_SHIFT",
        "(u32, u32, u32, u64)",
        t.shifts
            .iter()
            .map(|(w, l, r, m)| format!("({w}, {l}, {r}, {})", hex(*m)))
            .collect(),
        "(0, 0, 0, 0)",
    ));
    writeln!(
        o,
        "/// Where the table lookups building word w of element k's image start"
    )
    .unwrap();
    writeln!(
        o,
        "const SYM_LOOK_AT: [u32; {}] = [{}];",
        t.look_at.len(),
        row(&t.look_at)
    )
    .unwrap();
    writeln!(
        o,
        "/// (source word, source bit, width, destination bit, table offset, first condition, end)"
    )
    .unwrap();
    o.push_str(&table_const(
        "SYM_LOOK",
        "(u32, u32, u32, u32, u32, u32, u32)",
        t.looks.iter().map(|x| format!("{x:?}")).collect(),
        "(0, 0, 0, 0, 0, 0, 0)",
    ));
    writeln!(
        o,
        "/// (word, bit, width, codes): a lookup applies only when each of its fields holds one of the codes"
    )
    .unwrap();
    o.push_str(&table_const(
        "SYM_COND",
        "(u32, u32, u32, u64)",
        t.conds
            .iter()
            .map(|c| format!("({}, {}, {}, {})", c.w, c.off, c.width, hex(c.mask)))
            .collect(),
        "(0, 0, 0, 0)",
    ));
    writeln!(o, "/// Remap tables, flat").unwrap();
    o.push_str(&table_const(
        "SYM_TAB",
        "u64",
        flat.iter().map(|x| hex(*x)).collect(),
        "0",
    ));
    if interned {
        o.push_str(&dyn_src(&t, group));
    }
    let image = if interned {
        include_str!("sym_image.rs.txt")
    } else {
        ""
    };
    o.push_str(
        r#"
#[inline(always)]
fn sym_field(s: &State, w: u32, off: u32, width: u32) -> u64 {
    let m = if width >= 64 { u64::MAX } else { (1u64 << width) - 1 };
    (s[w as usize] >> off) & m
}

/// The least of `s` and its images under the other elements of the SYMMETRY group, which
/// TLC fingerprints. An image is built a word at a time and dropped at the first word above
/// the least so far. Inlined because the GPU build allows no calls in the PTX; the body is
/// a walk over the tables, so each copy stays small whatever the group's size
#[inline(always)]
pub fn canon(s: &State) -> State {
    let mut m = *s;
    let mut k = 0;
    while k < SYM_N {
        let mut t = [0u64; W];
        // whether the image's words so far equal the least's
        let mut tie = true;
        let mut w = 0;
        while w < W {
            let g = k * W + w;
            let mut x = 0u64;
            let mut i = SYM_SHIFT_AT[g] as usize;
            while i < SYM_SHIFT_AT[g + 1] as usize {
                let (sw, l, r, mask) = SYM_SHIFT[i];
                x |= ((s[sw as usize] & mask) << l) >> r;
                i += 1;
            }
            let mut i = SYM_LOOK_AT[g] as usize;
            while i < SYM_LOOK_AT[g + 1] as usize {
                let (sw, so, width, dof, tab, c0, c1) = SYM_LOOK[i];
                let mut on = true;
                let mut c = c0 as usize;
                while c < c1 as usize {
                    let (cw, co, cwidth, codes) = SYM_COND[c];
                    on &= (codes >> sym_field(s, cw, co, cwidth)) & 1 != 0;
                    c += 1;
                }
                if on {
                    x |= SYM_TAB[tab as usize + sym_field(s, sw, so, width) as usize] << dof;
                }
                i += 1;
            }
@DYN@            t[w] = x;
            if tie {
                if x > m[w] {
                    break;
                }
                tie = x == m[w];
            }
            w += 1;
        }
        // an image that stopped early is above the least; one equal to it changes nothing
        if !tie {
            m = t;
        }
        k += 1;
    }
    m
}

"#,
    );
    let dyn_loop = if interned {
        "            x |= sym_dyn(s, k, g);\n"
    } else {
        ""
    };
    Ok(o.replace("@DYN@", dyn_loop) + image)
}

/// Rust source for a content fingerprint (proto-content-fp), for a layout that holds handles
/// into the interned arena, or `None` for one that holds none, whose fingerprint stays as it
/// was. A handle counts by its value's content hash (both 64-bit halves, `gm::content_hash`),
/// not its id, so the fingerprint does not depend on which arena or nursery holds the value:
/// the words are hashed with their handle bits cleared, then each handle site's content hash,
/// 0 where the site is absent. Under SYMMETRY it hashes the least image in that same order (the
/// words outside the handles, then the handles' content hashes, word by word), which is
/// constant on each orbit whatever the handle ids are
pub fn content_fp_src(layout: &Layout, group: &[Perm]) -> R<Option<String>> {
    let id = Perm::new();
    let mut tables = HashMap::new();
    let mut flat = Vec::new();
    let mut e = Emit {
        p: &id,
        shifts: BTreeMap::new(),
        looks: Vec::new(),
        dyns: Vec::new(),
        tables: &mut tables,
        flat: &mut flat,
    };
    // the walk the images take: here its permutation is the identity, so it fails only where
    // a handle sits in a value it cannot follow, and the reason is that, not SYMMETRY (with a
    // group, `canon_src` has walked the layout already)
    for (n, l) in &layout.vars {
        e.mv(l, l, n).map_err(|_| {
            format!(
                "the handles inside {n} sit where it cannot find them (a sparse set's members, a sequence wider than a word, or a function whose domain varies inside another value)"
            )
        })?;
    }
    if e.dyns.is_empty() {
        return Ok(None);
    }
    let words = layout.words;
    let mut sites: Vec<(usize, u32, Vec<Cond>)> = e
        .dyns
        .iter()
        .map(|l| (l.dst.w, l.dst.off, l.conds.clone()))
        .collect();
    sites.sort_by_key(|s| (s.0, s.1));
    let mut t = Tables::default();
    let mut at = Vec::new();
    let mut rows = Vec::new();
    let mut keep = vec![u64::MAX; words];
    for (w, k) in keep.iter_mut().enumerate() {
        at.push(rows.len());
        for (sw, off, conds) in sites.iter().filter(|s| s.0 == w) {
            let (c0, c1) = t.conds(conds);
            rows.push(format!("({sw}, {off}, {c0}, {c1})"));
            *k &= !(0xffff_ffffu64 << off);
        }
    }
    at.push(rows.len());
    let n = rows.len();
    let mut o = String::new();
    writeln!(o, "/// Content fingerprints: the state's handle sites").unwrap();
    writeln!(o, "const CFP_N: usize = {n};").unwrap();
    writeln!(o, "/// Two 64-bit halves of a content hash per site").unwrap();
    writeln!(o, "const CFP_NH: usize = {};", 2 * n).unwrap();
    writeln!(o, "/// Where the handle sites of word w start").unwrap();
    writeln!(o, "const CFP_AT: [u32; {}] = [{}];", at.len(), row(&at)).unwrap();
    writeln!(
        o,
        "/// (word, bit, first condition, end): a site holds a handle when each condition holds"
    )
    .unwrap();
    o.push_str(&table_const(
        "CFP_SITE",
        "(u32, u32, u32, u32)",
        rows,
        "(0, 0, 0, 0)",
    ));
    writeln!(o, "/// (word, bit, width, codes)").unwrap();
    o.push_str(&table_const(
        "CFP_COND",
        "(u32, u32, u32, u64)",
        t.conds
            .iter()
            .map(|c| format!("({}, {}, {}, {:#x})", c.w, c.off, c.width, c.mask))
            .collect(),
        "(0, 0, 0, 0)",
    ));
    writeln!(o, "/// The bits of each word outside its handle sites").unwrap();
    writeln!(
        o,
        "const CFP_KEEP: [u64; {}] = [{}];",
        words,
        keep.iter()
            .map(|k| format!("{k:#x}"))
            .collect::<Vec<_>>()
            .join(", ")
    )
    .unwrap();
    o.push_str(
        r#"
#[inline(always)]
fn cfp_field(s: &State, w: u32, off: u32, width: u32) -> u64 {
    let m = if width >= 64 { u64::MAX } else { (1u64 << width) - 1 };
    (s[w as usize] >> off) & m
}

/// Both 64-bit halves of the content hash of each handle site of `t`, 0 where it is absent
#[inline(always)]
fn cfp_hashes(t: &State) -> [u64; CFP_NH] {
    let mut out = [0u64; 2 * CFP_N];
    let mut i = 0;
    while i < CFP_N {
        let (w, off, c0, c1) = CFP_SITE[i];
        let mut on = true;
        let mut c = c0 as usize;
        while c < c1 as usize {
            let (cw, co, cwidth, codes) = CFP_COND[c];
            on &= (codes >> cfp_field(t, cw, co, cwidth)) & 1 != 0;
            c += 1;
        }
        if on {
            let h = cfp_field(t, w, off, 32) as u32;
            out[2 * i] = gm::content_hash(arena(), h, 0u64);
            out[2 * i + 1] = gm::content_hash(arena(), h, 1u64);
        }
        i += 1;
    }
    out
}
"#,
    );
    if !group.is_empty() {
        o.push_str(
            r#"
/// Whether `t` (with handle hashes `th`) comes before `m` (`mh`) in content order: word by
/// word, the bits outside the handle sites, then the sites' content hashes
#[inline(always)]
fn cfp_less(t: &State, th: &[u64; CFP_NH], m: &State, mh: &[u64; CFP_NH]) -> bool {
    let mut w = 0;
    while w < W {
        let a = t[w] & CFP_KEEP[w];
        let b = m[w] & CFP_KEEP[w];
        if a != b {
            return a < b;
        }
        let mut i = 2 * CFP_AT[w] as usize;
        while i < 2 * CFP_AT[w + 1] as usize {
            if th[i] != mh[i] {
                return th[i] < mh[i];
            }
            i += 1;
        }
        w += 1;
    }
    false
}
"#,
        );
    }
    o.push_str(
        r#"
/// The content fingerprint of `s`, never 0 (0 marks an empty slot)
#[inline(always)]
pub fn fingerprint(s: &State) -> u64 {
    let mut m = *s;
    let mut mh = cfp_hashes(s);
"#,
    );
    if !group.is_empty() {
        o.push_str(
            r#"    let mut k = 0;
    while k < SYM_N {
        let t = sym_image(s, k);
        let th = cfp_hashes(&t);
        if cfp_less(&t, &th, &m, &mh) {
            m = t;
            mh = th;
        }
        k += 1;
    }
"#,
        );
    }
    o.push_str(
        r#"    let mut h = 0x243f_6a88_85a3_08d3u64;
    let mut w = 0;
    while w < W {
        h = fmix(h ^ (m[w] & CFP_KEEP[w]));
        w += 1;
    }
    let mut i = 0;
    while i < CFP_NH {
        h = fmix(h ^ mh[i]);
        i += 1;
    }
    if h == 0 { 1 } else { h }
}

"#,
    );
    Ok(Some(o))
}

/// The tables and code that permute the handles a state holds into the interned arena:
/// each group element's permutation, built in the arena once, and `sym_dyn`, the handles'
/// images in word `g` of element `k`'s image. An image the arena cannot build stops the run
fn dyn_src(t: &Tables, group: &[Perm]) -> String {
    let mut o = String::new();
    writeln!(
        o,
        "/// Where the permuted handles of word w of element k's image start"
    )
    .unwrap();
    writeln!(
        o,
        "const SYM_DYN_AT: [u32; {}] = [{}];",
        t.dyn_at.len(),
        row(&t.dyn_at)
    )
    .unwrap();
    writeln!(
        o,
        "/// (source word, source bit, destination bit, first condition, end)"
    )
    .unwrap();
    o.push_str(&table_const(
        "SYM_DYN",
        "(u32, u32, u32, u32, u32)",
        t.dyns.iter().map(|x| format!("{x:?}")).collect(),
        "(0, 0, 0, 0, 0)",
    ));
    let perms: Vec<String> = group
        .iter()
        .map(|p| {
            let pairs: Vec<String> = p.iter().map(|(a, b)| format!("({a:?}, {b:?})")).collect();
            format!("&[{}]", pairs.join(", "))
        })
        .collect();
    writeln!(
        o,
        "/// Each group element as pairs of model values\nconst SYM_PERM: [&[(&str, &str)]; {}] = [{}];",
        perms.len(),
        perms.join(", ")
    )
    .unwrap();
    o.push_str(
        r#"
/// The group's elements as permutations of the arena's model values, built once
fn sym_perms() -> &'static [::warpspec_intern::Perm] {
    static P: std::sync::OnceLock<Vec<::warpspec_intern::Perm>> = std::sync::OnceLock::new();
    P.get_or_init(|| SYM_PERM.iter().map(|p| gm::perm_named(arena(), p)).collect())
}

/// The permuted handles of word `g` of element `k`'s image of `s`
#[inline(always)]
fn sym_dyn(s: &State, k: usize, g: usize) -> u64 {
    let mut x = 0u64;
    let mut i = SYM_DYN_AT[g] as usize;
    while i < SYM_DYN_AT[g + 1] as usize {
        let (sw, so, dof, c0, c1) = SYM_DYN[i];
        let mut on = true;
        let mut c = c0 as usize;
        while c < c1 as usize {
            let (cw, co, cwidth, codes) = SYM_COND[c];
            on &= (codes >> sym_field(s, cw, co, cwidth)) & 1 != 0;
            c += 1;
        }
        if on {
            let h = sym_field(s, sw, so, 32) as u32;
            x |= (gm::permute(arena(), h, &sym_perms()[k]) as u64) << dof;
        }
        i += 1;
    }
    x
}
"#,
    );
    o
}

#[cfg(test)]
mod tests {
    use super::{canon_src, content_fp_src, generators};
    use crate::cv::CV;
    use crate::ty::{Lay, Layout, Pos, Ty};
    use std::rc::Rc;

    /// f[a] and f[b] are sparse sets of integers with different bounds, so their slot keys
    /// encode a member differently; copying keys between them would give symmetric states
    /// different images, so the permutation must be refused
    #[test]
    fn symmetry_refuses_sparse_sets_with_different_encodings() {
        let sparse = |lo, hi| {
            Rc::new(Ty::Sparse {
                elem: Box::new(Ty::int_range(lo, hi)),
                cap: Some(1),
            })
        };
        let at = |w| Pos {
            id: w,
            w,
            off: 0,
            width: 14,
        };
        let key = |name: &str, t, w| {
            (
                CV::Model(name.into()),
                Lay::Sparse(t, at(w), vec![at(w + 1)]),
            )
        };
        let layout = |tb| Layout {
            vars: vec![(
                "f".into(),
                Lay::Fun(vec![key("a", sparse(0, 9999), 0), key("b", tb, 2)]),
            )],
            words: 4,
            table: Vec::new(),
            arena_temps: None,
        };
        let group = generators(&[CV::Model("a".into()), CV::Model("b".into())]).unwrap();
        let err = canon_src(&layout(sparse(1, 10000)), &group)
            .expect_err("sparse sets of different encodings must be refused");
        assert!(
            err.contains("f[a]: its type differs from its symmetric image's"),
            "{err}"
        );
        // the same encoding at both keys copies slot by slot
        assert!(canon_src(&layout(sparse(0, 9999)), &group).is_ok());
    }

    fn dyn_at(w: usize, off: u32, width: u32) -> Pos {
        Pos {
            id: w,
            w,
            off,
            width,
        }
    }

    /// Handle sites inside values: a handle at the top of a word, one in a sequence of at most
    /// one element (present only when the length is 1: a conditional site, zero bits otherwise),
    /// and one in a record beside a boolean. Each site is a row of `CFP_SITE` with the
    /// conditions under which it holds a handle, and its bits are left out of `CFP_KEEP`
    #[test]
    fn content_fingerprints_place_nested_and_conditional_sites() {
        let seq = Ty::Seq {
            elem: Box::new(Ty::Dyn),
            cap: Some(1),
            cap_c: false,
        };
        let rec = Ty::Rec(vec![("a".into(), Ty::Bool), ("b".into(), Ty::Dyn)]);
        let layout = Layout {
            vars: vec![
                ("h".into(), Lay::Leaf(dyn_at(0, 0, 32), Ty::Dyn)),
                ("q".into(), Lay::Leaf(dyn_at(1, 0, 33), seq)),
                ("r".into(), Lay::Leaf(dyn_at(2, 0, 33), rec)),
            ],
            words: 3,
            table: Vec::new(),
            arena_temps: None,
        };
        let src = content_fp_src(&layout, &[])
            .expect("the sites are placed")
            .expect("a model with handles has content fingerprints");
        assert!(src.contains("const CFP_N: usize = 3;"), "{src}");
        assert!(
            src.contains("const CFP_AT: [u32; 4] = [0, 1, 2, 3];"),
            "{src}"
        );
        // (word, bit, first condition, end): q's element holds a handle when condition 0
        // holds, h's and r.b's always (an empty range)
        assert!(
            src.contains(
                "const CFP_SITE: [(u32, u32, u32, u32); 3] = [(0, 0, 0, 0), (1, 1, 0, 1), (2, 1, 0, 0)];"
            ),
            "{src}"
        );
        // condition 0: q's 1-bit length at bit 0 of word 1 is 1
        assert!(
            src.contains("const CFP_COND: [(u32, u32, u32, u64); 1] = [(1, 0, 1, 0x2)];"),
            "{src}"
        );
        assert!(
            src.contains(
                "const CFP_KEEP: [u64; 3] = [0xffffffff00000000, 0xfffffffe00000001, 0xfffffffe00000001];"
            ),
            "{src}"
        );
        // without SYMMETRY there are no images to order
        assert!(!src.contains("fn cfp_less"), "{src}");

        // a handle in a sparse set's members is one the walk cannot find, and the reason
        // says so, not SYMMETRY, which the model may not have
        let sparse = Rc::new(Ty::Sparse {
            elem: Box::new(Ty::Dyn),
            cap: Some(2),
        });
        let hidden = Layout {
            vars: vec![(
                "s".into(),
                Lay::Sparse(
                    sparse,
                    dyn_at(0, 0, 2),
                    vec![dyn_at(1, 0, 32), dyn_at(2, 0, 32)],
                ),
            )],
            words: 3,
            table: Vec::new(),
            arena_temps: None,
        };
        let why = content_fp_src(&hidden, &[]).expect_err("a handle the walk cannot find");
        assert!(
            why.starts_with("the handles inside s sit where it cannot find them")
                && !why.contains("SYMMETRY"),
            "{why}"
        );

        // a model without handles keeps its fingerprint
        let plain = Layout {
            vars: vec![("x".into(), Lay::Leaf(dyn_at(0, 0, 1), Ty::Bool))],
            words: 1,
            table: Vec::new(),
            arena_temps: None,
        };
        assert!(content_fp_src(&plain, &[]).unwrap().is_none());
    }
}

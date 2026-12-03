//! Functions whose domain is known only at run time (`V::Map`, `Ty::Map`)
//!
//! A map is a function over a finite universe of keys whose domain is a runtime bitset over
//! that universe, with one value per key. A value means nothing where its key's bit is clear,
//! so every operation reads a value only under its bit, and packing writes zero bits there,
//! which keeps equal maps equal as words

use super::{Bind, Cx, Env, Gen, Kind, V, bind, bv, graph, mask};
use crate::cv::{CV, R, Sym, Univ, eval_error};
use crate::ty::{Lay, Ty};
use std::collections::BTreeMap;
use std::rc::Rc;
use tla_mc::ast::{Ast, PathEl};

/// A map's domain words: each word's code and the bits it may set
pub type DomWords = Vec<(String, u64)>;

/// A map's domain words and its values, one per key
pub type MapParts = (DomWords, Vec<V>);

/// What a value whose key is never in the domain holds; operations never read it
fn absent() -> V {
    V::C(CV::Bool(false))
}

/// The may-mask bit of key index `i`
fn may(dom: &[(String, u64)], i: usize) -> bool {
    dom[i / 64].1 >> (i % 64) & 1 == 1
}

/// The words of a constant domain over `keys`
fn const_words(keys: &Univ, present: impl IntoIterator<Item = usize>) -> Vec<(String, u64)> {
    let mut ws = vec![0u64; keys.words()];
    for i in present {
        ws[i / 64] |= 1 << (i % 64);
    }
    ws.into_iter().map(|w| (format!("{w:#x}u64"), w)).collect()
}

/// The sorted union of two key lists
fn union(a: Vec<CV>, b: Vec<CV>) -> Rc<Univ> {
    let CV::Set(list) = CV::set(a.into_iter().chain(b).collect()) else {
        unreachable!()
    };
    Rc::new(Univ::new(list))
}

impl<'a> Gen<'a> {
    /// Whether key `i` is in the domain, as a boolean
    pub(super) fn dom_bit(&self, cx: &mut Cx, dom: &[(String, u64)], i: usize) -> V {
        let (code, m) = &dom[i / 64];
        if m >> (i % 64) & 1 == 0 {
            return V::C(CV::Bool(false));
        }
        if let Some(w) = code
            .strip_suffix("u64")
            .and_then(|h| u64::from_str_radix(h.trim_start_matches("0x"), 16).ok())
            .filter(|_| code.starts_with("0x"))
        {
            return V::C(CV::Bool(w >> (i % 64) & 1 == 1));
        }
        self.bit(cx, code, (i % 64) as u32)
    }

    /// Every key a function-like value may have in its domain, when it is one
    fn keys_of(&self, v: &V) -> Option<Vec<CV>> {
        Some(match v {
            V::Map { keys, .. } => keys.list.clone(),
            V::Seq(t, _) => {
                let Ty::Seq { cap, .. } = &**t else {
                    unreachable!()
                };
                (1..=cap.unwrap_or(0) as i64).map(CV::Int).collect()
            }
            V::E(u, _) => {
                let mut all = Vec::new();
                for x in &u.list {
                    all.extend(x.graph()?.into_iter().map(|(k, _)| k));
                }
                all
            }
            _ => graph(v)?.into_iter().map(|(k, _)| k).collect(),
        })
    }

    /// A universe holding every key of two function-like values, one of them a map; None when
    /// either is no function
    pub(super) fn map_keys(&self, a: &V, b: &V) -> Option<Rc<Univ>> {
        match (a, b) {
            (V::Map { keys: k, .. }, V::Map { keys: j, .. }) if k == j => Some(k.clone()),
            _ => Some(union(self.keys_of(a)?, self.keys_of(b)?)),
        }
    }

    /// A function-like value as a map over `keys`: its domain's words and a value per key.
    /// A key it may hold outside `keys` cannot be packed, which is checked, and requests
    /// that an inferred universe widen. None when the value is no function
    pub(super) fn as_map(&self, cx: &mut Cx, v: &V, keys: &Rc<Univ>) -> R<Option<MapParts>> {
        Ok(Some(match v {
            V::Map {
                keys: k2,
                dom,
                vals,
            } => {
                if k2 == keys {
                    (dom.clone(), vals.clone())
                } else {
                    let ws = self.to_mask(cx, &V::Set(k2.clone(), dom.clone()), keys)?;
                    let vs = keys
                        .list
                        .iter()
                        .map(|k| k2.idx.get(k).map_or_else(absent, |&i| vals[i].clone()))
                        .collect();
                    (ws, vs)
                }
            }
            V::Seq(t, c) => {
                let Ty::Seq { cap, .. } = &**t else {
                    unreachable!()
                };
                let len = self.seq_len(cx, t, c);
                let mut bits = vec![V::C(CV::Bool(false)); keys.len()];
                let mut vs = vec![absent(); keys.len()];
                for k in 1..=cap.unwrap_or(0) as i64 {
                    let inside = self.arith(cx, "<=", V::C(CV::Int(k)), len.clone())?;
                    match keys.idx.get(&CV::Int(k)) {
                        Some(&i) => {
                            bits[i] = inside;
                            vs[i] = self.seq_at(cx, t, c, &V::C(CV::Int(k)))?;
                        }
                        None => {
                            crate::stage::want(keys, &CV::Int(k));
                            let ok = self.not(cx, inside)?;
                            if !matches!(ok, V::C(CV::Bool(true))) {
                                self.check(cx, bv(&ok)?, Kind::Overflow);
                            }
                        }
                    }
                }
                let V::Set(_, ws) = self.bits_to_set(cx, keys.clone(), bits)? else {
                    unreachable!()
                };
                (ws, vs)
            }
            V::E(u, c) => {
                // one of several constant functions: each one's map, chosen by which it is
                let mut acc: Option<V> = None;
                for (i, x) in u.list.iter().enumerate().rev() {
                    let hit = V::B(self.t(cx, "bool", format!("{c} == {i}")));
                    let Some((d, vs)) = self.as_map(cx, &V::C(x.clone()), keys)? else {
                        // a member that is no function is never a function's value
                        return Ok(None);
                    };
                    let m = V::Map {
                        keys: keys.clone(),
                        dom: d,
                        vals: vs,
                    };
                    acc = Some(match acc {
                        None => m,
                        Some(rest) => self.map_select(cx, &hit, m, rest)?,
                    });
                }
                match acc {
                    Some(V::Map { dom, vals, .. }) => (dom, vals),
                    _ => return Ok(None),
                }
            }
            _ => {
                let Some(g) = graph(v) else {
                    return Ok(None);
                };
                let mut present = Vec::new();
                let mut vs = vec![absent(); keys.len()];
                for (k, x) in g {
                    match keys.idx.get(&k) {
                        Some(&i) => {
                            present.push(i);
                            vs[i] = x;
                        }
                        None => {
                            crate::stage::want(keys, &k);
                            self.check(cx, "false".into(), Kind::Overflow);
                        }
                    }
                }
                (const_words(keys, present), vs)
            }
        }))
    }

    /// Whether two function-like values, one of them a map, are equal: the same domain, and
    /// the same value at each key in it
    pub(super) fn map_eq(&self, cx: &mut Cx, a: &V, b: &V) -> R<V> {
        let Some(keys) = self.map_keys(a, b) else {
            self.not_fn_error(cx, a, b);
            return Ok(V::C(CV::Bool(false)));
        };
        let (Some((da, va)), Some((db, vb))) =
            (self.as_map(cx, a, &keys)?, self.as_map(cx, b, &keys)?)
        else {
            self.not_fn_error(cx, a, b);
            return Ok(V::C(CV::Bool(false)));
        };
        let mut acc = self.masks_eq(cx, &da, &db)?;
        for i in 0..keys.len() {
            if matches!(acc, V::C(CV::Bool(false))) {
                break;
            }
            // a key only one side may hold is settled by the domains
            if !may(&da, i) || !may(&db, i) {
                continue;
            }
            // TLC compares values in key order only once the domains match, stopping at the
            // first that differs, so an error comparing this pair is raised only then
            let bit = self.dom_bit(cx, &da, i);
            let reached = self.and(cx, acc.clone(), bit)?;
            let same = match &reached {
                V::C(CV::Bool(true)) => self.eq(cx, &va[i], &vb[i])?,
                r => {
                    let cs = bv(r)?;
                    Self::under(cx, &cs, true, |cx| self.eq(cx, &va[i], &vb[i]))?
                }
            };
            if matches!(same, V::C(CV::Bool(true))) {
                continue;
            }
            let bit = self.dom_bit(cx, &da, i);
            let out = self.not(cx, bit)?;
            let ok = self.or(cx, out, same)?;
            acc = self.and(cx, acc, ok)?;
        }
        Ok(acc)
    }

    /// TLC's error comparing a function with a value that is no function, such as an integer
    /// or a set; a model value is only unequal to it
    fn not_fn_error(&self, cx: &mut Cx, a: &V, b: &V) {
        let no_fn = |v: &V| match v {
            V::C(c) => !matches!(c, CV::Model(_) | CV::Tup(_) | CV::Rec(_) | CV::Fun(_)),
            V::I(_) | V::B(_) | V::Set(..) | V::Elems(_) | V::X(_) => true,
            _ => false,
        };
        if no_fn(a) || no_fn(b) {
            self.check(cx, "false".into(), Kind::Error);
        }
    }

    /// IF c THEN a ELSE b for function-like values, one of them a map
    pub(super) fn map_select(&self, cx: &mut Cx, c: &V, a: V, b: V) -> R<V> {
        let cs = bv(c)?;
        let keys = self
            .map_keys(&a, &b)
            .ok_or_else(|| format!("cannot select between {a:?} and {b:?}"))?;
        let pa = Self::under(cx, &cs, true, |cx| self.as_map(cx, &a, &keys))?;
        let pb = Self::under(cx, &cs, false, |cx| self.as_map(cx, &b, &keys))?;
        let (Some((da, va)), Some((db, vb))) = (pa, pb) else {
            return Err(format!("cannot select between {a:?} and {b:?}"));
        };
        let mut dom = Vec::new();
        for ((p, m), (q, n)) in da.iter().zip(&db) {
            dom.push(if m | n == 0 {
                ("0x0u64".to_string(), 0)
            } else {
                (
                    self.t(cx, "u64", format!("if {cs} {{ {p} }} else {{ {q} }}")),
                    m | n,
                )
            });
        }
        let mut vals = Vec::new();
        for (i, (x, y)) in va.into_iter().zip(vb).enumerate() {
            vals.push(match (may(&da, i), may(&db, i)) {
                (true, true) => self.select(cx, c, x, y)?,
                (true, false) => x,
                (false, true) => y,
                (false, false) => absent(),
            });
        }
        Ok(V::Map { keys, dom, vals })
    }

    /// f[k] for a map: a key outside the domain is TLC's error
    pub(super) fn map_apply(
        &self,
        cx: &mut Cx,
        keys: &Rc<Univ>,
        dom: &[(String, u64)],
        vals: &[V],
        k: &V,
    ) -> R<V> {
        if let V::C(kc) = k {
            let Some(&i) = keys.idx.get(kc) else {
                return Err(eval_error(format!("{kc} outside the domain")));
            };
            match self.dom_bit(cx, dom, i) {
                V::C(CV::Bool(false)) => {
                    return Err(eval_error(format!("{kc} outside the domain")));
                }
                V::C(CV::Bool(true)) => {}
                b => self.check(cx, bv(&b)?, Kind::Error),
            }
            return Ok(vals[i].clone());
        }
        let inside = self.mem(cx, k, &V::Set(keys.clone(), dom.to_vec()))?;
        match &inside {
            V::C(CV::Bool(false)) => return Err(eval_error(format!("{k:?} outside the domain"))),
            V::C(CV::Bool(true)) => {}
            b => self.check(cx, bv(b)?, Kind::Error),
        }
        let mut acc: Option<V> = None;
        for i in (0..keys.len()).rev() {
            if !may(dom, i) {
                continue;
            }
            let hit = self.eq(cx, k, &V::C(keys.list[i].clone()))?;
            if matches!(hit, V::C(CV::Bool(false))) {
                continue;
            }
            acc = Some(match acc {
                None => vals[i].clone(),
                Some(rest) => self.select(cx, &hit, vals[i].clone(), rest)?,
            });
        }
        acc.ok_or_else(|| eval_error(format!("{k:?} outside the domain")))
    }

    /// [f EXCEPT ![k]... = e] for a map: each key `k` may be is rewritten under the test that
    /// it is `k` and in the domain; a key outside the domain leaves f as it is, and TLC then
    /// does not evaluate e
    #[allow(clippy::too_many_arguments)]
    pub(super) fn map_except(
        &self,
        cx: &mut Cx,
        env: &Env<'a>,
        keys: Rc<Univ>,
        dom: Vec<(String, u64)>,
        mut vals: Vec<V>,
        key: &V,
        rest: &'a [PathEl],
        e: &'a Ast,
    ) -> R<V> {
        for i in 0..keys.len() {
            if !may(&dom, i) {
                continue;
            }
            let hit = self.eq(cx, key, &V::C(keys.list[i].clone()))?;
            if matches!(hit, V::C(CV::Bool(false))) {
                continue;
            }
            let bit = self.dom_bit(cx, &dom, i);
            let hit = self.and(cx, hit, bit)?;
            let old = vals[i].clone();
            vals[i] = match &hit {
                V::C(CV::Bool(false)) => old,
                V::C(CV::Bool(true)) => self.except(cx, env, old, rest, e)?,
                _ => {
                    let cs = bv(&hit)?;
                    let upd = Self::under(cx, &cs, true, |cx| {
                        self.except(cx, env, old.clone(), rest, e)
                    })?;
                    self.select(cx, &hit, upd, old)?
                }
            };
        }
        Ok(V::Map { keys, dom, vals })
    }

    /// `[x \in S |-> e]` over a domain known only at run time: each key S may hold, in it when
    /// its membership test holds, with e evaluated under that test. A key whose e TLC could not
    /// evaluate is TLC's error when it is a member, and is left out
    pub(super) fn map_cons(
        &self,
        cx: &mut Cx,
        picked: Vec<(CV, V, Env<'a>)>,
        body: &'a Ast,
    ) -> R<V> {
        let mut by_key: BTreeMap<CV, (V, V)> = BTreeMap::new();
        for (k, g, e2) in picked {
            if matches!(g, V::C(CV::Bool(false))) {
                continue;
            }
            if let Some(v) = self.member_ev(cx, &e2, &g, body)? {
                by_key.insert(k, (g, v));
            }
        }
        if by_key
            .values()
            .all(|(g, _)| matches!(g, V::C(CV::Bool(true))))
        {
            return Ok(super::regraph(
                &V::Fun(vec![]),
                by_key.into_iter().map(|(k, (_, v))| (k, v)).collect(),
            ));
        }
        let keys = Rc::new(Univ::new(by_key.keys().cloned().collect()));
        let (bits, vals): (Vec<V>, Vec<V>) = by_key.into_values().unzip();
        let V::Set(_, dom) = self.bits_to_set(cx, keys.clone(), bits)? else {
            unreachable!()
        };
        Ok(V::Map { keys, dom, vals })
    }

    /// A map's membership in a listed set of functions: per domain the listed functions have,
    /// the map's domain is that one and its values are one of theirs, each key tested on its
    /// own where those functions are every combination of their values
    pub(super) fn map_in_listed(
        &self,
        cx: &mut Cx,
        keys: &Rc<Univ>,
        dom: &[(String, u64)],
        vals: &[V],
        xs: Vec<CV>,
    ) -> R<V> {
        /// The most value tests a domain whose functions are no product unrolls into
        const MAX_ROWS: usize = 1 << 14;
        let mut groups: BTreeMap<Vec<CV>, Vec<Vec<CV>>> = BTreeMap::new();
        for x in xs {
            if let Some(g) = x.graph() {
                let (ks, vs): (Vec<CV>, Vec<CV>) = g.into_iter().unzip();
                groups.entry(ks).or_default().push(vs);
            }
        }
        let mut acc = V::C(CV::Bool(false));
        for (ks, rows) in groups {
            let Some(ix) = ks
                .iter()
                .map(|k| keys.idx.get(k).copied())
                .collect::<Option<Vec<usize>>>()
            else {
                continue;
            };
            let same = self.masks_eq(cx, dom, &const_words(keys, ix.iter().copied()))?;
            if matches!(same, V::C(CV::Bool(false))) {
                continue;
            }
            let cols: Vec<Vec<CV>> = (0..ks.len())
                .map(|j| {
                    let CV::Set(c) = CV::set(rows.iter().map(|r| r[j].clone()).collect()) else {
                        unreachable!()
                    };
                    c
                })
                .collect();
            let full = cols
                .iter()
                .try_fold(1usize, |a, c| a.checked_mul(c.len()))
                .is_some_and(|n| n == rows.len());
            let ok = if full {
                let mut ok = V::C(CV::Bool(true));
                for (j, &i) in ix.iter().enumerate() {
                    let inside = self.mem(cx, &vals[i], &V::C(CV::Set(cols[j].clone())))?;
                    ok = self.and(cx, ok, inside)?;
                }
                ok
            } else {
                if rows.len() * ks.len().max(1) > MAX_ROWS {
                    return Err(format!(
                        "membership of a function whose domain varies in a listed set of {} functions on one domain",
                        rows.len()
                    ));
                }
                let mut any = V::C(CV::Bool(false));
                for r in rows {
                    let mut all = V::C(CV::Bool(true));
                    for (j, &i) in ix.iter().enumerate() {
                        let e = self.eq(cx, &vals[i], &V::C(r[j].clone()))?;
                        all = self.and(cx, all, e)?;
                    }
                    any = self.or(cx, any, all)?;
                }
                any
            };
            let hit = self.and(cx, same, ok)?;
            acc = self.or(cx, acc, hit)?;
        }
        Ok(acc)
    }

    /// A map's membership in a function set whose domain is `d` and whose values lie in the
    /// set for each key `vals_in` gives
    fn map_in_fns(
        &self,
        cx: &mut Cx,
        keys: &Rc<Univ>,
        dom: &[(String, u64)],
        vals: &[V],
        d: &V,
        vals_in: impl Fn(&CV) -> Option<V>,
    ) -> R<V> {
        let same = self.eq(cx, &V::Set(keys.clone(), dom.to_vec()), d)?;
        let mut acc = same;
        for i in 0..keys.len() {
            if matches!(acc, V::C(CV::Bool(false))) {
                break;
            }
            // a key outside the set's domain makes the domains differ, which `same` settles
            let (true, Some(s)) = (may(dom, i), vals_in(&keys.list[i])) else {
                continue;
            };
            let inside = self.mem(cx, &vals[i], &s)?;
            let bit = self.dom_bit(cx, dom, i);
            let out = self.not(cx, bit)?;
            let ok = self.or(cx, out, inside)?;
            acc = self.and(cx, acc, ok)?;
        }
        Ok(acc)
    }

    /// A map's membership in a described constant set: `[D -> C]`, `S1 \X ... \X Sn`,
    /// `[f1 : S1, ...]` and `Seq(S)` test its domain and values; it is in no other
    pub(super) fn map_in_sym(&self, cx: &mut Cx, x: &V, sym: &Sym) -> R<V> {
        let V::Map { keys, dom, vals } = x else {
            unreachable!()
        };
        let set = |c: &CV| V::C(c.clone());
        Ok(match sym {
            Sym::FuncSet(d, c) => {
                self.map_in_fns(cx, keys, dom, vals, &V::C(d.clone()), |_| Some(set(c)))?
            }
            Sym::Product(ss) => {
                let d = CV::set((1..=ss.len() as i64).map(CV::Int).collect());
                self.map_in_fns(cx, keys, dom, vals, &V::C(d), |k| {
                    product_part(ss, k).map(set)
                })?
            }
            Sym::RecSet(fs) => {
                self.record_check(cx, keys, dom)?;
                let d = CV::set(fs.iter().map(|(n, _)| CV::Str(n.clone())).collect());
                self.map_in_fns(cx, keys, dom, vals, &V::C(d), |k| {
                    record_part(fs, k).map(set)
                })?
            }
            Sym::Seq(e) => {
                // a sequence's domain is 1..n for some n: one of the prefixes of the keys
                // 1, 2, ... the universe holds
                let mut prefix = Vec::new();
                let mut any = self.masks_eq(cx, dom, &const_words(keys, []))?;
                while let Some(&i) = keys.idx.get(&CV::Int(prefix.len() as i64 + 1)) {
                    prefix.push(i);
                    let hit = self.masks_eq(cx, dom, &const_words(keys, prefix.iter().copied()))?;
                    any = self.or(cx, any, hit)?;
                }
                // TLC stops on a function that is no sequence rather than finding it outside
                if !matches!(any, V::C(CV::Bool(true))) {
                    self.check(cx, bv(&any)?, Kind::Error);
                }
                let mut acc = any;
                for &i in &prefix {
                    if matches!(acc, V::C(CV::Bool(false))) {
                        break;
                    }
                    let inside = self.mem(cx, &vals[i], &set(e))?;
                    let bit = self.dom_bit(cx, dom, i);
                    let out = self.not(cx, bit)?;
                    let ok = self.or(cx, out, inside)?;
                    acc = self.and(cx, acc, ok)?;
                }
                acc
            }
            Sym::Cup(ss) => {
                let mut acc = V::C(CV::Bool(false));
                for s in ss {
                    let inside = self.mem(cx, x, &V::C(s.clone()))?;
                    acc = self.or(cx, acc, inside)?;
                }
                acc
            }
            Sym::Diff(a, b) => {
                let inside = self.mem(cx, x, &V::C(a.clone()))?;
                let out = self.mem(cx, x, &V::C(b.clone()))?;
                let out = self.not(cx, out)?;
                self.and(cx, inside, out)?
            }
            // TLC stops on a function tested against a set of numbers, strings or sets
            Sym::Nat | Sym::Int | Sym::Str | Sym::Subset(_) => {
                self.check(cx, "false".into(), Kind::Error);
                V::C(CV::Bool(false))
            }
        })
    }

    /// A map's membership in a described runtime set
    pub(super) fn map_in_x(&self, cx: &mut Cx, x: &V, sx: &super::SetX) -> R<V> {
        use super::SetX;
        let V::Map { keys, dom, vals } = x else {
            unreachable!()
        };
        Ok(match sx {
            SetX::FuncSet(d, c) => self.map_in_fns(cx, keys, dom, vals, d, |_| Some(c.clone()))?,
            SetX::Product(ss) => {
                let d = CV::set((1..=ss.len() as i64).map(CV::Int).collect());
                self.map_in_fns(cx, keys, dom, vals, &V::C(d), |k| {
                    product_part(ss, k).cloned()
                })?
            }
            SetX::RecSet(fs) => {
                self.record_check(cx, keys, dom)?;
                let d = CV::set(fs.iter().map(|(n, _)| CV::Str(n.clone())).collect());
                self.map_in_fns(cx, keys, dom, vals, &V::C(d), |k| {
                    record_part(fs, k).cloned()
                })?
            }
            SetX::Subset(_) => {
                self.check(cx, "false".into(), Kind::Error);
                V::C(CV::Bool(false))
            }
            SetX::Guarded(_) => return self.mem_guarded(cx, x, sx),
        })
    }

    /// TLC's error testing a function that is no record against a record set: one whose
    /// domain holds a key that is no string
    fn record_check(&self, cx: &mut Cx, keys: &Univ, dom: &[(String, u64)]) -> R<()> {
        let mut ok = V::C(CV::Bool(true));
        for (i, k) in keys.list.iter().enumerate() {
            if matches!(k, CV::Str(_)) || !may(dom, i) {
                continue;
            }
            let bit = self.dom_bit(cx, dom, i);
            let out = self.not(cx, bit)?;
            ok = self.and(cx, ok, out)?;
        }
        if !matches!(ok, V::C(CV::Bool(true))) {
            self.check(cx, bv(&ok)?, Kind::Error);
        }
        Ok(())
    }

    // ---- packing --------------------------------------------------------------------

    /// A map packed in one word: the domain's bits, then each key's value
    pub(super) fn decode_map(&self, cx: &mut Cx, keys: &Rc<Univ>, val: &Ty, raw: &str) -> R<V> {
        let n = keys.len() as u32;
        let vw = val.width()?;
        let dom = vec![(
            self.t(cx, "u64", format!("{raw} & {:#x}", mask(n))),
            mask(n),
        )];
        let mut vals = Vec::new();
        for i in 0..n {
            let sub = if vw == 0 {
                "0u64".to_string()
            } else {
                self.t(
                    cx,
                    "u64",
                    format!("({raw} >> {}) & {:#x}", n + vw * i, mask(vw)),
                )
            };
            vals.push(self.decode(cx, val, &sub)?);
        }
        Ok(V::Map {
            keys: keys.clone(),
            dom,
            vals,
        })
    }

    /// The bits of a map value in a map type's universe: its domain, and each value present,
    /// zero where it is absent
    fn map_codes(
        &self,
        cx: &mut Cx,
        keys: &Rc<Univ>,
        val: &Ty,
        v: &V,
    ) -> R<(DomWords, Vec<Option<String>>)> {
        let Some((dom, vals)) = self.as_map(cx, v, keys)? else {
            return Err(format!("expected a function, got {v:?}"));
        };
        let mut codes = Vec::new();
        for (i, x) in vals.iter().enumerate() {
            codes.push(match self.dom_bit(cx, &dom, i) {
                V::C(CV::Bool(false)) => None,
                V::C(CV::Bool(true)) => Some(self.encode(cx, val, x)?),
                b => {
                    let cs = bv(&b)?;
                    let e = Self::under(cx, &cs, true, |cx| self.encode(cx, val, x))?;
                    Some(format!("(if {cs} {{ {e} }} else {{ 0u64 }})"))
                }
            });
        }
        Ok((dom, codes))
    }

    pub(super) fn encode_map(&self, cx: &mut Cx, keys: &Rc<Univ>, val: &Ty, v: &V) -> R<String> {
        let n = keys.len() as u32;
        let vw = val.width()?;
        let (dom, codes) = self.map_codes(cx, keys, val, v)?;
        let mut parts = vec![dom[0].0.clone()];
        for (i, c) in codes.into_iter().enumerate() {
            if let Some(c) = c
                && vw > 0
            {
                parts.push(format!("({c} << {})", n + vw * i as u32));
            }
        }
        Ok(format!("({})", parts.join(" | ")))
    }

    pub(super) fn encode_map_const(&self, keys: &Univ, val: &Ty, v: &CV) -> R<u128> {
        let n = keys.len() as u32;
        let vw = val.width()?;
        // a map inside another value packs whole, so it must fit the widest packed value
        if n + vw * n > 128 {
            return Err(format!(
                "a function on {n} keys of {vw}-bit values packed inside another value takes over 128 bits"
            ));
        }
        let g = v
            .graph()
            .ok_or_else(|| format!("initial value {v} is no function"))?;
        let mut m = 0u128;
        for (k, x) in g {
            let i = *keys
                .idx
                .get(&k)
                .ok_or_else(|| format!("initial value {v} has {k} outside its keys"))?;
            m |= 1 << i;
            // a zero-bit value still has to be the one value its type holds, and may sit at
            // bit 128, past where a shift is defined
            let bits = self.encode_const(val, &x)?;
            if vw > 0 {
                m |= bits << (n + vw * i as u32);
            }
        }
        Ok(m)
    }

    pub(super) fn pack_map_const(&self, lay: &Lay, v: &CV, words: &mut [u64]) -> R<()> {
        let Lay::Map {
            keys,
            dom,
            vals,
            val,
        } = lay
        else {
            unreachable!()
        };
        let g = v
            .graph()
            .ok_or_else(|| format!("initial value {v} is no function"))?;
        for (k, x) in g {
            let i = *keys
                .idx
                .get(&k)
                .ok_or_else(|| format!("initial value {v} has {k} outside its keys"))?;
            let p = dom[i / 64];
            words[p.w] |= 1 << (p.off + (i % 64) as u32);
            // a zero-bit value still has to be the one value its type holds
            let bits = self.encode_const(val, &x)?;
            let p = vals[i];
            if p.width > 0 {
                // each value is one leaf, so it fits a word
                let bits = u64::try_from(bits)
                    .map_err(|_| format!("initial value {x} is wider than a word"))?;
                words[p.w] |= bits << p.off;
            }
        }
        Ok(())
    }

    pub(super) fn read_map(&self, cx: &mut Cx, src: &'static str, lay: &Lay) -> R<V> {
        let Lay::Map {
            keys,
            dom,
            vals,
            val,
        } = lay
        else {
            unreachable!()
        };
        let mut ws = Vec::new();
        for p in dom {
            let c = self.t(
                cx,
                "u64",
                format!("({src}[{}] >> {}) & {:#x}", p.w, p.off, mask(p.width)),
            );
            self.reads.borrow_mut().insert(c.clone(), (src, p.id));
            ws.push((c, mask(p.width)));
        }
        let mut vs = Vec::new();
        for p in vals {
            if p.width == 0 {
                vs.push(self.decode(cx, val, "0u64")?);
                continue;
            }
            let raw = self.t(
                cx,
                "u64",
                format!("({src}[{}] >> {}) & {:#x}", p.w, p.off, mask(p.width)),
            );
            let v = self.decode(cx, val, &raw)?;
            if let V::I(c) | V::B(c) | V::E(_, c) | V::Seq(_, c) = &v {
                self.reads.borrow_mut().insert(c.clone(), (src, p.id));
            }
            vs.push(v);
        }
        Ok(V::Map {
            keys: keys.clone(),
            dom: ws,
            vals: vs,
        })
    }

    pub(super) fn write_map(
        &self,
        cx: &mut Cx,
        lay: &Lay,
        v: &V,
        out: &mut Vec<(usize, u32, u32, String)>,
    ) -> R<()> {
        let Lay::Map {
            keys,
            dom,
            vals,
            val,
        } = lay
        else {
            unreachable!()
        };
        let Some((ws, vs)) = self.as_map(cx, v, keys)? else {
            return Err(format!("expected a function, got {v:?}"));
        };
        let mut dom_same = true;
        for ((code, _), p) in ws.iter().zip(dom) {
            if !self.is_read(code, p.id) {
                dom_same = false;
                out.push((p.w, p.off, p.width, code.clone()));
            }
        }
        for (i, (x, p)) in vs.iter().zip(vals).enumerate() {
            // a value read from this leaf under an unchanged domain is still in place
            if dom_same
                && let V::I(c) | V::B(c) | V::E(_, c) | V::Seq(_, c) = x
                && self.is_read(c, p.id)
            {
                continue;
            }
            let code = match self.dom_bit(cx, &ws, i) {
                V::C(CV::Bool(false)) => "0u64".to_string(),
                V::C(CV::Bool(true)) => self.encode(cx, val, x)?,
                b => {
                    let cs = bv(&b)?;
                    let e = Self::under(cx, &cs, true, |cx| self.encode(cx, val, x))?;
                    format!("(if {cs} {{ {e} }} else {{ 0u64 }})")
                }
            };
            // a zero-bit value is encoded only for the checks that it is the one value
            // its type holds
            if p.width > 0 {
                out.push((p.w, p.off, p.width, code));
            }
        }
        Ok(())
    }

    // ---- sets of runtime values -------------------------------------------------------

    /// x \in a set of guarded runtime members: some present member equals x
    pub(super) fn mem_guarded(&self, cx: &mut Cx, x: &V, sx: &super::SetX) -> R<V> {
        let super::SetX::Guarded(ms) = sx else {
            unreachable!()
        };
        let mut hits = Vec::new();
        for (m, g) in ms {
            let e = self.eq(cx, x, m)?;
            hits.push(self.and(cx, g.clone(), e)?);
        }
        self.any(cx, hits)
    }

    /// Binds `name` to each member of a set of guarded runtime members, with its guard
    pub(super) fn guarded_bindings(
        &self,
        env: &Env<'a>,
        name: &str,
        ms: &[(V, V)],
    ) -> Vec<(Env<'a>, V)> {
        ms.iter()
            .map(|(m, g)| (bind(env, name, Bind::Val(m.clone())), g.clone()))
            .collect()
    }
}

impl<'a> Gen<'a> {
    /// A map as a record (`rec`) or function on the fixed domain `ks`, for storing where the
    /// type fixes the domain; a map whose domain is another one cannot be encoded there, which
    /// is checked. None when its domain is never `ks`
    pub(super) fn map_fixed(&self, cx: &mut Cx, ks: &[CV], rec: bool, v: &V) -> R<Option<V>> {
        let V::Map { keys, dom, vals } = v else {
            unreachable!()
        };
        let same = match ks
            .iter()
            .map(|k| keys.idx.get(k).copied())
            .collect::<Option<Vec<usize>>>()
        {
            Some(ix) => (
                self.masks_eq(cx, dom, &const_words(keys, ix.iter().copied()))?,
                ix,
            ),
            None => (V::C(CV::Bool(false)), vec![]),
        };
        let ix = match same {
            (V::C(CV::Bool(true)), ix) => ix,
            (V::C(CV::Bool(false)), _) => {
                self.check(cx, "false".into(), Kind::Overflow);
                return Ok(None);
            }
            (b, ix) => {
                self.check(cx, bv(&b)?, Kind::Overflow);
                ix
            }
        };
        let kv = ks.iter().cloned().zip(ix.iter().map(|&i| vals[i].clone()));
        Ok(Some(if rec {
            V::Rec(
                kv.map(|(k, x)| match k {
                    CV::Str(n) => (n, x),
                    _ => unreachable!(),
                })
                .collect(),
            )
        } else {
            V::Fun(kv.collect())
        }))
    }
}

/// Whether a value is a map or an aggregate holding one
pub(super) fn holds_map(v: &V) -> bool {
    match v {
        V::Map { .. } => true,
        V::Rec(fs) => fs.iter().any(|(_, x)| holds_map(x)),
        V::Fun(kv) => kv.iter().any(|(_, x)| holds_map(x)),
        V::Tup(xs) => xs.iter().any(holds_map),
        _ => false,
    }
}

impl<'a> Gen<'a> {
    /// The key a function constructor's bounds name in `env`: the bound value, or the tuple of
    /// them for several names
    pub(super) fn bound_key(&self, env: &Env<'a>, bounds: &[tla_mc::ast::Bound]) -> CV {
        let val = |n: &String| match super::lookup(env, n) {
            Some(Bind::Val(V::C(x))) => x.clone(),
            _ => unreachable!(),
        };
        // a tuple bound `<<x, y>> \in S` names one component, the tuple it binds
        let mut key = Vec::new();
        for b in bounds {
            if b.tuple {
                key.push(CV::Tup(b.names.iter().map(val).collect()));
            } else {
                key.extend(b.names.iter().map(val));
            }
        }
        if key.len() == 1 {
            key.pop().unwrap()
        } else {
            CV::Tup(key)
        }
    }
}

/// The component of a product `ss` at key `k`, if `k` is one of its indices 1..n
fn product_part<'s, T>(ss: &'s [T], k: &CV) -> Option<&'s T> {
    match k {
        CV::Int(i) if *i >= 1 => ss.get(*i as usize - 1),
        _ => None,
    }
}

/// The set of a record set's field `k`, if `k` names one of its fields
fn record_part<'s, T>(fs: &'s [(String, T)], k: &CV) -> Option<&'s T> {
    match k {
        CV::Str(n) => fs.iter().find(|(m, _)| m == n).map(|(_, s)| s),
        _ => None,
    }
}

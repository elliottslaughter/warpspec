//! The intern arena: canonical construction, resolution and content hashes

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::error::{Rt, RtError};
use crate::nursery;
use crate::table::{Entry, Full, Table};
use crate::value::{ArenaVal, DynVal, Handle, Key, ModelId, StrId};

/// How an arena's value table is sharded
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArenaConfig {
    /// `2^shard_bits` shards, at most 16 bits. More shards mean less contention between
    /// threads interning at once and fewer values a shard may hold: a shard holds at most
    /// `2^(31 - shard_bits) - 1` values, as a handle's top bit marks a nursery's value
    /// (`nursery::TAG`)
    pub shard_bits: u32,
    /// A lower limit on the values one shard holds, mainly to test running out of room
    pub shard_capacity: u32,
}

impl Default for ArenaConfig {
    /// 64 shards, each holding up to `2^25 - 1` values, about `2^31` in all
    fn default() -> Self {
        ArenaConfig {
            shard_bits: 6,
            shard_capacity: u32::MAX,
        }
    }
}

/// The strings table's shards
pub(crate) const STR_SHARD_BITS: u32 = 4;

/// TLC's order on strings and model values, which also orders record fields: by when TLC
/// first interned each name (`UniqueString`). A generated model knows the names its spec
/// and cfg intern before checking starts; any other name is ranked after all of them, by
/// when the arena first interns it, as TLC ranks a string it builds while checking
#[derive(Clone, Debug, Default)]
pub struct NameOrder(HashMap<Box<str>, u32>);

impl NameOrder {
    /// The order of `names`, each ranked by its first occurrence
    pub fn new<'s>(names: impl IntoIterator<Item = &'s str>) -> Self {
        let mut rank = HashMap::new();
        for n in names {
            let next = rank.len() as u32;
            rank.entry(n.into()).or_insert(next);
        }
        NameOrder(rank)
    }

    /// The rank of a name known before checking starts
    pub(crate) fn rank(&self, name: &str) -> Option<u32> {
        self.0.get(name).copied()
    }

    /// The first rank of a name the order does not know
    pub(crate) fn first_new(&self) -> u32 {
        self.0.len() as u32
    }
}

/// A string or model value name with its place in TLC's order
pub(crate) struct Named {
    pub(crate) text: Box<str>,
    pub(crate) rank: u32,
    /// The name's second content hash ([`Hashed::hash2`])
    #[cfg(not(warpspec_narrow_hash))]
    pub(crate) h2: u64,
}

impl Named {
    pub(crate) fn new(text: &str, rank: u32) -> Named {
        Named {
            text: text.into(),
            rank,
            #[cfg(not(warpspec_narrow_hash))]
            h2: hash2_str(text),
        }
    }

    fn h2(&self) -> u64 {
        #[cfg(not(warpspec_narrow_hash))]
        return self.h2;
        #[cfg(warpspec_narrow_hash)]
        return 0;
    }
}

/// A stored value with what is known about it without walking it
pub(crate) struct Node {
    pub(crate) val: ArenaVal,
    /// Whether a model value occurs anywhere inside, so a symmetry permutation can skip
    /// values without one
    pub(crate) has_model: bool,
    /// The value's second content hash ([`Hashed::hash2`])
    #[cfg(not(warpspec_narrow_hash))]
    pub(crate) hash2: u64,
}

impl Node {
    pub(crate) fn new(val: ArenaVal, h: Hashed) -> Node {
        #[cfg(warpspec_narrow_hash)]
        let _ = h.hash2;
        Node {
            val,
            has_model: h.has_model,
            #[cfg(not(warpspec_narrow_hash))]
            hash2: h.hash2,
        }
    }

    pub(crate) fn hash2(&self) -> u64 {
        #[cfg(not(warpspec_narrow_hash))]
        return self.hash2;
        #[cfg(warpspec_narrow_hash)]
        return 0;
    }
}

/// A value's content hashes: `hash`, which the table shards and indexes by, and `hash2`, a
/// second one mixed apart from it, so the two make a 128-bit content hash for fingerprints
/// (none, 0, in a build with `--cfg warpspec_narrow_hash`), and whether a model value occurs
/// inside
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hashed {
    pub(crate) hash: u64,
    pub(crate) hash2: u64,
    pub(crate) has_model: bool,
}

/// Handles of values every arena holds from the start
#[derive(Clone, Copy)]
pub(crate) struct Consts {
    pub(crate) fls: Handle,
    pub(crate) tru: Handle,
    pub(crate) empty_seq: Handle,
    pub(crate) empty_set: Handle,
}

/// A concurrent arena of canonical, hash-consed TLA+ values
///
/// Values are immutable and never freed while the arena lives, so a [`Handle`] stays valid
/// and canonical for the whole run: states built from handles compare and fingerprint
/// exactly. Every method takes `&self` and may be called from any number of threads
pub struct InternArena {
    pub(crate) vals: Table<Node>,
    pub(crate) strs: Table<Named>,
    pub(crate) models: Table<Named>,
    pub(crate) consts: Consts,
    pub(crate) order: NameOrder,
    /// The rank the next name the order does not know gets; strings and model values share
    /// it, as they share TLC's table of names
    pub(crate) next_rank: AtomicU32,
}

/// Whether a key names a nursery handle
fn key_has_tag(key: &Key<'_>) -> bool {
    let t = |h: &Handle| h.0 & nursery::TAG != 0;
    match key {
        Key::Set(xs) | Key::Seq(xs) => xs.iter().any(t),
        Key::Record(fs) => fs.iter().any(|(_, x)| t(x)),
        Key::Func(kv) => kv.iter().any(|(k, x)| t(k) || t(x)),
        _ => false,
    }
}

const K: u64 = 0x517c_c1b7_2722_0a95;

/// MurmurHash3's 64-bit finalizer
pub(crate) fn fmix64(mut k: u64) -> u64 {
    k ^= k >> 33;
    k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
    k ^= k >> 33;
    k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    k ^ (k >> 33)
}

/// A stable hasher, the same on every run and platform, so content hashes and the shard a
/// value lands in do not depend on the process
pub(crate) struct Hasher(u64);

impl Hasher {
    pub(crate) fn new(tag: u64) -> Self {
        Hasher(fmix64(tag ^ 0x7761_7270_7370_6563))
    }

    pub(crate) fn add(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(K);
    }

    pub(crate) fn finish(self) -> u64 {
        fmix64(self.0)
    }
}

/// The second content hash's hasher: a different seed, rotation and multiplier from
/// [`Hasher`]'s, so the pair behaves as one 128-bit hash. A build with
/// `--cfg warpspec_narrow_hash` keeps no second hash, and this does nothing
pub(crate) struct Hasher2(#[cfg(not(warpspec_narrow_hash))] u64);

#[cfg(not(warpspec_narrow_hash))]
impl Hasher2 {
    #[inline]
    pub(crate) fn new(tag: u64) -> Self {
        Hasher2(fmix64(tag ^ 0x2545_f491_4f6c_dd1d).wrapping_add(0x6a09_e667_f3bc_c909))
    }

    #[inline]
    pub(crate) fn add(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(23) ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    #[inline]
    pub(crate) fn finish(self) -> u64 {
        fmix64(self.0 ^ 0xbb67_ae85_84ca_a73b)
    }
}

#[cfg(warpspec_narrow_hash)]
impl Hasher2 {
    #[inline]
    pub(crate) fn new(_: u64) -> Self {
        Hasher2()
    }

    #[inline]
    pub(crate) fn add(&mut self, _: u64) {}

    #[inline]
    pub(crate) fn finish(self) -> u64 {
        0
    }
}

/// A name's second content hash
#[cfg(not(warpspec_narrow_hash))]
pub(crate) fn hash2_str(s: &str) -> u64 {
    let mut h = Hasher2::new(0x5354_5200);
    h.add(s.len() as u64);
    for c in s.as_bytes().chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h.add(u64::from_le_bytes(w));
    }
    h.finish()
}

pub(crate) fn hash_str(s: &str) -> u64 {
    hash_bytes(0x5354_5200, s.as_bytes())
}

/// A stable hash of `bytes`, kept apart from other uses by `tag`
pub(crate) fn hash_bytes(tag: u64, bytes: &[u8]) -> u64 {
    let mut h = Hasher::new(tag);
    h.add(bytes.len() as u64);
    for c in bytes.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h.add(u64::from_le_bytes(w));
    }
    h.finish()
}

/// Tags that keep the content hashes of different kinds apart
pub(crate) mod tag {
    pub(crate) const BOOL: u64 = 1;
    pub(crate) const INT: u64 = 2;
    pub(crate) const STR: u64 = 3;
    pub(crate) const MODEL: u64 = 4;
    pub(crate) const SET: u64 = 5;
    pub(crate) const SEQ: u64 = 6;
    pub(crate) const RECORD: u64 = 7;
    pub(crate) const FUNC: u64 = 8;
}

/// The most members a set may have for `SUBSET` of it to be built
pub const MAX_SUBSET_BASE: usize = 20;

fn full(table: &'static str) -> impl Fn(Full) -> RtError {
    move |_| RtError::Capacity { table }
}

impl Default for InternArena {
    fn default() -> Self {
        InternArena::new()
    }
}

impl InternArena {
    /// An arena of 64 shards
    pub fn new() -> Self {
        InternArena::with_config(ArenaConfig::default())
    }

    /// This arena ordering strings and model values as `order` does, rather than by content
    ///
    /// # Panics
    ///
    /// When the arena already holds a string or a model value, which sets sorted under the
    /// old order may hold
    pub fn with_order(mut self, order: NameOrder) -> Self {
        assert!(
            self.str_count() == 0 && self.model_count() == 0,
            "an arena's order is set before it holds strings or model values"
        );
        self.next_rank = AtomicU32::new(order.first_new());
        self.order = order;
        self
    }

    /// # Panics
    ///
    /// When `config.shard_bits` is over 16, or the capacity leaves no room for the four
    /// values every arena holds
    pub fn with_config(config: ArenaConfig) -> Self {
        let mut a = InternArena::empty(config);
        a.consts = Consts {
            fls: a.intern_key(Key::Bool(false)).expect("room for FALSE"),
            tru: a.intern_key(Key::Bool(true)).expect("room for TRUE"),
            empty_seq: a.intern_key(Key::Seq(&[])).expect("room for <<>>"),
            empty_set: a.intern_key(Key::Set(&[])).expect("room for {}"),
        };
        a
    }

    /// An arena holding nothing, whose constants are filled in by the caller
    pub(crate) fn empty(config: ArenaConfig) -> Self {
        InternArena {
            vals: Table::new(config.shard_bits, config.shard_capacity),
            strs: Table::new(STR_SHARD_BITS, u32::MAX),
            models: Table::new(0, u32::MAX),
            order: NameOrder::default(),
            next_rank: AtomicU32::new(0),
            consts: Consts {
                fls: Handle(0),
                tru: Handle(0),
                empty_seq: Handle(0),
                empty_set: Handle(0),
            },
        }
    }

    /// The configuration the arena was built with
    pub fn config(&self) -> ArenaConfig {
        ArenaConfig {
            shard_bits: self.vals.shard_bits(),
            shard_capacity: self.vals_cap(),
        }
    }

    fn vals_cap(&self) -> u32 {
        self.vals.cap()
    }

    /// How many distinct values the arena holds
    pub fn len(&self) -> usize {
        self.vals.len()
    }

    /// Whether the arena holds no values; never, as every arena holds `FALSE`, `TRUE`,
    /// `<<>>` and `{}`
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// How many distinct strings the arena holds
    pub fn str_count(&self) -> usize {
        self.strs.len()
    }

    /// How many model values the arena has numbered
    pub fn model_count(&self) -> usize {
        self.models.len()
    }

    /// The value a handle names
    ///
    /// # Panics
    ///
    /// When the handle is not one of this arena's
    pub fn get(&self, h: Handle) -> &ArenaVal {
        &self.entry(h).value.val
    }

    /// The entry a handle names: in this thread's nursery when it is tagged
    #[inline]
    pub(crate) fn entry(&self, h: Handle) -> &Entry<Node> {
        if h.0 & nursery::TAG != 0 {
            nursery::entry(h.0)
        } else {
            self.vals.get(h.0)
        }
    }

    /// The value a handle names, or none when the arena never handed it out
    pub fn try_get(&self, h: Handle) -> Option<&ArenaVal> {
        if h.0 & nursery::TAG != 0 {
            return nursery::try_entry(h.0).map(|e| &e.value.val);
        }
        self.vals.try_get(h.0).map(|e| &e.value.val)
    }

    pub(crate) fn node(&self, h: Handle) -> &Node {
        &self.entry(h).value
    }

    /// A 64-bit hash of the value's content, the same in every run and on every platform
    /// whatever the handle ids are: a content address for checkpoints or fingerprints
    /// that must agree across runs. Unlike handles it is not collision-free
    pub fn content_hash(&self, h: Handle) -> u64 {
        self.entry(h).hash
    }

    /// The value's second content hash: with [`InternArena::content_hash`], 128 bits for
    /// fingerprints that read values by content; 0 in a build with `--cfg warpspec_narrow_hash`
    pub fn content_hash2(&self, h: Handle) -> u64 {
        self.entry(h).value.hash2()
    }

    /// The string an id names
    pub fn str(&self, s: StrId) -> &str {
        &self.strs.get(s.0).value.text
    }

    /// The place of a name in TLC's order: its known rank, or else the next free one,
    /// taken only when the name is first interned
    fn named(&self, text: &str) -> Named {
        let rank = self
            .order
            .rank(text)
            .unwrap_or_else(|| self.next_rank.fetch_add(1, Ordering::Relaxed));
        Named::new(text, rank)
    }

    /// The rank of a string in TLC's order
    pub(crate) fn str_rank(&self, s: StrId) -> u32 {
        self.strs.get(s.0).value.rank
    }

    /// The rank of a model value's name in TLC's order
    pub(crate) fn model_rank(&self, m: ModelId) -> u32 {
        self.models.get(m.0).value.rank
    }

    /// The id of a string, interning it
    pub fn str_id(&self, s: &str) -> Rt<StrId> {
        let (id, _) = self
            .strs
            .intern(hash_str(s), s, |a, b| &*a.text == b, || self.named(s))
            .map_err(full("string"))?;
        Ok(StrId(id))
    }

    /// The name of a model value
    pub fn model_name(&self, m: ModelId) -> &str {
        &self.models.get(m.0).value.text
    }

    /// The id of the model value named `name`, numbering it when it is new. Numbering a
    /// cfg's model values up front, in one order, keeps their ids the same across runs
    pub fn model_id(&self, name: &str) -> Rt<ModelId> {
        let (id, _) = self
            .models
            .intern(
                hash_str(name),
                name,
                |a, b| &*a.text == b,
                || self.named(name),
            )
            .map_err(full("model value"))?;
        Ok(ModelId(id))
    }

    /// The model value with id `m`, or none when it was never numbered
    pub fn try_model(&self, m: ModelId) -> Option<&str> {
        self.models.try_get(m.0).map(|e| &*e.value.text)
    }

    pub(crate) fn intern_key(&self, key: Key<'_>) -> Rt<Handle> {
        let hd = self.hash_key(key);
        let hash = hd.hash;
        if nursery::active(self) {
            return self.nursery_intern(hd, key);
        }
        let (id, _) = self
            .vals
            .intern(
                hash,
                &key,
                |n, k| n.val.key() == *k,
                || {
                    // shared values never point into a nursery
                    assert!(!key_has_tag(&key), "a shared value made of nursery handles");
                    Node::new(key.to_val(), hd)
                },
            )
            .map_err(full("value"))?;
        Ok(Handle(id))
    }

    /// A value's content hashes, from its children's, and whether it holds a model value
    pub(crate) fn hash_key(&self, key: Key<'_>) -> Hashed {
        self.hash_parts(key, &mut |h: Handle| {
            let e = self.entry(h);
            Hashed {
                hash: e.hash,
                hash2: e.value.hash2(),
                has_model: e.value.has_model,
            }
        })
    }

    /// A value's content hashes and whether it holds a model value, given each child's
    pub(crate) fn hash_parts(
        &self,
        key: Key<'_>,
        child: &mut dyn FnMut(Handle) -> Hashed,
    ) -> Hashed {
        let mut model = false;
        let (mut h, mut g);
        match key {
            Key::Bool(b) => {
                (h, g) = (Hasher::new(tag::BOOL), Hasher2::new(tag::BOOL));
                h.add(u64::from(b));
                g.add(u64::from(b));
            }
            Key::Int(i) => {
                (h, g) = (Hasher::new(tag::INT), Hasher2::new(tag::INT));
                h.add(u64::from(i as u32));
                g.add(u64::from(i as u32));
            }
            Key::Str(s) => {
                (h, g) = (Hasher::new(tag::STR), Hasher2::new(tag::STR));
                let e = self.strs.get(s.0);
                h.add(e.hash);
                g.add(e.value.h2());
            }
            Key::Model(m) => {
                model = true;
                (h, g) = (Hasher::new(tag::MODEL), Hasher2::new(tag::MODEL));
                let e = self.models.get(m.0);
                h.add(e.hash);
                g.add(e.value.h2());
            }
            Key::Set(xs) | Key::Seq(xs) => {
                let t = if matches!(key, Key::Set(_)) {
                    tag::SET
                } else {
                    tag::SEQ
                };
                (h, g) = (Hasher::new(t), Hasher2::new(t));
                h.add(xs.len() as u64);
                g.add(xs.len() as u64);
                for &x in xs {
                    let c = child(x);
                    h.add(c.hash);
                    g.add(c.hash2);
                    model |= c.has_model;
                }
            }
            Key::Record(fs) => {
                (h, g) = (Hasher::new(tag::RECORD), Hasher2::new(tag::RECORD));
                h.add(fs.len() as u64);
                g.add(fs.len() as u64);
                for &(n, x) in fs {
                    let e = self.strs.get(n.0);
                    h.add(e.hash);
                    g.add(e.value.h2());
                    let c = child(x);
                    h.add(c.hash);
                    g.add(c.hash2);
                    model |= c.has_model;
                }
            }
            Key::Func(kv) => {
                (h, g) = (Hasher::new(tag::FUNC), Hasher2::new(tag::FUNC));
                h.add(kv.len() as u64);
                g.add(kv.len() as u64);
                for &(k, x) in kv {
                    let (ck, cx) = (child(k), child(x));
                    h.add(ck.hash);
                    h.add(cx.hash);
                    g.add(ck.hash2);
                    g.add(cx.hash2);
                    model |= ck.has_model | cx.has_model;
                }
            }
        }
        Hashed {
            hash: h.finish(),
            hash2: g.finish(),
            has_model: model,
        }
    }

    /// `TRUE` or `FALSE`
    pub fn intern_bool(&self, b: bool) -> Handle {
        if b { self.consts.tru } else { self.consts.fls }
    }

    /// An integer, refused outside TLC's 32-bit range
    pub fn intern_int(&self, i: i64) -> Rt<Handle> {
        let i = i32::try_from(i).map_err(|_| RtError::IntOverflow {
            expr: i.to_string(),
        })?;
        self.intern_key(Key::Int(i))
    }

    /// A string value
    pub fn intern_str(&self, s: &str) -> Rt<Handle> {
        let id = self.str_id(s)?;
        self.intern_key(Key::Str(id))
    }

    /// The string value of an interned string
    pub fn intern_str_id(&self, s: StrId) -> Rt<Handle> {
        self.intern_key(Key::Str(s))
    }

    /// A model value
    pub fn intern_model(&self, m: ModelId) -> Rt<Handle> {
        self.intern_key(Key::Model(m))
    }

    /// The model value named `name`, numbering it when it is new
    pub fn intern_model_named(&self, name: &str) -> Rt<Handle> {
        let m = self.model_id(name)?;
        self.intern_model(m)
    }

    /// `<<>>`
    pub fn empty_seq(&self) -> Handle {
        self.consts.empty_seq
    }

    /// `{}`
    pub fn empty_set(&self) -> Handle {
        self.consts.empty_set
    }

    /// The set of `xs`, sorted in TLC's order and deduplicated; fails as TLC does when two
    /// members cannot be compared
    pub fn intern_set(&self, mut xs: Vec<Handle>) -> Rt<Handle> {
        self.sort_set(&mut xs)?;
        self.intern_key(Key::Set(&xs))
    }

    /// The set of `xs`, which must already be sorted in TLC's order without duplicates
    pub(crate) fn intern_sorted_set(&self, xs: &[Handle]) -> Rt<Handle> {
        debug_assert!(self.in_stored_order(xs.iter().copied()));
        self.intern_key(Key::Set(xs))
    }

    /// The sequence (or tuple) `<<xs[0], xs[1], ...>>`
    pub fn intern_seq(&self, xs: &[Handle]) -> Rt<Handle> {
        self.intern_key(Key::Seq(xs))
    }

    /// The record with these fields, sorted by name; `[]` with no fields is the function on
    /// the empty set, `<<>>`
    pub fn intern_record(&self, mut fs: Vec<(StrId, Handle)>) -> Rt<Handle> {
        fs.sort_by(|a, b| self.str_cmp(a.0, b.0));
        if let Some(w) = fs.windows(2).find(|w| w[0].0 == w[1].0) {
            return Err(RtError::DuplicateKey {
                key: format!("field {}", self.str(w[0].0)),
            });
        }
        if fs.is_empty() {
            return Ok(self.consts.empty_seq);
        }
        self.intern_key(Key::Record(&fs))
    }

    /// The record with these named fields
    pub fn intern_record_named(&self, fs: &[(&str, Handle)]) -> Rt<Handle> {
        let fs = fs
            .iter()
            .map(|&(n, h)| Ok((self.str_id(n)?, h)))
            .collect::<Rt<Vec<_>>>()?;
        self.intern_record(fs)
    }

    /// The function with this graph, in canonical form: on `1..n` or the empty set a
    /// sequence, on a nonempty set of strings a record, otherwise sorted by key in TLC's
    /// order. A key given twice with one value counts once; with two it is refused
    pub fn intern_func(&self, mut kv: Vec<(Handle, Handle)>) -> Rt<Handle> {
        self.sort_by_key(&mut kv)?;
        let mut out: Vec<(Handle, Handle)> = Vec::with_capacity(kv.len());
        for (k, v) in kv {
            match out.last() {
                Some(&(pk, pv)) if pk == k => {
                    if pv != v {
                        return Err(RtError::DuplicateKey {
                            key: format!("function key {}", self.rt_fmt_tlc(k)),
                        });
                    }
                }
                _ => out.push((k, v)),
            }
        }
        self.intern_sorted_graph(&out)
    }

    /// The function with this graph, sorted by key without duplicates, in canonical form
    pub(crate) fn intern_sorted_graph(&self, kv: &[(Handle, Handle)]) -> Rt<Handle> {
        let is_seq = kv.iter().enumerate().all(
            |(i, &(k, _))| matches!(self.get(k), ArenaVal::Int(n) if i64::from(*n) == i as i64 + 1),
        );
        if is_seq {
            let xs: Vec<Handle> = kv.iter().map(|&(_, v)| v).collect();
            return self.intern_seq(&xs);
        }
        let names: Option<Vec<(StrId, Handle)>> = kv
            .iter()
            .map(|&(k, v)| match self.get(k) {
                ArenaVal::Str(s) => Some((*s, v)),
                _ => None,
            })
            .collect();
        if let Some(fs) = names {
            // strings sort in the arena's order, as record fields do
            return self.intern_key(Key::Record(&fs));
        }
        self.intern_key(Key::Func(kv))
    }

    /// Interns an owned value and everything inside it
    pub fn intern(&self, v: &DynVal) -> Rt<Handle> {
        match v {
            DynVal::Bool(b) => Ok(self.intern_bool(*b)),
            DynVal::Int(i) => self.intern_key(Key::Int(*i)),
            DynVal::Str(s) => self.intern_str(s),
            DynVal::Model(m) => self.intern_model_named(m),
            DynVal::Set(xs) => {
                let xs = xs.iter().map(|x| self.intern(x)).collect::<Rt<Vec<_>>>()?;
                self.intern_set(xs)
            }
            DynVal::Seq(xs) => {
                let xs = xs.iter().map(|x| self.intern(x)).collect::<Rt<Vec<_>>>()?;
                self.intern_seq(&xs)
            }
            DynVal::Record(fs) => {
                let fs = fs
                    .iter()
                    .map(|(n, x)| Ok((self.str_id(n)?, self.intern(x)?)))
                    .collect::<Rt<Vec<_>>>()?;
                self.intern_record(fs)
            }
            DynVal::Func(kv) => {
                let kv = kv
                    .iter()
                    .map(|(k, x)| Ok((self.intern(k)?, self.intern(x)?)))
                    .collect::<Rt<Vec<_>>>()?;
                self.intern_func(kv)
            }
        }
    }

    /// The canonical owned form of an interned value
    pub fn decode(&self, h: Handle) -> DynVal {
        match self.get(h) {
            ArenaVal::Bool(b) => DynVal::Bool(*b),
            ArenaVal::Int(i) => DynVal::Int(*i),
            ArenaVal::Str(s) => DynVal::Str(self.str(*s).into()),
            ArenaVal::Model(m) => DynVal::Model(self.model_name(*m).into()),
            ArenaVal::Set(xs) => DynVal::Set(xs.iter().map(|&x| self.decode(x)).collect()),
            ArenaVal::Seq(xs) => DynVal::Seq(xs.iter().map(|&x| self.decode(x)).collect()),
            ArenaVal::Record(fs) => DynVal::Record(
                fs.iter()
                    .map(|&(n, x)| (self.str(n).into(), self.decode(x)))
                    .collect(),
            ),
            ArenaVal::Func(kv) => DynVal::Func(
                kv.iter()
                    .map(|&(k, x)| (self.decode(k), self.decode(x)))
                    .collect(),
            ),
        }
    }
}

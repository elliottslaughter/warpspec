//! Per-thread nursery arenas: the values a worker makes while it expands states
//!
//! While a thread is in a nursery ([`enter`]), every value the arena would insert goes into the
//! thread's own nursery instead, under a handle with [`TAG`] set: a lookup checks the nursery,
//! then the shared table, and only then inserts into the nursery. [`InternArena::promote`]
//! copies a nursery value and everything inside it into the shared table, and [`reset`] drops
//! the nursery, which may happen only when nothing holds one of its handles.
//!
//! One handle per value, as a worker sees it. Within one nursery's life (a chunk of states of
//! one level, or one state), a worker reads handles from the states it expands, which were all
//! in the shared table before the level began, and gets handles from lookups. A lookup's key is
//! made of the worker's handles for the value's children, so by induction on the value's depth
//! it is the same key each time the worker builds that value; the first lookup fixes the answer
//! (the nursery entry it found or made, or the shared entry), and every later one finds the same,
//! since the nursery is checked first and only this thread writes it. A value the shared table
//! held before the level began is always found there: its children are, the worker's handles for
//! them are shared ones, and an index probe that races a grow misses only entries added during
//! the probe. So a nursery value is one the shared table lacked when the level began, and no state
//! of the level holds it. Values other workers promote meanwhile are found by key only, and the
//! key of a value the worker holds in its nursery names nursery children, which no shared entry
//! does. Promotion and what follows it (fingerprints, invariants) run outside the nursery, on
//! shared handles only.

use std::cell::Cell;

use crate::arena::{InternArena, Node};
use crate::error::{Rt, RtError};
use crate::table::Entry;
use crate::value::{ArenaVal, Handle, Key};

/// The bit that marks a nursery handle; shared ids stay below it
pub const TAG: u32 = 1 << 31;

/// The first segment holds `2^FIRST` entries, each later one twice the one before
const FIRST: u32 = 10;

/// Not yet promoted
const NONE: u32 = u32::MAX;

/// An open-addressed index over the nursery's entries: 0 empty, else the entry's index plus one
/// under a 32-bit fragment of its hash
struct Index {
    slots: Vec<u64>,
    used: usize,
    /// The slots written, so a clear touches only those
    touched: Vec<u32>,
}

impl Index {
    fn new(bits: u32) -> Self {
        Index {
            slots: vec![0; 1 << bits],
            used: 0,
            touched: Vec::new(),
        }
    }

    fn set(&mut self, pos: usize, slot: u64) {
        self.slots[pos] = slot;
        self.used += 1;
        self.touched.push(pos as u32);
    }

    fn clear(&mut self) {
        if self.used * 8 < self.slots.len() {
            for &p in &self.touched {
                self.slots[p as usize] = 0;
            }
        } else {
            self.slots.iter_mut().for_each(|s| *s = 0);
        }
        self.used = 0;
        self.touched.clear();
    }
}

fn frag(hash: u64) -> u32 {
    (hash >> 16) as u32
}

/// Where index `i` lives: its segment and its offset in it
fn locate(i: u32) -> (usize, usize) {
    let p = u64::from(i) + (1 << FIRST);
    let b = 63 - p.leading_zeros() - FIRST;
    (b as usize, (p - (1u64 << (b + FIRST))) as usize)
}

/// A thread's nursery for one arena
pub struct Nursery {
    arena: *const InternArena,
    /// Segments that never reallocate: segment k has room for `2^(FIRST + k)` entries
    segs: Vec<Vec<Entry<Node>>>,
    len: u32,
    index: Index,
    /// The index of the scratch entries, `mark` and above, while a scratch evaluation runs
    scratch: Index,
    mark: u32,
    /// The shared id each promoted entry got, by index
    fwd: Vec<u32>,
    /// Counters, for the measurements
    pub made: u64,
    pub promoted: u64,
    pub resets: u64,
    pub peak: u32,
}

thread_local! {
    /// This thread's nursery, created on its first [`enter`] and never freed
    static CUR: Cell<*mut Nursery> = const { Cell::new(std::ptr::null_mut()) };
    /// The arena inserts go to this thread's nursery for, or null outside one
    static ACTIVE: Cell<*const InternArena> = const { Cell::new(std::ptr::null()) };
    /// Whether the host runs this thread's states in chunks it resets the nursery after
    static IN_CHUNK: Cell<bool> = const { Cell::new(false) };
    /// Whether a scratch evaluation runs ([`scratch_begin`])
    static SCRATCH: Cell<bool> = const { Cell::new(false) };
    /// Whether the chunk's states come from a serialized frontier and its successors go back
    /// to one, so they keep their nursery handles rather than being promoted
    static SERIAL: Cell<bool> = const { Cell::new(false) };
}

/// Every live thread's nursery, for the measurements
static ALL: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

/// The counters of the nurseries of threads that have exited
static GONE: std::sync::Mutex<(u64, u64, u64, u64)> = std::sync::Mutex::new((0, 0, 0, 0));

/// Frees this thread's nursery when the thread exits (search workers come and go every level)
struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        let n = CUR.with(|c| c.replace(std::ptr::null_mut()));
        if n.is_null() {
            return;
        }
        ALL.lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|&p| p != n as usize);
        // SAFETY: this thread's nursery, from `Box::into_raw` in `enter`, no longer reachable
        let n = unsafe { Box::from_raw(n) };
        let mut g = GONE.lock().unwrap_or_else(|e| e.into_inner());
        g.0 = g.0.max(u64::from(n.peak));
        g.1 += n.made;
        g.2 += n.promoted;
        g.3 += n.resets;
    }
}

thread_local! {
    static GUARD: Guard = const { Guard };
}

fn cur() -> *mut Nursery {
    CUR.with(Cell::get)
}

/// Inserts into `arena` go to this thread's nursery until [`leave`]
pub fn enter(arena: &InternArena) {
    own(arena);
    ACTIVE.with(|a| a.set(arena));
}

/// This thread's nursery, made for `arena` if it has none
fn own(arena: &InternArena) -> *mut Nursery {
    let mut n = cur();
    if n.is_null() {
        n = Box::into_raw(Box::new(Nursery {
            arena,
            segs: Vec::new(),
            len: 0,
            index: Index::new(12),
            scratch: Index::new(8),
            mark: 0,
            fwd: Vec::new(),
            made: 0,
            promoted: 0,
            resets: 0,
            peak: 0,
        }));
        ALL.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(n as usize);
        CUR.with(|c| c.set(n));
        // registers the destructor that frees it
        GUARD.with(|_| {});
    }
    // SAFETY: this thread's nursery, only this thread touches it
    let nn = unsafe { &mut *n };
    if !std::ptr::eq(nn.arena, arena) {
        assert!(nn.len == 0, "a nursery holding values of another arena");
        nn.arena = arena;
    }
    n
}

/// What [`scratch_end`] restores
pub struct Scratch(*const InternArena);

/// A scratch evaluation (a fingerprint's SYMMETRY images, an invariant's temporaries) starts:
/// what it interns into `arena` goes into this thread's nursery past its current values, and is
/// dropped by [`scratch_end`]. A lookup tries the scratch values, then (in a chunk of a
/// serialized frontier, whose states hold the nursery's handles) the nursery's own, then the
/// shared table. Outside such a chunk the states it reads hold shared handles only, and the
/// nursery may hold another handle for one of their values, so it is not looked in
pub fn scratch_begin(arena: &InternArena) -> Scratch {
    let n = own(arena);
    assert!(
        !SCRATCH.with(Cell::get),
        "a scratch evaluation inside another"
    );
    // SAFETY: this thread's nursery
    let n = unsafe { &mut *n };
    n.mark = n.len;
    SCRATCH.with(|s| s.set(true));
    Scratch(ACTIVE.with(|a| a.replace(arena)))
}

/// The scratch evaluation is done: its values go, and inserts go where they went before it
pub fn scratch_end(prev: Scratch) {
    SCRATCH.with(|s| s.set(false));
    ACTIVE.with(|a| a.set(prev.0));
    // SAFETY: this thread's nursery, which `scratch_begin` made
    let n = unsafe { &mut *cur() };
    n.truncate(n.mark);
    n.scratch.clear();
}

/// Inserts go to the shared table again; the nursery's handles still resolve
pub fn leave() {
    ACTIVE.with(|a| a.set(std::ptr::null()));
}

/// Whether `arena` inserts into this thread's nursery now
#[inline]
pub(crate) fn active(arena: &InternArena) -> bool {
    ACTIVE.with(|a| std::ptr::eq(a.get(), arena))
}

/// The host runs this thread's states a chunk at a time from here, and resets its nursery
/// after each ([`chunk_end`])
pub fn chunk_begin() {
    IN_CHUNK.with(|c| c.set(true));
}

/// [`chunk_begin`] for a chunk read from a serialized frontier, whose successors are written
/// back to one: nothing is promoted
pub fn chunk_begin_serial() {
    IN_CHUNK.with(|c| c.set(true));
    SERIAL.with(|c| c.set(true));
}

/// Whether this thread runs a chunk of a serialized frontier
pub fn in_serial_chunk() -> bool {
    SERIAL.with(Cell::get)
}

/// The values this thread's nursery holds now
pub fn len() -> u32 {
    let n = cur();
    if n.is_null() {
        return 0;
    }
    // SAFETY: this thread's nursery
    unsafe { (*n).len }
}

/// The chunk is done: nothing holds a nursery handle, so the nursery is dropped
pub fn chunk_end() {
    IN_CHUNK.with(|c| c.set(false));
    SERIAL.with(|c| c.set(false));
    reset();
}

/// One state's successors are done; outside a chunk the nursery lives no longer than that
pub fn parent_done() {
    if !IN_CHUNK.with(Cell::get) {
        reset();
    }
}

/// Drops this thread's nursery values. Nothing may hold one of its handles
pub fn reset() {
    let n = cur();
    if n.is_null() {
        return;
    }
    // SAFETY: this thread's nursery
    let n = unsafe { &mut *n };
    if n.len == 0 {
        return;
    }
    for s in &mut n.segs {
        s.clear();
    }
    n.len = 0;
    n.index.clear();
    n.fwd.clear();
    n.resets += 1;
}

/// What the nurseries hold and have done: (entries now, the largest peak of one, values made,
/// values promoted, resets, bytes the live ones allocated for entries and indexes)
pub fn totals() -> (u64, u64, u64, u64, u64, u64) {
    let all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    let g = *GONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut t = (0, g.0, g.1, g.2, g.3, 0);
    for &p in all.iter() {
        // SAFETY: a nursery in ALL is alive while ALL is locked; its counters are read racily,
        // for a report, between levels
        let n = unsafe { &*(p as *const Nursery) };
        t.0 += u64::from(n.len);
        t.1 = t.1.max(u64::from(n.peak));
        t.2 += n.made;
        t.3 += n.promoted;
        t.4 += n.resets;
        t.5 += (n.segs.iter().map(Vec::capacity).sum::<usize>()
            * std::mem::size_of::<Entry<Node>>()
            + n.index.slots.len() * 8
            + n.fwd.capacity() * 4) as u64;
    }
    t
}

impl Nursery {
    /// Drops the entries from `len` on
    fn truncate(&mut self, len: u32) {
        if len >= self.len {
            return;
        }
        let (s, off) = locate(len);
        self.segs[s].truncate(off);
        for seg in &mut self.segs[s + 1..] {
            seg.clear();
        }
        self.len = len;
        self.fwd.truncate(len as usize);
    }

    fn entry(&self, i: u32) -> Option<&Entry<Node>> {
        if i >= self.len {
            return None;
        }
        let (s, off) = locate(i);
        self.segs.get(s)?.get(off)
    }

    fn probe(&self, ix: &Index, hash: u64, key: &Key<'_>) -> Result<u32, usize> {
        let mask = ix.slots.len() - 1;
        let f = frag(hash);
        let mut pos = hash as usize & mask;
        loop {
            let slot = ix.slots[pos];
            if slot == 0 {
                return Err(pos);
            }
            if (slot >> 32) as u32 == f {
                let i = (slot as u32) - 1;
                if let Some(e) = self.entry(i)
                    && e.hash == hash
                    && e.value.val.key() == *key
                {
                    return Ok(i);
                }
            }
            pos = (pos + 1) & mask;
        }
    }

    fn grow_index(&mut self, scratch: bool) {
        let old = if scratch {
            &self.scratch.slots
        } else {
            &self.index.slots
        };
        let n = old.len() * 2;
        let mask = n - 1;
        let mut slots = vec![0u64; n];
        let mut touched = Vec::new();
        for &slot in old.iter().filter(|&&s| s != 0) {
            let i = (slot as u32) - 1;
            let hash = self.entry(i).expect("an indexed entry").hash;
            let mut pos = hash as usize & mask;
            while slots[pos] != 0 {
                pos = (pos + 1) & mask;
            }
            slots[pos] = slot;
            touched.push(pos as u32);
        }
        let ix = if scratch {
            &mut self.scratch
        } else {
            &mut self.index
        };
        ix.slots = slots;
        ix.touched = touched;
    }

    fn push(&mut self, e: Entry<Node>) -> Rt<u32> {
        let i = self.len;
        if i >= TAG - 1 {
            return Err(RtError::Capacity { table: "nursery" });
        }
        let (s, off) = locate(i);
        while self.segs.len() <= s {
            let cap = 1usize << (FIRST as usize + self.segs.len());
            self.segs.push(Vec::with_capacity(cap));
        }
        debug_assert_eq!(self.segs[s].len(), off);
        self.segs[s].push(e);
        self.len = i + 1;
        self.peak = self.peak.max(self.len);
        Ok(i)
    }
}

/// The nursery entry a tagged handle names
///
/// # Panics
///
/// When this thread has no nursery holding it
#[inline]
pub(crate) fn entry<'a>(h: u32) -> &'a Entry<Node> {
    let n = cur();
    assert!(
        !n.is_null(),
        "nursery handle #{h:#x} on a thread without a nursery"
    );
    // SAFETY: this thread's nursery; its segments never move until a reset, which happens only
    // when nothing holds one of its handles, so no reference into it outlives the values
    let n = unsafe { &*n };
    n.entry(h & !TAG)
        .unwrap_or_else(|| panic!("nursery handle #{h:#x} past the nursery's {} values", n.len))
}

/// [`entry`], or none when this thread's nursery does not hold it
pub(crate) fn try_entry<'a>(h: u32) -> Option<&'a Entry<Node>> {
    let n = cur();
    if n.is_null() {
        return None;
    }
    // SAFETY: as in `entry`
    unsafe { &*n }.entry(h & !TAG)
}

impl InternArena {
    /// [`InternArena::intern_key`] inside a nursery: this thread's nursery, then the shared
    /// table, then a new nursery entry
    pub(crate) fn nursery_intern(&self, hd: crate::arena::Hashed, key: Key<'_>) -> Rt<Handle> {
        let hash = hd.hash;
        // SAFETY: this thread's nursery, which `active` says exists
        let n = unsafe { &mut *cur() };
        let scratch = SCRATCH.with(Cell::get);
        let pos = match n.probe(if scratch { &n.scratch } else { &n.index }, hash, &key) {
            Ok(i) => return Ok(Handle(TAG | i)),
            Err(pos) => pos,
        };
        // in a chunk of a serialized frontier the states a scratch evaluation reads hold the
        // chunk's nursery handles, so it sees that nursery's values as the chunk does
        if scratch
            && SERIAL.with(Cell::get)
            && let Ok(i) = n.probe(&n.index, hash, &key)
        {
            return Ok(Handle(TAG | i));
        }
        if let Some(id) = self.vals.find(hash, &key, |n, k| n.val.key() == *k) {
            return Ok(Handle(id));
        }
        let i = n.push(Entry {
            hash,
            value: Node::new(key.to_val(), hd),
        })?;
        n.made += 1;
        let ix = if scratch {
            &mut n.scratch
        } else {
            &mut n.index
        };
        ix.set(pos, (u64::from(frag(hash)) << 32) | (u64::from(i) + 1));
        if ix.used * 4 > ix.slots.len() * 3 {
            n.grow_index(scratch);
        }
        Ok(Handle(TAG | i))
    }

    /// The shared handle of `h`'s value: `h` itself when it is shared, else its nursery value
    /// copied into the shared table with everything inside it, once per nursery life
    pub fn promote(&self, h: Handle) -> Rt<Handle> {
        if h.0 & TAG == 0 {
            return Ok(h);
        }
        let i = h.0 & !TAG;
        let np = cur();
        // SAFETY: this thread's nursery, which holds `h`
        let n = unsafe { &mut *np };
        if let Some(&f) = n.fwd.get(i as usize)
            && f != NONE
        {
            return Ok(Handle(f));
        }
        let e: &Entry<Node> = entry(h.0);
        let hd = crate::arena::Hashed {
            hash: e.hash,
            hash2: e.value.hash2(),
            has_model: e.value.has_model,
        };
        let hash = hd.hash;
        let p = |x: Handle| self.promote(x);
        let val = match &e.value.val {
            ArenaVal::Set(xs) => ArenaVal::Set(xs.iter().map(|&x| p(x)).collect::<Rt<_>>()?),
            ArenaVal::Seq(xs) => ArenaVal::Seq(xs.iter().map(|&x| p(x)).collect::<Rt<_>>()?),
            ArenaVal::Record(fs) => {
                ArenaVal::Record(fs.iter().map(|&(s, x)| Ok((s, p(x)?))).collect::<Rt<_>>()?)
            }
            ArenaVal::Func(kv) => ArenaVal::Func(
                kv.iter()
                    .map(|&(k, x)| Ok((p(k)?, p(x)?)))
                    .collect::<Rt<_>>()?,
            ),
            v => v.clone(),
        };
        let key = val.key();
        let (id, made) = self
            .vals
            .intern(
                hash,
                &key,
                |n, k| n.val.key() == *k,
                || Node::new(key.to_val(), hd),
            )
            .map_err(|_| RtError::Capacity { table: "value" })?;
        // SAFETY: as above; the recursion above is done with the nursery
        let n = unsafe { &mut *np };
        if n.fwd.len() <= i as usize {
            n.fwd.resize(n.len as usize, NONE);
        }
        n.fwd[i as usize] = id;
        if made {
            n.promoted += 1;
        }
        Ok(Handle(id))
    }
}

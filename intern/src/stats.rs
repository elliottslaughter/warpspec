//! proto-arena-stats, not for upstream: what an arena holds at each BFS level, for the arena
//! design survey (`warpspec-work-log/briefs/arena-stats.md` in the Realm work log)
//!
//! Nothing here runs unless the runner calls [`enable`], which it does only under the
//! environment variable `WARPSPEC_ARENA_STATS`; the normal path gains one relaxed load where a
//! table inserts, under the shard's lock. With it on, each insert records the phase of the
//! search that made it ([`set_phase`]), the runner's successor hook marks every value a
//! generated successor holds ([`on_successor`]), and the plain CPU search calls [`level`] at
//! each level boundary, which measures the arena's composition, what the next frontier keeps
//! alive, what the level made and dropped, and what a serialized frontier would take

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::arena::{Consts, InternArena, Node};
use crate::table::Entry;
use crate::value::{ArenaVal, Handle, Key, StrId};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Phases an insert is tagged with
pub const PH_OTHER: u8 = 0;
pub const PH_SEED: u8 = 1;
pub const PH_SUCC: u8 = 2;
pub const PH_FP: u8 = 3;
pub const PH_INV: u8 = 4;
const PHASES: [&str; 5] = ["other", "seed", "successors", "fingerprint", "invariants"];

thread_local! {
    static PHASE: Cell<u8> = const { Cell::new(PH_OTHER) };
}

/// Turns the instrumentation on; call before the arena first interns anything
pub fn enable() {
    ENABLED.store(true, Relaxed);
}

#[inline]
pub fn on() -> bool {
    ENABLED.load(Relaxed)
}

/// Sets this thread's phase, returning the one before
#[inline]
pub fn set_phase(p: u8) -> u8 {
    PHASE.replace(p)
}

pub(crate) fn push_tag(tags: &mut Vec<u8>, i: u32) {
    let i = i as usize;
    if tags.len() != i {
        tags.resize(i, PH_OTHER);
    }
    tags.push(PHASE.get());
}

/// One bit per raw handle id, zeroed lazily by the allocator (calloc maps fresh pages)
struct Bits(Box<[AtomicU64]>);

impl Bits {
    fn new(nbits: u64) -> Bits {
        let words = nbits.div_ceil(64).max(1) as usize;
        let v: Box<[u64]> = vec![0u64; words].into_boxed_slice();
        // SAFETY: AtomicU64 has u64's size and alignment, and the slice keeps its length
        Bits(unsafe { Box::from_raw(Box::into_raw(v) as *mut [AtomicU64]) })
    }

    #[inline]
    fn get(&self, h: u32) -> bool {
        (self.0[(h >> 6) as usize].load(Relaxed) >> (h & 63)) & 1 != 0
    }

    /// Sets the bit; whether this call set it
    #[inline]
    fn set(&self, h: u32) -> bool {
        let w = &self.0[(h >> 6) as usize];
        let m = 1u64 << (h & 63);
        if w.load(Relaxed) & m != 0 {
            return false;
        }
        w.fetch_or(m, Relaxed) & m == 0
    }
}

/// Marks `h` and everything inside it; how many values this call marked
fn mark(a: &InternArena, b: &Bits, h: u32) -> u64 {
    if !b.set(h) {
        return 0;
    }
    let mut n = 1;
    match a.get(Handle(h)) {
        ArenaVal::Set(xs) | ArenaVal::Seq(xs) => {
            for x in xs.iter() {
                n += mark(a, b, x.0);
            }
        }
        ArenaVal::Record(fs) => {
            for (_, x) in fs.iter() {
                n += mark(a, b, x.0);
            }
        }
        ArenaVal::Func(kv) => {
            for (k, x) in kv.iter() {
                n += mark(a, b, k.0);
                n += mark(a, b, x.0);
            }
        }
        _ => {}
    }
    n
}

/// The bitmap the successor hook marks, swapped at each level boundary while no worker runs
static GEN: AtomicPtr<Bits> = AtomicPtr::new(std::ptr::null_mut());

/// Each shard's length when the level now being expanded began
static LEVEL_START: OnceLock<Box<[AtomicU32]>> = OnceLock::new();

#[derive(Default, Clone, Copy)]
struct VarAcc {
    /// successors whose value differs from the parent's, and their sizes and shared members
    changed: u64,
    ch_child: u64,
    ch_parent: u64,
    ch_shared: u64,
    /// successors whose value was made this level and that met it first, and the same
    first: u64,
    f_child: u64,
    f_parent: u64,
    f_shared: u64,
    /// of `first`: members added (child's not in the parent's) and removed, 0..4 and 5+
    f_added: [u64; 6],
    f_removed: [u64; 6],
    /// values marked first through this variable, it and what is inside it
    marked: u64,
}

#[derive(Default, Clone)]
struct Acc {
    succ: u64,
    vars: Vec<VarAcc>,
}

impl Acc {
    fn add(&mut self, o: &Acc) {
        self.succ += o.succ;
        if self.vars.len() < o.vars.len() {
            self.vars.resize(o.vars.len(), VarAcc::default());
        }
        for (x, y) in self.vars.iter_mut().zip(&o.vars) {
            x.changed += y.changed;
            x.ch_child += y.ch_child;
            x.ch_parent += y.ch_parent;
            x.ch_shared += y.ch_shared;
            x.first += y.first;
            x.f_child += y.f_child;
            x.f_parent += y.f_parent;
            x.f_shared += y.f_shared;
            x.marked += y.marked;
            for k in 0..6 {
                x.f_added[k] += y.f_added[k];
                x.f_removed[k] += y.f_removed[k];
            }
        }
    }
}

type Shared = Arc<Mutex<Acc>>;
static ACCS: Mutex<Vec<Shared>> = Mutex::new(Vec::new());

thread_local! {
    static MINE: RefCell<Option<Shared>> = const { RefCell::new(None) };
    static SCRATCH: RefCell<(Vec<u64>, Vec<u64>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

fn with_acc(f: impl FnOnce(&mut Acc)) {
    MINE.with_borrow_mut(|m| {
        let a = m.get_or_insert_with(|| {
            let a: Shared = Arc::default();
            ACCS.lock().unwrap().push(a.clone());
            a
        });
        f(&mut a.lock().unwrap())
    })
}

fn drain() -> Acc {
    let mut sum = Acc::default();
    for a in ACCS.lock().unwrap().iter() {
        let mut g = a.lock().unwrap();
        sum.add(&g);
        *g = Acc::default();
    }
    sum
}

/// A function-like or set value's members as words, for counting the ones two values share
fn members(v: &ArenaVal, out: &mut Vec<u64>) -> bool {
    out.clear();
    match v {
        ArenaVal::Set(xs) | ArenaVal::Seq(xs) => out.extend(xs.iter().map(|x| u64::from(x.0))),
        ArenaVal::Record(fs) => out.extend(fs.iter().map(|(n, x)| (u64::from(n.0) << 32) | u64::from(x.0))),
        ArenaVal::Func(kv) => out.extend(kv.iter().map(|(k, x)| (u64::from(k.0) << 32) | u64::from(x.0))),
        _ => return false,
    }
    true
}

fn bucket6(n: u64) -> usize {
    (n as usize).min(5)
}

/// The successor hook: `parent`'s and `child`'s handles, variable by variable. Marks what the
/// child holds and, for a value that changed, counts the members it shares with the parent's
pub fn on_successor(a: &InternArena, parent: &[u32], child: &[u32]) {
    let g = GEN.load(Relaxed);
    if g.is_null() {
        return;
    }
    // SAFETY: GEN is swapped and freed only at a level boundary, while no successor runs
    let bits = unsafe { &*g };
    let starts = LEVEL_START.get();
    with_acc(|acc| {
        acc.succ += 1;
        if acc.vars.len() < child.len() {
            acc.vars.resize(child.len(), VarAcc::default());
        }
        for (v, (&p, &c)) in parent.iter().zip(child).enumerate() {
            let newly = mark(a, bits, c);
            let va = &mut acc.vars[v];
            va.marked += newly;
            if c == p {
                continue;
            }
            SCRATCH.with_borrow_mut(|(pm, cm)| {
                if !(members(a.get(Handle(p)), pm) && members(a.get(Handle(c)), cm)) {
                    return;
                }
                let shared = cm.iter().filter(|x| pm.contains(x)).count() as u64;
                let (cl, pl) = (cm.len() as u64, pm.len() as u64);
                va.changed += 1;
                va.ch_child += cl;
                va.ch_parent += pl;
                va.ch_shared += shared;
                let born_now = starts.is_some_and(|st| {
                    let (s, i) = a.vals.split(c);
                    i >= st[s].load(Relaxed)
                });
                if newly > 0 && born_now {
                    va.first += 1;
                    va.f_child += cl;
                    va.f_parent += pl;
                    va.f_shared += shared;
                    va.f_added[bucket6(cl - shared)] += 1;
                    va.f_removed[bucket6(pl - shared)] += 1;
                }
            });
        }
    });
}

/// The instruction counter of this thread, user space only, through perf_event_open
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod pc {
    use std::ffi::c_void;

    unsafe extern "C" {
        fn syscall(n: i64, ...) -> i64;
        fn ioctl(fd: i32, req: u64, ...) -> i32;
        fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
        fn close(fd: i32) -> i32;
    }

    pub(super) fn open() -> Option<i32> {
        // perf_event_attr, PERF_ATTR_SIZE_VER5: type HARDWARE, config INSTRUCTIONS, disabled,
        // exclude_kernel, exclude_hv
        let mut attr = [0u64; 16];
        attr[0] = 112u64 << 32;
        attr[1] = 1;
        attr[5] = 1 | (1 << 5) | (1 << 6);
        // SAFETY: perf_event_open(&attr, this thread, any cpu, no group, no flags)
        let fd = unsafe { syscall(298, attr.as_ptr() as i64, 0i64, -1i64, -1i64, 0i64) };
        (fd >= 0).then_some(fd as i32)
    }

    pub(super) fn start(fd: i32) {
        // SAFETY: PERF_EVENT_IOC_RESET and ENABLE on our own fd
        unsafe {
            ioctl(fd, 0x2403, 0u64);
            ioctl(fd, 0x2400, 0u64);
        }
    }

    pub(super) fn stop(fd: i32) -> u64 {
        let mut x = 0u64;
        // SAFETY: PERF_EVENT_IOC_DISABLE, then reading the u64 count into `x`
        unsafe {
            ioctl(fd, 0x2401, 0u64);
            read(fd, (&mut x as *mut u64).cast(), 8);
        }
        x
    }

    pub(super) fn shut(fd: i32) {
        // SAFETY: our own fd
        unsafe {
            close(fd);
        }
    }
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
mod pc {
    pub(super) fn open() -> Option<i32> {
        None
    }
    pub(super) fn start(_: i32) {}
    pub(super) fn stop(_: i32) -> u64 {
        0
    }
    pub(super) fn shut(_: i32) {}
}

struct Instr(i32);

impl Instr {
    fn open() -> Option<Instr> {
        pc::open().map(Instr)
    }

    fn start(&self) {
        pc::start(self.0)
    }

    fn stop(&self) -> u64 {
        pc::stop(self.0)
    }
}

impl Drop for Instr {
    fn drop(&mut self) {
        pc::shut(self.0)
    }
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn malloc_usable_size(p: *mut c_void) -> usize;
}

/// `f`, with the instructions it took (0 without a counter) and its seconds
fn counted<R>(ic: &Option<Instr>, f: impl FnOnce() -> R) -> (R, u64, f64) {
    let t = Instant::now();
    if let Some(c) = ic {
        c.start();
    }
    let r = f();
    let n = ic.as_ref().map_or(0, Instr::stop);
    (r, n, t.elapsed().as_secs_f64())
}

fn rss_bytes() -> u64 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1).and_then(|x| x.parse::<u64>().ok()))
        .map_or(0, |p| p * 4096)
}

/// What a boxed slice takes in glibc's heap: its usable size plus the chunk's size word
fn heap<T>(b: &[T]) -> u64 {
    if b.is_empty() || size_of::<T>() == 0 {
        return 0;
    }
    #[cfg(target_os = "linux")]
    // SAFETY: a nonempty boxed slice's pointer is the start of its malloc'd block
    return unsafe { malloc_usable_size(b.as_ptr() as *mut c_void) as u64 + 8 };
    #[cfg(not(target_os = "linux"))]
    return chunk(std::mem::size_of_val(b) as u64);
}

/// What glibc takes for a request of `req` bytes (x86_64: 16-byte chunks of at least 32)
fn chunk(req: u64) -> u64 {
    if req == 0 { 0 } else { ((req + 8 + 15) & !15).max(32) }
}

const KINDS: [&str; 8] = ["bool", "int", "str", "model", "set", "seq", "record", "func"];

fn kind(v: &ArenaVal) -> usize {
    match v {
        ArenaVal::Bool(_) => 0,
        ArenaVal::Int(_) => 1,
        ArenaVal::Str(_) => 2,
        ArenaVal::Model(_) => 3,
        ArenaVal::Set(_) => 4,
        ArenaVal::Seq(_) => 5,
        ArenaVal::Record(_) => 6,
        ArenaVal::Func(_) => 7,
    }
}

/// The payload: its heap bytes now, its exact data bytes, and its element count
fn payload(v: &ArenaVal) -> (u64, u64, u64) {
    match v {
        ArenaVal::Set(xs) | ArenaVal::Seq(xs) => (heap(xs), 4 * xs.len() as u64, xs.len() as u64),
        ArenaVal::Record(fs) => (heap(fs), 8 * fs.len() as u64, fs.len() as u64),
        ArenaVal::Func(kv) => (heap(kv), 8 * kv.len() as u64, kv.len() as u64),
        _ => (0, 0, 0),
    }
}

const SET_BUCKETS: [&str; 8] = ["0", "1", "2", "3-4", "5-8", "9-16", "17-32", "33+"];

fn set_bucket(n: u64) -> usize {
    match n {
        0 => 0,
        1 => 1,
        2 => 2,
        3..=4 => 3,
        5..=8 => 4,
        9..=16 => 5,
        17..=32 => 6,
        _ => 7,
    }
}

/// Count and bytes, by kind
#[derive(Default, Clone, Copy)]
struct Tally {
    n: u64,
    bytes: u64,
}

impl Tally {
    fn add(&mut self, b: u64) {
        self.n += 1;
        self.bytes += b;
    }
}

fn tally_json(o: &mut String, name: &str, t: &[Tally; 8]) {
    write!(o, "\"{name}\":{{").unwrap();
    let tot = t.iter().fold(Tally::default(), |a, x| Tally { n: a.n + x.n, bytes: a.bytes + x.bytes });
    write!(o, "\"all\":[{},{}]", tot.n, tot.bytes).unwrap();
    for (k, x) in t.iter().enumerate() {
        if x.n > 0 {
            write!(o, ",\"{}\":[{},{}]", KINDS[k], x.n, x.bytes).unwrap();
        }
    }
    o.push('}');
}

/// The search's record of the arena over the run
struct Run {
    seed_lens: Vec<u32>,
    /// each boundary's depth and shard lengths, the seed's (depth 0) first
    marks: Vec<(u64, Vec<u32>)>,
    /// field-name lists, numbered as the serialized form names them, kept across levels
    shapes: HashMap<Box<[StrId]>, u32, Fx>,
    shapes_rev: Vec<Box<[StrId]>>,
}

static RUN: Mutex<Option<Run>> = Mutex::new(None);

fn lens(a: &InternArena) -> Vec<u32> {
    a.vals.with_mem(|ms| ms.iter().map(|m| m.len).collect())
}

/// Notes the arena as the seed left it, before the search; arms the successor hook
pub fn note_seed(a: &InternArena) {
    let l = lens(a);
    let starts: Box<[AtomicU32]> = l.iter().map(|&x| AtomicU32::new(x)).collect();
    let _ = LEVEL_START.set(starts);
    *RUN.lock().unwrap() = Some(Run {
        seed_lens: l.clone(),
        marks: vec![(0, l)],
        shapes: HashMap::default(),
        shapes_rev: Vec::new(),
    });
    let fresh = Box::into_raw(Box::new(Bits::new(1u64 << 32)));
    let old = GEN.swap(fresh, Relaxed);
    if !old.is_null() {
        // SAFETY: from Box::into_raw, and no successor runs before the search starts
        drop(unsafe { Box::from_raw(old) });
    }
}

/// What the level hook is given
pub struct LevelIn<'a> {
    pub depth: u64,
    pub distinct: u64,
    pub generated: u64,
    pub width: u64,
    pub table_bytes: u64,
    pub hot_bytes: u64,
    pub frontier_bytes: u64,
    pub threads: usize,
    pub words: usize,
    /// the handle variables, in the order the handles below come
    pub vars: &'a [String],
    /// (word, bit offset) of each handle, in a 32-bit field
    pub handle_pos: &'a [(usize, u32)],
    /// calls `f(block, handles, words)` for every state of the next frontier
    pub each: &'a dyn Fn(&mut dyn FnMut(usize, &[u32], &[u64])),
    /// the bytes `data` packs to with zstd at `level`
    pub zstd: &'a dyn Fn(&[u8], i32) -> usize,
    /// at most this many states are serialized, whole blocks spread over the level
    pub sample_states: u64,
}

fn varint(out: &mut Vec<u8>, mut x: u64) {
    while x >= 0x80 {
        out.push((x as u8) | 0x80);
        x >>= 7;
    }
    out.push(x as u8);
}

fn zigzag(i: i32) -> u64 {
    u64::from(((i << 1) ^ (i >> 31)) as u32)
}

/// Writes value `h` self-contained: a tag byte, then for an integer, string or model value
/// its varint (small integers and model values in the tag), for a set, sequence or function
/// its length and members, for a record its field-name list's number and its field values
fn ser(a: &InternArena, run: &mut Run, h: Handle, out: &mut Vec<u8>) {
    match a.get(h) {
        ArenaVal::Bool(b) => out.push(u8::from(*b)),
        ArenaVal::Int(i) => {
            if (0..64).contains(i) {
                out.push(0x40 | *i as u8);
            } else {
                out.push(2);
                varint(out, zigzag(*i));
            }
        }
        ArenaVal::Str(s) => {
            out.push(3);
            varint(out, u64::from(s.0));
        }
        ArenaVal::Model(m) => {
            if m.0 < 32 {
                out.push(0x20 | m.0 as u8);
            } else {
                out.push(4);
                varint(out, u64::from(m.0));
            }
        }
        ArenaVal::Set(xs) | ArenaVal::Seq(xs) => {
            out.push(if matches!(a.get(h), ArenaVal::Set(_)) { 5 } else { 6 });
            varint(out, xs.len() as u64);
            for &x in xs.iter() {
                ser(a, run, x, out);
            }
        }
        ArenaVal::Record(fs) => {
            // the field-name list's number, looked up without allocating; a design storing a
            // shape id in the entry would read it instead
            let id = NAMES.with_borrow_mut(|names| {
                names.clear();
                names.extend(fs.iter().map(|f| f.0));
                match run.shapes.get(names.as_slice()) {
                    Some(&id) => id,
                    None => {
                        let id = run.shapes_rev.len() as u32;
                        let b: Box<[StrId]> = names.as_slice().into();
                        run.shapes.insert(b.clone(), id);
                        run.shapes_rev.push(b);
                        id
                    }
                }
            });
            out.push(7);
            varint(out, u64::from(id));
            for &(_, x) in fs.iter() {
                ser(a, run, x, out);
            }
        }
        ArenaVal::Func(kv) => {
            out.push(8);
            varint(out, kv.len() as u64);
            for &(k, x) in kv.iter() {
                ser(a, run, k, out);
                ser(a, run, x, out);
            }
        }
    }
}

thread_local! {
    static NAMES: RefCell<Vec<StrId>> = const { RefCell::new(Vec::new()) };
}

/// A multiplicative hasher for handle keys, where SipHash would dominate what is measured
#[derive(Default)]
struct FxH(u64);

impl std::hash::Hasher for FxH {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.write_u64(u64::from(x));
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(u64::from(x));
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x51_7cc1_b727_220a95);
    }
}

type Fx = std::hash::BuildHasherDefault<FxH>;

/// Reads one value `ser` wrote back into arena `f`, interning it
struct De<'a> {
    f: &'a InternArena,
    buf: &'a [u8],
    pos: usize,
    shapes: &'a [Box<[StrId]>],
    hs: Vec<Handle>,
    fs: Vec<(StrId, Handle)>,
    kv: Vec<(Handle, Handle)>,
    /// the handles of the leaves a tag byte holds whole (small integers, model values), as a
    /// reader keeps them for its chunk rather than hashing each again
    small: [Option<Handle>; 128],
}

impl De<'_> {
    fn byte(&mut self) -> u8 {
        let b = self.buf[self.pos];
        self.pos += 1;
        b
    }

    fn varint(&mut self) -> u64 {
        let mut x = 0u64;
        let mut sh = 0;
        loop {
            let b = self.byte();
            x |= u64::from(b & 0x7f) << sh;
            if b < 0x80 {
                return x;
            }
            sh += 7;
        }
    }

    fn de(&mut self) -> Handle {
        let t = self.byte();
        if (0x20..0x80).contains(&t)
            && let Some(h) = self.small[t as usize]
        {
            return h;
        }
        let k = match t {
            0 | 1 => return if t == 1 { self.f.consts.tru } else { self.f.consts.fls },
            0x40..=0x7f => Key::Int(i32::from(t & 0x3f)),
            0x20..=0x3f => Key::Model(crate::value::ModelId(u32::from(t & 0x1f))),
            2 => {
                let z = self.varint() as u32;
                Key::Int(((z >> 1) as i32) ^ -((z & 1) as i32))
            }
            3 => Key::Str(StrId(self.varint() as u32)),
            4 => Key::Model(crate::value::ModelId(self.varint() as u32)),
            5 | 6 => {
                let n = self.varint() as usize;
                let base = self.hs.len();
                for _ in 0..n {
                    let h = self.de();
                    self.hs.push(h);
                }
                let r = {
                    let xs = &self.hs[base..];
                    self.f.intern_key(if t == 5 { Key::Set(xs) } else { Key::Seq(xs) })
                };
                self.hs.truncate(base);
                return r.expect("room in a fresh arena");
            }
            7 => {
                let shape = self.varint() as usize;
                let base = self.fs.len();
                for j in 0..self.shapes[shape].len() {
                    let h = self.de();
                    let n = self.shapes[shape][j];
                    self.fs.push((n, h));
                }
                let r = self.f.intern_key(Key::Record(&self.fs[base..]));
                self.fs.truncate(base);
                return r.expect("room in a fresh arena");
            }
            8 => {
                let n = self.varint() as usize;
                let base = self.kv.len();
                for _ in 0..n {
                    let k = self.de();
                    let x = self.de();
                    self.kv.push((k, x));
                }
                let r = self.f.intern_key(Key::Func(&self.kv[base..]));
                self.kv.truncate(base);
                return r.expect("room in a fresh arena");
            }
            _ => panic!("arena stats: bad tag {t}"),
        };
        let h = self.f.intern_key(k).expect("room in a fresh arena");
        if (0x20..0x80).contains(&t) {
            self.small[t as usize] = Some(h);
        }
        h
    }
}

/// An empty arena of `a`'s shape holding `a`'s strings and model values under the same ids
/// and the four constants, as a per-chunk arena would start
fn fresh_like(a: &InternArena) -> InternArena {
    let mut f = InternArena::empty(a.config());
    f.order = a.order.clone();
    f.next_rank = AtomicU32::new(a.next_rank.load(Relaxed));
    a.strs.with_mem(|ms| {
        for (s, m) in ms.iter().enumerate() {
            for i in 0..m.len {
                let text = &a.strs.entry_at(s, i).value.text;
                let id = f.str_id(text).expect("room for strings");
                debug_assert_eq!(id.0, a.strs.id_at(s, i));
            }
        }
    });
    let nm = a.models.len();
    for i in 0..nm as u32 {
        let name = a.model_name(crate::value::ModelId(i)).to_string();
        f.model_id(&name).expect("room for model values");
    }
    f.consts = Consts {
        fls: f.intern_key(Key::Bool(false)).unwrap(),
        tru: f.intern_key(Key::Bool(true)).unwrap(),
        empty_seq: f.intern_key(Key::Seq(&[])).unwrap(),
        empty_set: f.intern_key(Key::Set(&[])).unwrap(),
    };
    f
}

/// Copies `h` from `a` into `f`, children first, through `memo`: what a copying collector does
fn copy(a: &InternArena, f: &InternArena, memo: &mut HashMap<u32, Handle, Fx>, h: Handle) -> Handle {
    if let Some(&x) = memo.get(&h.0) {
        return x;
    }
    let r = match a.get(h) {
        ArenaVal::Bool(b) => f.intern_bool(*b),
        ArenaVal::Int(i) => f.intern_key(Key::Int(*i)).unwrap(),
        ArenaVal::Str(s) => f.intern_key(Key::Str(*s)).unwrap(),
        ArenaVal::Model(m) => f.intern_key(Key::Model(*m)).unwrap(),
        ArenaVal::Set(xs) | ArenaVal::Seq(xs) => {
            let ys: Vec<Handle> = xs.iter().map(|&x| copy(a, f, memo, x)).collect();
            f.intern_key(if matches!(a.get(h), ArenaVal::Set(_)) { Key::Set(&ys) } else { Key::Seq(&ys) }).unwrap()
        }
        ArenaVal::Record(fs) => {
            let ys: Vec<(StrId, Handle)> = fs.iter().map(|&(n, x)| (n, copy(a, f, memo, x))).collect();
            f.intern_key(Key::Record(&ys)).unwrap()
        }
        ArenaVal::Func(kv) => {
            let ys: Vec<(Handle, Handle)> = kv.iter().map(|&(k, x)| (copy(a, f, memo, k), copy(a, f, memo, x))).collect();
            f.intern_key(Key::Func(&ys)).unwrap()
        }
    };
    memo.insert(h.0, r);
    r
}

/// The level report, one JSON object, for the frontier `inp` describes. Call at a level
/// boundary, while no worker runs
pub fn level(a: &InternArena, inp: &LevelIn<'_>) -> String {
    let t_all = Instant::now();
    let rss = rss_bytes();
    let ic = Instr::open();
    let gen_ptr = GEN.swap(std::ptr::null_mut(), Relaxed);
    // SAFETY: from Box::into_raw in this module; no successor runs now
    let genb: Option<Box<Bits>> = (!gen_ptr.is_null()).then(|| unsafe { Box::from_raw(gen_ptr) });
    let acc = drain();
    let mut run_g = RUN.lock().unwrap();
    let run = run_g.as_mut().expect("arena stats: note_seed before the search");
    let prev: Vec<u32> = run.marks.last().unwrap().1.clone();
    let entry_size = size_of::<OnceLock<Entry<Node>>>() as u64;
    let mut o = String::new();
    write!(
        o,
        "{{\"depth\":{},\"distinct\":{},\"generated\":{},\"width\":{},\"threads\":{},\"words\":{},\"rss\":{rss},\"table_bytes\":{},\"hot_bytes\":{},\"frontier_bytes\":{},\"entry_size\":{entry_size},\"succ_seen\":{}",
        inp.depth, inp.distinct, inp.generated, inp.width, inp.threads, inp.words, inp.table_bytes, inp.hot_bytes, inp.frontier_bytes, acc.succ
    )
    .unwrap();

    let mut cur_lens: Vec<u32> = Vec::new();
    a.vals.with_mem(|ms| {
        let shard_bits = a.vals.shard_bits();
        cur_lens = ms.iter().map(|m| m.len).collect();
        let maxlen = cur_lens.iter().copied().max().unwrap_or(0) as u64;
        let nbits = ((maxlen + 1) << shard_bits).min(1u64 << 32);

        // the live mark: what the next frontier's states reach
        let live = Bits::new(nbits);
        let ((nmark, nroots), mark_instr, mark_s) = counted(&ic, || {
            let mut n = 0u64;
            let mut r = 0u64;
            (inp.each)(&mut |_, hs, _| {
                for &h in hs {
                    r += 1;
                    n += mark(a, &live, h);
                }
            });
            (n, r)
        });
        write!(o, ",\"mark\":{{\"marked\":{nmark},\"roots\":{nroots},\"instr\":{mark_instr},\"secs\":{mark_s:.3}}}").unwrap();

        // one pass over every value
        let mut all = [Tally::default(); 8];
        let mut payload_now = [0u64; 8];
        let mut data_now = [0u64; 8];
        let mut elems = [0u64; 8];
        let mut heap_b = 0u64; // records' payload as handles only (shape id in the entry)
        let mut rec_by_fields: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
        let mut set_by_size = [(0u64, 0u64); 8];
        let mut func_by_len: BTreeMap<u64, u64> = BTreeMap::new();
        let mut seq_by_len: BTreeMap<u64, u64> = BTreeMap::new();
        let mut shape_count: HashMap<Vec<StrId>, u64> = HashMap::new();
        let mut seed_t = [Tally::default(); 8];
        let mut live_t = [Tally::default(); 8]; // frontier-reachable, not seed
        let mut kept_t = [Tally::default(); 8]; // seed or frontier-reachable
        let mut kept_data = 0u64; // the kept values' exact data bytes
        let mut kept_heap_b = 0u64;
        let mut born_t = [Tally::default(); 8];
        let mut born_phase = [Tally::default(); 5];
        // of the values born this level: [0] the frontier reaches, [1] only a generated
        // successor reaches, [2] none does; by phase and by kind
        let mut cls_phase = [[Tally::default(); 5]; 3];
        let mut cls_kind = [[Tally::default(); 8]; 3];
        // live values by the depth they were born at (seed: 0)
        let mut live_age: BTreeMap<u64, Tally> = BTreeMap::new();
        let mut gen_marked = 0u64;
        for (s, m) in ms.iter().enumerate() {
            let mut k = 0usize; // the boundary the value was born before
            for i in 0..m.len {
                while k < run.marks.len() && i >= run.marks[k].1[s] {
                    k += 1;
                }
                let e = a.vals.entry_at(s, i);
                let v = &e.value.val;
                let kd = kind(v);
                let (hp, data, n) = payload(v);
                let bytes = entry_size + hp;
                all[kd].add(bytes);
                payload_now[kd] += hp;
                data_now[kd] += data;
                elems[kd] += n;
                let hb = if let ArenaVal::Record(fs) = v {
                    let e = rec_by_fields.entry(fs.len() as u64).or_default();
                    e.0 += 1;
                    e.1 += hp;
                    *shape_count.entry(fs.iter().map(|f| f.0).collect()).or_default() += 1;
                    chunk(4 * fs.len() as u64)
                } else {
                    hp
                };
                heap_b += hb;
                match v {
                    ArenaVal::Set(xs) => {
                        let b = set_bucket(xs.len() as u64);
                        set_by_size[b].0 += 1;
                        set_by_size[b].1 += hp;
                    }
                    ArenaVal::Func(kv) => *func_by_len.entry(kv.len() as u64).or_default() += 1,
                    ArenaVal::Seq(xs) => *seq_by_len.entry(xs.len() as u64).or_default() += 1,
                    _ => {}
                }
                let h = a.vals.id_at(s, i);
                let is_seed = i < run.seed_lens[s];
                let is_live = live.get(h);
                if is_seed {
                    seed_t[kd].add(bytes);
                } else if is_live {
                    live_t[kd].add(bytes);
                }
                if is_seed || is_live {
                    kept_t[kd].add(bytes);
                    kept_data += data;
                    kept_heap_b += hb;
                    let born = if k == 0 { 0 } else if k < run.marks.len() { run.marks[k].0 } else { inp.depth };
                    live_age.entry(born).or_default().add(bytes);
                }
                let gm = genb.as_ref().is_some_and(|g| g.get(h));
                if gm {
                    gen_marked += 1;
                }
                if i >= prev[s] {
                    let ph = (m.tags.get(i as usize).copied().unwrap_or(PH_OTHER) as usize).min(4);
                    born_t[kd].add(bytes);
                    born_phase[ph].add(bytes);
                    let c = if is_live { 0 } else if gm { 1 } else { 2 };
                    cls_phase[c][ph].add(bytes);
                    cls_kind[c][kd].add(bytes);
                }
            }
        }
        drop(live);

        // the table's own memory
        let index_b: u64 = ms.iter().map(|m| m.slots as u64 * 8).sum();
        let retired_b: u64 = ms.iter().map(|m| m.retired as u64 * 8).sum();
        let bucket_cap: u64 = ms.iter().map(|m| m.bucket_cap as u64).sum();
        let used: u64 = cur_lens.iter().map(|&x| u64::from(x)).sum();
        let tags_b: u64 = ms.iter().map(|m| m.tags_cap as u64).sum();
        write!(
            o,
            ",\"vals\":{{\"n\":{used},\"bucket_cap\":{bucket_cap},\"entry_alloc\":{},\"index\":{index_b},\"retired\":{retired_b},\"tags\":{tags_b},\"gen_bits_bytes\":{},\"gen_marked\":{gen_marked}",
            bucket_cap * entry_size,
            genb.as_ref().map_or(0, |_| nbits / 8)
        )
        .unwrap();
        o.push_str(",\"payload\":{");
        for k in 0..8 {
            write!(o, "{}\"{}\":[{},{},{}]", if k > 0 { "," } else { "" }, KINDS[k], payload_now[k], data_now[k], elems[k]).unwrap();
        }
        write!(o, "}},\"heap_b\":{heap_b}").unwrap();
        o.push('}');
        o.push(',');
        tally_json(&mut o, "all", &all);
        o.push_str(",\"rec_by_fields\":{");
        for (j, (f, (n, b))) in rec_by_fields.iter().enumerate() {
            write!(o, "{}\"{f}\":[{n},{b}]", if j > 0 { "," } else { "" }).unwrap();
        }
        o.push_str("},\"set_by_size\":{");
        for (j, (n, b)) in set_by_size.iter().enumerate() {
            write!(o, "{}\"{}\":[{n},{b}]", if j > 0 { "," } else { "" }, SET_BUCKETS[j]).unwrap();
        }
        o.push_str("},\"func_by_len\":{");
        for (j, (l, n)) in func_by_len.iter().enumerate() {
            write!(o, "{}\"{l}\":{n}", if j > 0 { "," } else { "" }).unwrap();
        }
        o.push_str("},\"seq_by_len\":{");
        for (j, (l, n)) in seq_by_len.iter().take(40).enumerate() {
            write!(o, "{}\"{l}\":{n}", if j > 0 { "," } else { "" }).unwrap();
        }
        let mut top: Vec<(&Vec<StrId>, &u64)> = shape_count.iter().collect();
        top.sort_by(|x, y| y.1.cmp(x.1));
        write!(o, "}},\"shapes\":{{\"distinct\":{},\"top\":[", shape_count.len()).unwrap();
        for (j, (names, n)) in top.iter().take(12).enumerate() {
            let ns: Vec<String> = names.iter().map(|s| a.str(*s).to_string()).collect();
            write!(o, "{}[{n},\"{}\"]", if j > 0 { "," } else { "" }, ns.join(" ")).unwrap();
        }
        o.push_str("]},");
        tally_json(&mut o, "seed", &seed_t);
        o.push(',');
        tally_json(&mut o, "live", &live_t);
        o.push(',');
        tally_json(&mut o, "kept", &kept_t);
        write!(o, ",\"kept_data\":{kept_data},\"kept_heap_b\":{kept_heap_b}").unwrap();
        o.push(',');
        tally_json(&mut o, "born", &born_t);
        o.push_str(",\"born_phase\":{");
        for p in 0..5 {
            write!(o, "{}\"{}\":[{},{}]", if p > 0 { "," } else { "" }, PHASES[p], born_phase[p].n, born_phase[p].bytes).unwrap();
        }
        o.push_str("},\"born_class\":{");
        for (c, name) in ["frontier", "dup_only", "none"].iter().enumerate() {
            write!(o, "{}\"{name}\":{{\"phase\":{{", if c > 0 { "," } else { "" }).unwrap();
            for p in 0..5 {
                write!(o, "{}\"{}\":[{},{}]", if p > 0 { "," } else { "" }, PHASES[p], cls_phase[c][p].n, cls_phase[c][p].bytes).unwrap();
            }
            o.push_str("},");
            tally_json(&mut o, "kind", &cls_kind[c]);
            o.push('}');
        }
        o.push_str("},\"live_age\":{");
        for (j, (d, t)) in live_age.iter().enumerate() {
            write!(o, "{}\"{d}\":[{},{}]", if j > 0 { "," } else { "" }, t.n, t.bytes).unwrap();
        }
        o.push('}');
    });
    drop(genb);

    // the strings and model values
    let (sn, s_alloc, s_heap, s_index) = a.strs.with_mem(|ms| {
        let es = size_of::<OnceLock<Entry<crate::arena::Named>>>() as u64;
        let mut heapb = 0u64;
        for (s, m) in ms.iter().enumerate() {
            for i in 0..m.len {
                heapb += heap(a.strs.entry_at(s, i).value.text.as_bytes());
            }
        }
        (
            ms.iter().map(|m| u64::from(m.len)).sum::<u64>(),
            ms.iter().map(|m| m.bucket_cap as u64).sum::<u64>() * es,
            heapb,
            ms.iter().map(|m| (m.slots + m.retired) as u64 * 8).sum::<u64>(),
        )
    });
    write!(o, ",\"strs\":{{\"n\":{sn},\"entry_alloc\":{s_alloc},\"heap\":{s_heap},\"index\":{s_index}}},\"models\":{}", a.models.len()).unwrap();

    // what changed values share with the parent's
    o.push_str(",\"share\":{");
    for (v, va) in acc.vars.iter().enumerate() {
        let name = inp.vars.get(v).map_or("?", String::as_str);
        write!(
            o,
            "{}\"{name}\":{{\"marked\":{},\"changed\":{},\"ch_child\":{},\"ch_parent\":{},\"ch_shared\":{},\"first\":{},\"f_child\":{},\"f_parent\":{},\"f_shared\":{},\"f_added\":{:?},\"f_removed\":{:?}}}",
            if v > 0 { "," } else { "" },
            va.marked, va.changed, va.ch_child, va.ch_parent, va.ch_shared, va.first, va.f_child, va.f_parent, va.f_shared, va.f_added, va.f_removed
        )
        .unwrap();
    }
    o.push('}');

    // a serialized frontier: whole blocks spread over the level
    let nblocks = inp.width.div_ceil(1024).max(1);
    let want_blocks = inp.sample_states.div_ceil(1024).max(1);
    let every = nblocks.div_ceil(want_blocks).max(1) as usize;
    let mut blocks: Vec<(Vec<u8>, Vec<u64>, Vec<Handle>, u64)> = Vec::new(); // bytes, content hashes, roots, states
    let mut packed_words: Vec<u8> = Vec::new();
    let mut packed_blocks: Vec<Vec<u8>> = Vec::new();
    // the sampled blocks' roots first, uncounted, so the count below is the serializer's alone
    // and not also the walk over the rest of the frontier
    let mut picked: Vec<(usize, Vec<Handle>)> = Vec::new();
    {
        let mut cur_b = usize::MAX;
        (inp.each)(&mut |b, hs, ws| {
            if b % every != 0 {
                return;
            }
            if b != cur_b {
                cur_b = b;
                picked.push((b, Vec::new()));
                if !packed_words.is_empty() {
                    packed_blocks.push(std::mem::take(&mut packed_words));
                }
            }
            picked.last_mut().unwrap().1.extend(hs.iter().map(|&h| Handle(h)));
            // the packed words besides the handles, zeroed where handles sit
            for (w, &x) in ws.iter().enumerate() {
                let mut x = x;
                for &(hw, off) in inp.handle_pos {
                    if hw == w {
                        x &= !(0xffff_ffffu64 << off);
                    }
                }
                packed_words.extend_from_slice(&x.to_le_bytes());
            }
        });
        if !packed_words.is_empty() {
            packed_blocks.push(std::mem::take(&mut packed_words));
        }
    }
    let per_state = inp.vars.len().max(1);
    let ((), ser_instr, ser_s) = counted(&ic, || {
        for (_, hs) in &picked {
            let mut blk = (Vec::new(), Vec::new(), Vec::with_capacity(hs.len()), 0u64);
            for st in hs.chunks(per_state) {
                for &h in st {
                    ser(a, run, h, &mut blk.0);
                    blk.2.push(h);
                }
                blk.3 += 1;
            }
            blocks.push(blk);
        }
    });
    let states: u64 = blocks.iter().map(|b| b.3).sum();
    let raw: u64 = blocks.iter().map(|b| b.0.len() as u64).sum();
    // the values only, and the values with the other words, packed per block
    let (mut z3, mut z9, mut zw3, mut zw9, mut w3) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for (j, b) in blocks.iter().enumerate() {
        z3 += (inp.zstd)(&b.0, 3) as u64;
        z9 += (inp.zstd)(&b.0, 9) as u64;
        if let Some(pw) = packed_blocks.get(j) {
            let mut both = b.0.clone();
            both.extend_from_slice(pw);
            zw3 += (inp.zstd)(&both, 3) as u64;
            zw9 += (inp.zstd)(&both, 9) as u64;
            w3 += (inp.zstd)(pw, 3) as u64;
        }
    }
    write!(
        o,
        ",\"ser\":{{\"every\":{every},\"blocks\":{},\"states\":{states},\"raw\":{raw},\"zstd3\":{z3},\"zstd9\":{z9},\"words_zstd3\":{w3},\"with_words_zstd3\":{zw3},\"with_words_zstd9\":{zw9},\"ser_instr\":{ser_instr},\"ser_secs\":{ser_s:.3},\"shapes\":{}",
        blocks.len(),
        run.shapes_rev.len()
    )
    .unwrap();
    // each block read back into a fresh arena, as a per-chunk arena would; the content hashes
    // check the round trip
    let (mut mk_instr, mut de_instr, mut de_s, mut chunk_vals, mut bad) = (0u64, 0u64, 0.0f64, 0u64, 0u64);
    let mut chunk_bytes = 0u64;
    let shapes_rev = run.shapes_rev.clone();
    for b in blocks.iter_mut() {
        b.1 = b.2.iter().map(|&h| a.content_hash(h)).collect();
        let (f, i1, _) = counted(&ic, || fresh_like(a));
        mk_instr += i1;
        let base = f.len() as u64;
        let (roots, i2, s2) = counted(&ic, || {
            let mut d = De { f: &f, buf: &b.0, pos: 0, shapes: &shapes_rev, hs: Vec::new(), fs: Vec::new(), kv: Vec::new(), small: [None; 128] };
            let mut roots = Vec::with_capacity(b.2.len());
            while d.pos < b.0.len() {
                roots.push(d.de());
            }
            roots
        });
        de_instr += i2;
        de_s += s2;
        chunk_vals += f.len() as u64 - base;
        bad += roots.len().abs_diff(b.1.len()) as u64;
        bad += roots.iter().zip(&b.1).filter(|(h, c)| f.content_hash(**h) != **c).count() as u64;
        chunk_bytes += f.vals.with_mem(|ms| {
            let mut t = 0u64;
            for (s, m) in ms.iter().enumerate() {
                for i in 0..m.len {
                    t += entry_size + payload(&f.vals.entry_at(s, i).value.val).0;
                }
            }
            t
        });
    }
    write!(o, ",\"fresh_instr\":{mk_instr},\"reintern_instr\":{de_instr},\"reintern_secs\":{de_s:.3},\"chunk_vals\":{chunk_vals},\"chunk_bytes\":{chunk_bytes},\"roundtrip_bad\":{bad}").unwrap();
    // a copying collector's work on the same states: each value copied once, children first
    let (copied, copy_instr, copy_s) = {
        let f = fresh_like(a);
        let base = f.len();
        let mut memo: HashMap<u32, Handle, Fx> = HashMap::default();
        let ((), i, s) = counted(&ic, || {
            for b in &blocks {
                for &h in &b.2 {
                    copy(a, &f, &mut memo, h);
                }
            }
        });
        ((f.len() - base) as u64, i, s)
    };
    write!(o, ",\"copied\":{copied},\"copy_instr\":{copy_instr},\"copy_secs\":{copy_s:.3}}}").unwrap();

    // the next level's successor hook
    if let Some(st) = LEVEL_START.get() {
        for (x, &l) in st.iter().zip(&cur_lens) {
            x.store(l, Relaxed);
        }
    }
    run.marks.push((inp.depth, cur_lens));
    let fresh = Box::into_raw(Box::new(Bits::new(1u64 << 32)));
    GEN.store(fresh, Relaxed);
    write!(o, ",\"stats_secs\":{:.3},\"counter\":{}}}", t_all.elapsed().as_secs_f64(), ic.is_some()).unwrap();
    o
}

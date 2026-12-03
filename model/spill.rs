//! The spill tier (`--spill`), which lets a compact-set search outgrow the compact set and its
//! frontier buffers. The compact set becomes the hot tier of the visited set: when it fills,
//! its keys move into sorted runs of fingerprints in host memory or in files, and the frontier
//! lives as chunks in host memory or in files. One level loop (`search`) drives any `Engine`
//! (the host's CPU twins of the kernels, its cudarc kernels, or the in-process CUDA backend's
//! kernels), so the CPU tests exercise the loop the GPU runs. docs/architecture.md, "Spilling
//! to host memory and disk", has the design
//!
//! The file knows no model: a `Shape` gives it the state width, Init's states and how to turn
//! a level's errors into the run's error, and an engine hands it states as packed words with
//! their fingerprints. It is shared by path, as model/cset.rs is, so the includer provides at
//! its crate root:
//! - `mod cset`, model/cset.rs
//! - `eyre`, the eyre crate or a re-export of it (`use color_eyre::eyre;` or `pub use eyre;`),
//!   for `crate::eyre::{Report, Result, bail, eyre}`
//! - the `serde_json` dependency
//!
//! It uses nothing else outside std, and declares no file modules of its own, since those would
//! resolve against the includer's directory

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};

use self::pio::FileExt;
use crate::cset;
use crate::eyre::{Result, bail, eyre};

/// Load past which the hot tier is flushed before a batch goes in; the compact set is designed
/// for 0.9, so inserts below this rarely find their buckets full
const FLUSH_LOAD: f64 = 0.85;
/// Keys a file run's fence index covers per entry: 4 KiB blocks, so a sparse batch reads a
/// page per query and the index takes 1/512 of the run
const FENCE: usize = 512;
/// Most fence blocks one read of a file run covers: 4 MiB
const READ_BLOCKS: usize = 1024;
/// Least work, in items, worth a thread of its own
const PER_THREAD: usize = 4096;
/// Fewest keys in a flush piece
const MIN_PIECE: u64 = 1 << 16;
/// Fewest misses in a batch: each batch reads the blocks of the file runs its queries hit, so
/// tiny batches would read a page per query
const MIN_BATCH: usize = 1 << 16;

/// Positioned reads and writes, which take the offset with each call and so let the tier's
/// threads share one file without a shared cursor. Unix has them in std; Windows has
/// `seek_read` and `seek_write`, which may stop short, so they are looped here
mod pio {
    #[cfg(unix)]
    pub use std::os::unix::fs::FileExt;

    #[cfg(windows)]
    pub use self::windows::FileExt;

    #[cfg(windows)]
    mod windows {
        use std::fs::File;
        use std::io::{Error, ErrorKind, Result};
        use std::os::windows::fs::FileExt as _;

        /// The part of Unix's `FileExt` the spill tier uses
        pub trait FileExt {
            /// Fills `buf` from the file starting at `offset`
            fn read_exact_at(&self, buf: &mut [u8], offset: u64) -> Result<()>;
            /// Writes all of `buf` into the file starting at `offset`
            fn write_all_at(&self, buf: &[u8], offset: u64) -> Result<()>;
        }

        impl FileExt for File {
            fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> Result<()> {
                while !buf.is_empty() {
                    match self.seek_read(buf, offset) {
                        Ok(0) => return Err(Error::new(ErrorKind::UnexpectedEof, "failed to fill whole buffer")),
                        Ok(n) => {
                            buf = &mut buf[n..];
                            offset += n as u64;
                        }
                        Err(e) if e.kind() == ErrorKind::Interrupted => {}
                        Err(e) => return Err(e),
                    }
                }
                Ok(())
            }

            fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> Result<()> {
                while !buf.is_empty() {
                    match self.seek_write(buf, offset) {
                        Ok(0) => return Err(Error::new(ErrorKind::WriteZero, "failed to write whole buffer")),
                        Ok(n) => {
                            buf = &buf[n..];
                            offset += n as u64;
                        }
                        Err(e) if e.kind() == ErrorKind::Interrupted => {}
                        Err(e) => return Err(e),
                    }
                }
                Ok(())
            }
        }
    }
}

/// Where the tier keeps what it spills, and how much of it may stay in host memory
#[derive(Clone, Debug)]
pub struct Config {
    pub dir: PathBuf,
    /// Bytes of runs and frontier chunks host memory may hold
    pub ram: u64,
}

/// What `search` needs of the model, known at run time
pub struct Shape<'a> {
    /// Words a packed state takes
    pub w: usize,
    /// Init's states, packed, as the seed expansion takes them
    pub init: &'a [u64],
    /// Init's states counted as generated, including those the CONSTRAINT rejects
    pub init_generated: u64,
    /// Turns a level's error bits and failed-invariant code (0 for none) into the run's error,
    /// or Ok when they stop nothing
    pub check: &'a dyn Fn(u64, u32) -> Result<()>,
    /// The error bit `check` reads as a level table or candidate buffer too small for one
    /// state's successors
    pub table_full: u64,
    /// The failures of Init's states CONSTRAINT prunes, which no expansion sees: the model
    /// decides them when it is generated, and as in TLC they still fail the run, even when
    /// every initial state is pruned
    pub init_faults: Faults,
}

/// The totals a search reached, as the summaries and checkpoints report them
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpillTotals {
    pub gen_all: u64,
    pub gen_in: u64,
    pub distinct: u64,
    pub depth: u64,
    pub widest: u64,
}

/// The failure a level reports when several states fail: the lowest code, so a false
/// invariant beats an evaluation error and earlier invariants in the cfg beat later ones,
/// whichever thread saw them
pub fn first_failure(a: u32, b: u32) -> u32 {
    match (a, b) {
        (0, x) | (x, 0) => x,
        (a, b) => a.min(b),
    }
}

/// Errors a search step found: error bits and the lowest failed-invariant code, or 0
#[derive(Clone, Copy, Debug, Default)]
pub struct Faults {
    pub err: u64,
    pub inv: u32,
}

impl Faults {
    pub fn add(&mut self, f: Faults) {
        self.err |= f.err;
        self.inv = first_failure(self.inv, f.inv);
    }
}

/// What an engine counted while expanding one chunk, with its errors split by where they were
/// found: the CPU engine checks invariants on the states the expansion reached, while the
/// GPU's expand kernel checks them itself, so on the GPU they are expansion errors. A level
/// reports them together
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub gen_all: u64,
    pub gen_in: u64,
    /// Found expanding the chunk's states
    pub expand: Faults,
    /// Found checking the states the expansion reached that the hot tier lacks
    pub reached: Faults,
}

impl Counts {
    fn add(&mut self, c: Counts) {
        self.gen_all += c.gen_all;
        self.gen_in += c.gen_in;
        self.expand.add(c.expand);
        self.reached.add(c.reached);
    }
}

/// How expanding one chunk went
pub enum Expanded {
    Done(Counts),
    /// The level table or the candidate buffer overflowed: the engine kept nothing of the
    /// chunk, counted nothing and cleared the level table, so the chunk can run again in parts.
    /// It carries the spec's errors (deadlock, an encoding overflow, a failed invariant) the
    /// expansion had already found, which a span of one state, unable to run again, reports
    /// before the overflow
    Overflow(Faults),
}

/// Candidates the hot tier lacks, packed W words a state, with their fingerprints
#[derive(Default)]
pub struct Misses {
    pub words: Vec<u64>,
    pub fps: Vec<u64>,
}

/// The device side of the search: the hot tier, the level table and the kernels (or their CPU
/// twins). States go in and out packed, as many words each as the `Shape` the search runs
/// with says
pub trait Engine {
    /// States a frontier chunk holds
    fn chunk(&self) -> usize;
    /// The hot tier's geometry
    fn geo(&self) -> cset::Geo;
    /// Expands the states `words` holds (Init's states, put through the emit site, with
    /// `seed`), removes duplicates within the level and appends to `out` those the hot tier
    /// lacks, with their invariants checked
    fn expand(&mut self, words: &[u64], seed: bool, out: &mut Misses) -> Result<Expanded>;
    /// Clears the level table
    fn end_level(&mut self) -> Result<()>;
    /// Adds states the hot tier lacks, all distinct, to it; the number that found no entry
    fn insert(&mut self, words: &[u64], fps: &[u64]) -> Result<u64>;
    /// Calls `f` with every key in the hot tier, in pieces of at most `piece` keys, then
    /// empties it
    fn flush_hot(&mut self, piece: u64, f: &mut dyn FnMut(Vec<u64>) -> Result<()>) -> Result<()>;
}

/// Saving a search at level boundaries and resuming one, which the includer's checkpoint
/// format provides
pub trait Checkpoints {
    /// The saved search to resume from, once
    fn take_resume(&mut self) -> Option<Box<dyn Resume>>;
    /// At the boundary before the level at `tot.depth` expands: saves when it is time to,
    /// writing the visited set and the frontier through `write`. True when the run should stop
    /// here, paused
    fn boundary(&mut self, tot: &SpillTotals, write: &mut dyn FnMut(&mut dyn Save) -> Result<()>) -> Result<bool>;
}

/// A saved search being resumed
pub trait Resume {
    /// The totals it had reached
    fn totals(&self) -> SpillTotals;
    /// Each segment of its visited set: the keys it holds when they are distinct and in
    /// ascending order, as a run's are, else None
    fn segments(&self) -> Vec<Option<u64>>;
    /// Calls `f` with the fingerprints of segment `i`, in blocks, decoded across `threads`
    fn read_keys(&self, i: usize, threads: usize, f: &mut dyn FnMut(&[u64]) -> Result<()>) -> Result<()>;
    /// Calls `f` with the frontier's states, packed `w` words each, in blocks of whole states
    fn read_frontier(&self, w: usize, f: &mut dyn FnMut(&[u64]) -> Result<()>) -> Result<()>;
}

/// A checkpoint being written
pub trait Save {
    /// Writes a segment of the visited set holding distinct keys in ascending order, as `f`
    /// puts them
    fn sorted(&mut self, f: &mut dyn FnMut(&mut dyn Put) -> Result<()>) -> Result<()>;
    /// Writes the next level's states, packed `w` words each, as `f` puts them
    fn frontier(&mut self, w: usize, f: &mut dyn FnMut(&mut dyn Put) -> Result<()>) -> Result<()>;
}

/// One file of a checkpoint being written
pub trait Put {
    /// Appends `words`
    fn put(&mut self, words: &[u64]) -> Result<()>;
}

/// Counters a spilling run reports
#[derive(Default, Debug)]
struct Stats {
    flushes: u64,
    merges: u64,
    runs_max: usize,
    file_runs: u64,
    file_chunks: u64,
    bytes_written: u64,
    bytes_read: u64,
    batches: u64,
    queries: u64,
    found_in_runs: u64,
    reruns: u64,
    peak_ram: u64,
}

/// A sorted, duplicate-free array of fingerprints
struct Run {
    len: u64,
    at: Place,
}

enum Place {
    Ram(Vec<u64>),
    /// An unlinked file and the first key of every `FENCE` keys
    File {
        file: File,
        fence: Vec<u64>,
    },
}

/// A frontier chunk of packed states
enum Chunk {
    Ram(Vec<u64>),
    /// This many words at this byte offset of the frontier's file
    File {
        at: u64,
        words: usize,
    },
}

/// The spilled runs and frontier chunks, and the host memory they take
pub struct Store {
    /// A directory of this run's own inside `--spill`'s, removed on drop
    dir: PathBuf,
    budget: u64,
    used: u64,
    seq: u64,
    runs: Vec<Run>,
    threads: usize,
    stats: Stats,
}

impl Drop for Store {
    fn drop(&mut self) {
        // every file is unlinked once written, so only the empty directory is left; Windows
        // keeps an unlinked file in the directory until its last handle closes, so the runs'
        // files close first
        self.runs.clear();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The bytes of `w`, in native order
pub fn as_bytes(w: &[u64]) -> &[u8] {
    // SAFETY: any u64 is 8 initialized bytes, and u8 has alignment 1
    unsafe { std::slice::from_raw_parts(w.as_ptr().cast(), std::mem::size_of_val(w)) }
}

/// The bytes of `w`, in native order, to fill
pub fn as_bytes_mut(w: &mut [u64]) -> &mut [u8] {
    // SAFETY: as in `as_bytes`, and every byte pattern is a valid u64
    unsafe { std::slice::from_raw_parts_mut(w.as_mut_ptr().cast(), std::mem::size_of_val(w)) }
}

impl Store {
    /// A store in a new directory of its own under `cfg.dir`, sorting and looking up across
    /// `threads`
    pub fn new(cfg: &Config, threads: usize) -> Result<Self> {
        std::fs::create_dir_all(&cfg.dir).map_err(|e| eyre!("--spill {}: {e}", cfg.dir.display()))?;
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let dir = cfg.dir.join(format!("warpspec-spill-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&dir).map_err(|e| eyre!("--spill {}: {e}", dir.display()))?;
        Ok(Self { dir, budget: cfg.ram, used: 0, seq: 0, runs: Vec::new(), threads: threads.max(1), stats: Stats::default() })
    }

    /// Takes `bytes` of the host-memory budget if it has room
    fn reserve(&mut self, bytes: u64) -> bool {
        if self.used + bytes > self.budget {
            return false;
        }

        self.used += bytes;
        self.stats.peak_ram = self.stats.peak_ram.max(self.used);
        true
    }

    /// A new file in the directory, unlinked at once so nothing outlives the process
    fn file(&mut self) -> Result<File> {
        let path = self.dir.join(format!("{}.bin", self.seq));
        self.seq += 1;
        let file = OpenOptions::new().read(true).write(true).create_new(true).open(&path).map_err(|e| eyre!("{}: {e}", path.display()))?;
        std::fs::remove_file(&path)?;
        Ok(file)
    }

    /// Keeps a frontier chunk in host memory while the budget allows, else appends it to the
    /// frontier's file, opened on first use
    fn put_chunk(&mut self, mut words: Vec<u64>, file: &mut Option<(File, u64)>) -> Result<Chunk> {
        // the budget counts what the chunk holds, so it may keep no spare capacity
        words.shrink_to_fit();
        if self.reserve(words.len() as u64 * 8) {
            return Ok(Chunk::Ram(words));
        }

        if file.is_none() {
            *file = Some((self.file()?, 0));
        }

        let (f, end) = file.as_mut().expect("opened above");
        let at = *end;
        f.write_all_at(as_bytes(&words), at)?;
        *end += words.len() as u64 * 8;
        self.stats.file_chunks += 1;
        self.stats.bytes_written += words.len() as u64 * 8;
        Ok(Chunk::File { at, words: words.len() })
    }

    fn take_chunk(&mut self, c: Chunk, file: &Option<(File, u64)>) -> Result<Vec<u64>> {
        match c {
            Chunk::Ram(w) => {
                self.used -= w.len() as u64 * 8;
                Ok(w)
            }
            Chunk::File { at, words } => {
                let (f, _) = file.as_ref().expect("a chunk in a file has its frontier's file");
                let mut w = vec![0u64; words];
                f.read_exact_at(as_bytes_mut(&mut w), at)?;
                self.stats.bytes_read += words as u64 * 8;
                Ok(w)
            }
        }
    }

    /// Adds a sorted, duplicate-free run, then merges the last two runs while the newer is at
    /// least half the size of the older, so there are O(log n) runs
    fn add_run(&mut self, keys: Vec<u64>) -> Result<()> {
        if keys.is_empty() {
            return Ok(());
        }

        let mut w = self.writer(keys.len() as u64)?;
        match &mut w {
            // the keys are in memory already, so keep the vector rather than copy it
            Writer::Ram(v, _) => *v = keys,
            Writer::File { .. } => {
                for &k in &keys {
                    w.push(k)?;
                }
            }
        }

        let run = self.finish(w)?;
        self.push_run(run)
    }

    /// Adds a finished run, then merges as `add_run` describes
    fn push_run(&mut self, run: Run) -> Result<()> {
        self.runs.push(run);
        while let [.., a, b] = self.runs.as_slice()
            && b.len * 2 >= a.len
        {
            let b = self.runs.pop().expect("two runs");
            let a = self.runs.pop().expect("two runs");
            let m = self.merge(a, b)?;
            self.runs.push(m);
        }

        self.stats.runs_max = self.stats.runs_max.max(self.runs.len());
        Ok(())
    }

    /// Where a run of at most `bound` keys goes: host memory while the budget allows
    fn writer(&mut self, bound: u64) -> Result<Writer> {
        if self.reserve(bound * 8) {
            return Ok(Writer::Ram(Vec::with_capacity(bound as usize), bound));
        }

        let file = self.file()?;
        let out = BufWriter::with_capacity(1 << 20, file.try_clone()?);
        // the fence index is in host memory while the run is written, beside its inputs'
        let fence = bound.div_ceil(FENCE as u64);
        self.used += fence * 8;
        self.stats.peak_ram = self.stats.peak_ram.max(self.used);
        Ok(Writer::File { file, out, fence: Vec::with_capacity(fence as usize), bound: fence, len: 0 })
    }

    fn finish(&mut self, w: Writer) -> Result<Run> {
        match w {
            Writer::Ram(mut v, bound) => {
                // the reservation was for the bound; give back what merging dropped
                self.used -= (bound - v.len() as u64) * 8;
                v.shrink_to_fit();
                Ok(Run { len: v.len() as u64, at: Place::Ram(v) })
            }
            Writer::File { file, mut out, mut fence, bound, len } => {
                out.flush()?;
                drop(out);
                // a file run's fence index stays in host memory, 8 bytes per 512 keys, so the
                // budget counts it even past its limit; give back what merging dropped
                fence.shrink_to_fit();
                self.used -= (bound - fence.len() as u64) * 8;
                self.stats.file_runs += 1;
                self.stats.bytes_written += len * 8;
                Ok(Run { len, at: Place::File { file, fence } })
            }
        }
    }

    /// One run holding the keys of both, each once
    fn merge(&mut self, a: Run, b: Run) -> Result<Run> {
        self.stats.merges += 1;
        let mut w = self.writer(a.len + b.len)?;
        let (mut ra, mut rb) = (Reader::new(&a), Reader::new(&b));
        let (mut x, mut y) = (ra.next()?, rb.next()?);
        let mut last = None;
        loop {
            let k = match (x, y) {
                (Some(p), Some(q)) if p <= q => {
                    x = ra.next()?;
                    p
                }
                (_, Some(q)) => {
                    y = rb.next()?;
                    q
                }
                (Some(p), None) => {
                    x = ra.next()?;
                    p
                }
                (None, None) => break,
            };
            if last != Some(k) {
                w.push(k)?;
                last = Some(k);
            }
        }

        self.stats.bytes_read += ra.bytes() + rb.bytes();
        self.free(a);
        self.free(b);
        self.finish(w)
    }

    fn free(&mut self, r: Run) {
        self.used -= match &r.at {
            Place::Ram(v) => v.len(),
            Place::File { fence, .. } => fence.len(),
        } as u64
            * 8;
    }

    /// Which of `queries` (sorted, distinct) some run holds
    fn lookup(&mut self, queries: &[u64]) -> Result<Vec<bool>> {
        let mut found = vec![false; queries.len()];
        if queries.is_empty() {
            return Ok(found);
        }

        let part = queries.len().div_ceil(workers(queries.len(), self.threads));
        let runs = &self.runs;
        // runs in host memory first, then files newest first, the newer being smaller; each
        // run skips the queries an earlier one holds, so a hit costs no further reads
        let order: Vec<&Run> = runs.iter().filter(|r| matches!(r.at, Place::Ram(_))).chain(runs.iter().rev().filter(|r| matches!(r.at, Place::File { .. }))).collect();
        let mark = |q: &[u64], f: &mut [bool]| order.iter().try_fold(0, |n, r| Ok::<u64, crate::eyre::Report>(n + r.mark(q, f)?));
        let read: Vec<Result<u64>> = if part == queries.len() {
            vec![mark(queries, &mut found)]
        } else {
            std::thread::scope(|sc| {
                let hs: Vec<_> = queries.chunks(part).zip(found.chunks_mut(part)).map(|(q, f)| sc.spawn(move || mark(q, f))).collect();
                hs.into_iter().map(|h| h.join().expect("lookup worker panicked")).collect()
            })
        };
        for r in read {
            self.stats.bytes_read += r?;
        }

        self.stats.queries += queries.len() as u64;
        self.stats.found_in_runs += found.iter().filter(|&&f| f).count() as u64;
        Ok(found)
    }

    /// Saves every run as a sorted segment of a checkpoint
    fn save_runs(&self, st: &mut dyn Save) -> Result<()> {
        for r in &self.runs {
            st.sorted(&mut |out| match &r.at {
                Place::Ram(keys) => out.put(keys),
                Place::File { file, .. } => {
                    let mut buf = Vec::new();
                    let mut at = 0;
                    while at < r.len {
                        let n = (r.len - at).min(1 << 20) as usize;
                        buf.resize(n, 0);
                        file.read_exact_at(as_bytes_mut(&mut buf), at * 8)?;
                        out.put(&buf)?;
                        at += n as u64;
                    }

                    Ok(())
                }
            })?;
        }

        Ok(())
    }

    /// Restores a checkpoint's visited set as runs: a sorted segment becomes a run as it is,
    /// and an unsorted one is sorted in pieces of `piece` keys, as a flush sorts the hot tier
    fn restore_runs(&mut self, l: &dyn Resume, piece: u64) -> Result<()> {
        let threads = self.threads;
        for (i, sorted) in l.segments().into_iter().enumerate() {
            if let Some(keys) = sorted {
                let mut w = self.writer(keys)?;
                l.read_keys(i, threads, &mut |keys| keys.iter().try_for_each(|&k| w.push(k)))?;
                let run = self.finish(w)?;
                self.push_run(run)?;
                continue;
            }

            let mut buf = Vec::new();
            l.read_keys(i, threads, &mut |keys| {
                buf.extend_from_slice(keys);
                if buf.len() as u64 >= piece {
                    let mut keys = std::mem::take(&mut buf);
                    par_sort(&mut keys, |&k| k, threads);
                    keys.dedup();
                    self.add_run(keys)?;
                }

                Ok(())
            })?;
            par_sort(&mut buf, |&k| k, threads);
            buf.dedup();
            self.add_run(buf)?;
        }

        Ok(())
    }

    fn report(&self) -> Value {
        let s = &self.stats;
        let (mut ram_keys, mut file_keys) = (0, 0);
        for r in &self.runs {
            match r.at {
                Place::Ram(_) => ram_keys += r.len,
                Place::File { .. } => file_keys += r.len,
            }
        }
        json!({
            "ram_budget": self.budget, "peak_ram": s.peak_ram, "flushes": s.flushes, "merges": s.merges,
            "runs": self.runs.len(), "runs_max": s.runs_max, "run_keys_ram": ram_keys, "run_keys_file": file_keys,
            "file_runs": s.file_runs, "file_chunks": s.file_chunks, "bytes_written": s.bytes_written, "bytes_read": s.bytes_read,
            "batches": s.batches, "queries": s.queries, "found_in_runs": s.found_in_runs, "reruns": s.reruns,
        })
    }
}

/// A run being written: in memory with the bytes reserved for it, or to a file
enum Writer {
    Ram(Vec<u64>, u64),
    /// `bound` is the fence keys the budget holds for it
    File {
        file: File,
        out: BufWriter<File>,
        fence: Vec<u64>,
        bound: u64,
        len: u64,
    },
}

impl Writer {
    /// Appends `k`, greater than every key before it
    fn push(&mut self, k: u64) -> Result<()> {
        match self {
            Writer::Ram(v, _) => v.push(k),
            Writer::File { out, fence, len, .. } => {
                if *len % FENCE as u64 == 0 {
                    fence.push(k);
                }

                out.write_all(&k.to_ne_bytes())?;
                *len += 1;
            }
        }

        Ok(())
    }
}

/// Reads a run's keys in order
enum Reader<'a> {
    Ram { keys: &'a [u64], i: usize },
    File { file: &'a File, len: u64, at: u64, buf: Vec<u64>, i: usize, read: u64 },
}

impl<'a> Reader<'a> {
    fn new(r: &'a Run) -> Self {
        match &r.at {
            Place::Ram(v) => Reader::Ram { keys: v, i: 0 },
            Place::File { file, .. } => Reader::File { file, len: r.len, at: 0, buf: Vec::new(), i: 0, read: 0 },
        }
    }

    /// Bytes read from the file so far
    fn bytes(&self) -> u64 {
        match self {
            Reader::Ram { .. } => 0,
            Reader::File { read, .. } => *read,
        }
    }

    fn next(&mut self) -> Result<Option<u64>> {
        match self {
            Reader::Ram { keys, i } => {
                let k = keys.get(*i).copied();
                *i += 1;
                Ok(k)
            }
            Reader::File { file, len, at, buf, i, read } => {
                if *i == buf.len() {
                    if *at == *len {
                        return Ok(None);
                    }

                    let n = (*len - *at).min(1 << 17) as usize;
                    buf.resize(n, 0);
                    file.read_exact_at(as_bytes_mut(buf), *at * 8)?;
                    *at += n as u64;
                    *read += n as u64 * 8;
                    *i = 0;
                }

                let k = buf[*i];
                *i += 1;
                Ok(Some(k))
            }
        }
    }
}

impl Run {
    /// Sets `found[i]` where this run holds `q[i]`, skipping the queries already found; `q` is
    /// sorted and distinct. Returns the bytes read from its file
    fn mark(&self, q: &[u64], found: &mut [bool]) -> Result<u64> {
        match &self.at {
            Place::Ram(keys) => {
                let mut at = 0;
                for (&x, f) in q.iter().zip(found.iter_mut()).filter(|(_, f)| !**f) {
                    at = gallop(keys, at, x);
                    if keys.get(at) == Some(&x) {
                        *f = true;
                    }
                }

                Ok(0)
            }
            Place::File { file, fence } => {
                let mut read = 0;
                let mut buf = Vec::new();
                let mut i = 0;
                while i < q.len() {
                    if found[i] {
                        i += 1;
                        continue;
                    }

                    // the block that would hold q[i]: the last whose first key is at most q[i]
                    let Some(b) = fence.partition_point(|&f| f <= q[i]).checked_sub(1) else {
                        i += 1;
                        continue;
                    };

                    // read blocks b..end, taking in the next block while the next query needs it,
                    // up to READ_BLOCKS; queries i..j fall in the read
                    let (mut end, mut j) = (b + 1, i + 1);
                    while j < q.len() {
                        if found[j] || end == fence.len() || q[j] < fence[end] {
                            j += 1;
                        } else if end - b < READ_BLOCKS && (end + 1 == fence.len() || q[j] < fence[end + 1]) {
                            end += 1;
                            j += 1;
                        } else {
                            break;
                        }
                    }

                    let (lo, hi) = ((b * FENCE) as u64, ((end * FENCE) as u64).min(self.len));
                    buf.resize((hi - lo) as usize, 0);
                    file.read_exact_at(as_bytes_mut(&mut buf), lo * 8)?;
                    read += (hi - lo) * 8;
                    let mut at = 0;
                    for k in i..j {
                        if found[k] {
                            continue;
                        }

                        at = gallop(&buf, at, q[k]);
                        if buf.get(at) == Some(&q[k]) {
                            found[k] = true;
                        }
                    }

                    i = j;
                }

                Ok(read)
            }
        }
    }
}

/// The first index at or after `from` whose key is at least `x`, found by doubling steps and
/// then a binary search, so a sorted sweep of queries costs O(q log(n / q))
fn gallop(keys: &[u64], from: usize, x: u64) -> usize {
    let (mut lo, mut hi, mut step) = (from, from, 1);
    while hi < keys.len() && keys[hi] < x {
        lo = hi + 1;
        hi += step;
        step *= 2;
    }

    let hi = hi.min(keys.len());
    lo + keys[lo..hi].partition_point(|&k| k < x)
}

/// A level's states as a queue of chunks, each in host memory or in the level's one file,
/// which is written and read front to back
struct Frontier {
    w: usize,
    chunk: usize,
    open: Vec<u64>,
    sealed: VecDeque<Chunk>,
    /// The unlinked file chunks past the memory budget go to, and its length in bytes
    file: Option<(File, u64)>,
    states: u64,
}

impl Frontier {
    fn new(w: usize, chunk: usize) -> Self {
        Self { w, chunk, open: Vec::new(), sealed: VecDeque::new(), file: None, states: 0 }
    }

    /// Appends the states `words` holds
    fn push(&mut self, st: &mut Store, mut words: &[u64]) -> Result<()> {
        self.states += (words.len() / self.w) as u64;
        while !words.is_empty() {
            let room = self.chunk * self.w - self.open.len();
            let (a, b) = words.split_at(room.min(words.len()));
            let need = self.open.len() + a.len();
            if need > self.open.capacity() {
                // grow by doubling, as push would, but never past one chunk
                let cap = need.max(self.open.capacity() * 2).min(self.chunk * self.w);
                self.open.reserve_exact(cap - self.open.len());
            }

            self.open.extend_from_slice(a);
            words = b;
            if self.open.len() == self.chunk * self.w {
                self.seal(st)?;
            }
        }

        Ok(())
    }

    /// Stores the chunk being filled
    fn seal(&mut self, st: &mut Store) -> Result<()> {
        if !self.open.is_empty() {
            let c = st.put_chunk(std::mem::take(&mut self.open), &mut self.file)?;
            self.sealed.push_back(c);
        }

        Ok(())
    }

    fn pop(&mut self, st: &mut Store) -> Result<Option<Vec<u64>>> {
        self.sealed.pop_front().map(|c| st.take_chunk(c, &self.file)).transpose()
    }

    /// Saves the level's states, in order, as a checkpoint's frontier
    fn save(&self, st: &mut dyn Save) -> Result<()> {
        st.frontier(self.w, &mut |out| {
            for c in &self.sealed {
                match c {
                    Chunk::Ram(w) => out.put(w)?,
                    Chunk::File { at, words } => {
                        let (f, _) = self.file.as_ref().expect("a chunk in a file has its frontier's file");
                        let mut w = vec![0u64; *words];
                        f.read_exact_at(as_bytes_mut(&mut w), *at)?;
                        out.put(&w)?;
                    }
                }
            }

            out.put(&self.open)
        })
    }
}

/// Sorts `v` across `threads`: one pass scatters it into 1,024 buckets by the top bits of
/// `top`, then each bucket is sorted on its own. Fingerprints are uniform, so the buckets are
/// even
pub fn par_sort<T: Copy + Ord + Send + Sync + Default>(v: &mut Vec<T>, top: impl Fn(&T) -> u64 + Sync, threads: usize) {
    const BITS: u32 = 10;
    const B: usize = 1 << BITS;
    let n = v.len();
    if threads <= 1 || n < 1 << 16 {
        v.sort_unstable();
        return;
    }

    let bucket = |x: &T| (top(x) >> (64 - BITS)) as usize;
    let parts: Vec<&[T]> = v.chunks(n.div_ceil(threads)).collect();
    let hists: Vec<Vec<usize>> = std::thread::scope(|sc| {
        let hs: Vec<_> = parts
            .iter()
            .map(|p| {
                sc.spawn(|| {
                    let mut h = vec![0usize; B];
                    for x in *p {
                        h[bucket(x)] += 1;
                    }
                    h
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("sort worker panicked")).collect()
    });

    // each part writes its bucket b items after those of bucket b of the parts before it
    let mut starts = vec![vec![0usize; B]; parts.len()];
    let mut sizes = vec![0usize; B];
    let mut at = 0;
    for b in 0..B {
        for (t, h) in hists.iter().enumerate() {
            starts[t][b] = at;
            at += h[b];
            sizes[b] += h[b];
        }
    }

    let mut out = vec![T::default(); n];
    let dst = SyncPtr(out.as_mut_ptr());
    std::thread::scope(|sc| {
        for (p, s) in parts.iter().zip(starts) {
            let (bucket, dst) = (&bucket, &dst);
            sc.spawn(move || {
                let mut pos = s;
                for x in *p {
                    let b = bucket(x);
                    // SAFETY: the starts give every part and bucket its own range of `out`, of
                    // the size the histogram counted, so each index is written once, in bounds
                    unsafe { dst.get().add(pos[b]).write(*x) };
                    pos[b] += 1;
                }
            });
        }
    });

    let mut slices: Vec<&mut [T]> = Vec::with_capacity(B);
    let mut rest = out.as_mut_slice();
    for &s in &sizes {
        let (a, r) = rest.split_at_mut(s);
        slices.push(a);
        rest = r;
    }

    std::thread::scope(|sc| {
        for group in slices.chunks_mut(B.div_ceil(threads)) {
            sc.spawn(move || {
                for s in group {
                    s.sort_unstable();
                }
            });
        }
    });

    *v = out;
}

struct SyncPtr<T>(*mut T);

impl<T> SyncPtr<T> {
    fn get(&self) -> *mut T {
        self.0
    }
}

// SAFETY: the pointer is only written through at indices no two threads share
unsafe impl<T: Send> Sync for SyncPtr<T> {}

/// Threads worth giving `n` items, at least `PER_THREAD` each
pub fn workers(n: usize, threads: usize) -> usize {
    (n / PER_THREAD).clamp(1, threads.max(1))
}

/// The keys of the hot tier's buckets `j0..j0 + n`, whose words `load` reads, decoded across
/// `threads`
pub fn decode(g: &cset::Geo, j0: u64, n: u64, load: impl Fn(u64) -> [u64; cset::WORDS] + Sync, threads: usize) -> Vec<u64> {
    let part = n.div_ceil(workers((n * g.per as u64) as usize, threads) as u64).max(1);
    let load = &load;
    if part >= n {
        let mut out = Vec::new();
        for j in j0..j0 + n {
            g.keys(j, &load(j), |k| out.push(k));
        }

        return out;
    }

    let pieces: Vec<Vec<u64>> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..n)
            .step_by(part as usize)
            .map(|a| {
                sc.spawn(move || {
                    let mut out = Vec::new();
                    for j in j0 + a..j0 + (a + part).min(n) {
                        g.keys(j, &load(j), |k| out.push(k));
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("decode worker panicked")).collect()
    });
    pieces.concat()
}

/// The level loop
struct Search<'e, E: Engine + ?Sized> {
    eng: &'e mut E,
    /// Words a state takes
    w: usize,
    check: &'e dyn Fn(u64, u32) -> Result<()>,
    table_full: u64,
    init_faults: Faults,
    store: Store,
    /// Keys the hot tier may hold: an upper bound, as an insert that ran out of entries may
    /// have added part of its batch
    held: u64,
    /// Keys past which the hot tier is flushed
    limit: u64,
    /// Misses that make a batch
    batch: usize,
    /// Keys in a flush piece
    piece: u64,
    chunk: usize,
    /// States one expand call takes: a chunk, halved when the engine overflows and doubled back
    /// after `GROW_AFTER` calls in a row that did not
    span: usize,
    streak: u32,
    threads: usize,
    levels: Option<Vec<Value>>,
}

/// Runs the search of the model `shape` describes on `eng`, spilling through `cfg`, printing
/// and reporting each level's time with `levels`, and checkpointing through `ck`; the totals,
/// the tier's report and whether the run paused at a checkpoint
pub fn search<E: Engine + ?Sized>(eng: &mut E, shape: &Shape, cfg: &Config, threads: usize, levels: bool, mut ck: Option<&mut dyn Checkpoints>) -> Result<(SpillTotals, Value, bool)> {
    let w = shape.w;
    let g = eng.geo();
    let chunk = eng.chunk().max(1);
    let per_miss = (w * 8 + 16) as u64;
    let mut s = Search {
        w,
        check: shape.check,
        table_full: shape.table_full,
        init_faults: shape.init_faults,
        store: Store::new(cfg, threads)?,
        held: 0,
        limit: ((g.nb * g.per as u64) as f64 * FLUSH_LOAD).max(1.0) as u64,
        batch: chunk.max(MIN_BATCH).max((cfg.ram / 4 / per_miss) as usize),
        piece: (cfg.ram / 4 / 8).max(MIN_PIECE),
        chunk,
        span: chunk,
        streak: 0,
        threads: threads.max(1),
        levels: levels.then(Vec::new),
        eng,
    };

    let (mut tot, mut cur) = match ck.as_deref_mut().and_then(|c| c.take_resume()) {
        Some(l) => {
            // the hot tier starts empty, with every saved key in runs
            s.store.restore_runs(&*l, s.piece)?;
            let mut cur = Frontier::new(w, chunk);
            l.read_frontier(w, &mut |words| cur.push(&mut s.store, words))?;
            cur.seal(&mut s.store)?;
            (l.totals(), cur)
        }
        None => {
            let mut tot = SpillTotals::default();
            let mut cur = Frontier::new(w, chunk);
            cur.push(&mut s.store, shape.init)?;
            cur.seal(&mut s.store)?;
            let (c, cur) = s.level(cur, true, 0)?;
            // Init's states the CONSTRAINT rejects still count as generated, as in TLC
            tot.gen_all += shape.init_generated;
            tot.gen_in += c.gen_in;
            tot.distinct += cur.states;
            (tot, cur)
        }
    };
    let mut paused = false;
    while cur.states > 0 {
        // a checkpoint takes the hot tier's keys as runs, so every saved key is in one
        if let Some(ck) = ck.as_deref_mut()
            && ck.boundary(&tot, &mut |st| {
                s.flush()?;
                s.store.save_runs(st)?;
                cur.save(st)
            })?
        {
            paused = true;
            break;
        }

        tot.depth += 1;
        tot.widest = tot.widest.max(cur.states);
        let (c, next) = s.level(cur, false, tot.depth)?;
        tot.gen_all += c.gen_all;
        tot.gen_in += c.gen_in;
        tot.distinct += next.states;
        cur = next;
    }

    let mut report = s.store.report();
    report["hot_limit"] = json!(s.limit);
    report["batch"] = json!(s.batch);
    report["chunk"] = json!(s.chunk);
    if let Some(l) = s.levels {
        report["levels"] = json!(l);
    }

    Ok((tot, report, paused))
}

impl<E: Engine + ?Sized> Search<'_, E> {
    /// Expands every state of `cur`, a level at `depth`; what the expansion counted and the
    /// next level. A level's errors are reported once all of it has run, as the plain search
    /// reports them
    fn level(&mut self, mut cur: Frontier, seed: bool, depth: u64) -> Result<(Counts, Frontier)> {
        let t = Instant::now();
        let width = cur.states;
        let mut next = Frontier::new(self.w, self.chunk);
        let mut acc = Counts::default();
        if seed {
            // first, so a level that ends the run early weighs them too
            acc.expand.add(self.init_faults);
        }
        let mut misses = Misses::default();
        let mut full = false;
        while let Some(words) = cur.pop(&mut self.store)? {
            self.expand(&words, seed, &mut misses, &mut acc, &mut next, &mut full)?;
        }

        // the level's errors together, so a deadlock or a failed invariant outranks an overflow
        // whichever chunk found it, and any of them a full table. They are checked before
        // anything more is written, so a failing write cannot take the place of the failure
        if full {
            eprintln!("one state's successors overflow the level table (--slots) or the candidate buffer (--candidates)");
        }
        let f = self.faults(&acc, full);
        (self.check)(f.err, f.inv)?;
        self.drain(&mut misses, &mut next)?;
        next.seal(&mut self.store)?;
        self.eng.end_level()?;
        if let Some(l) = &mut self.levels {
            let ms = t.elapsed().as_secs_f64() * 1e3;
            eprintln!("level {depth} states {width} new {} ms {ms:.3}", next.states);
            l.push(json!([depth, width, next.states, ms]));
        }

        Ok((acc, next))
    }

    /// Expands one chunk in spans of `span` states, running a span again in halves when the
    /// engine overflows; the span stays small while the model's branching needs it, as each
    /// overflow costs a wasted expansion. A batch of misses drains into `next` once it is full,
    /// after any span, so a chunk's misses never gather past one batch and one span, unless the
    /// level already stops the run, when they are dropped. Sets `full` when a single state's
    /// successors overflow the engine, which stops the run once the level is done
    fn expand(&mut self, words: &[u64], seed: bool, out: &mut Misses, acc: &mut Counts, next: &mut Frontier, full: &mut bool) -> Result<()> {
        const GROW_AFTER: u32 = 16;
        let w = self.w;
        let n = words.len() / w;
        let mut a = 0;
        while a < n {
            let b = (a + self.span).min(n);
            match self.eng.expand(&words[a * w..b * w], seed, out)? {
                Expanded::Done(c) => {
                    acc.add(c);
                    a = b;
                    if self.stops(acc, *full) {
                        // the level ends the run, so nothing more goes to the store, where a
                        // failing write could take the place of the failure
                        out.words.clear();
                        out.fps.clear();
                    } else if out.fps.len() >= self.batch {
                        self.drain(out, next)?;
                    }

                    self.streak += 1;
                    if self.streak >= GROW_AFTER && self.span < self.chunk {
                        self.span = (self.span * 2).min(self.chunk);
                        self.streak = 0;
                    }
                }
                Expanded::Overflow(f) if b - a == 1 => {
                    // a state of the level that deadlocks or fails an invariant outranks the
                    // full table, as in the plain search; this state's successors are dropped
                    acc.expand.add(f);
                    *full = true;
                    a = b;
                }
                Expanded::Overflow(_) => {
                    self.store.stats.reruns += 1;
                    self.span = (b - a) / 2;
                    self.streak = 0;
                }
            }
        }

        Ok(())
    }

    /// The errors a level found so far, `full` when one state's successors overflowed
    fn faults(&self, acc: &Counts, full: bool) -> Faults {
        let mut f = acc.expand;
        f.add(acc.reached);
        if full {
            f.err |= self.table_full;
        }
        f
    }

    /// Whether the errors a level found so far stop the run once it ends
    fn stops(&self, acc: &Counts, full: bool) -> bool {
        let f = self.faults(acc, full);
        f.err != 0 && (self.check)(f.err, f.inv).is_err()
    }

    /// Drops the misses some run or an earlier miss of the batch holds, appends the rest to
    /// `next` in the order they were found and adds them to the hot tier
    fn drain(&mut self, m: &mut Misses, next: &mut Frontier) -> Result<()> {
        let n = m.fps.len();
        if n == 0 {
            return Ok(());
        }

        self.store.stats.batches += 1;
        let mut keep = vec![false; n];
        {
            let mut pairs: Vec<(u64, u64)> = m.fps.iter().enumerate().map(|(i, &f)| (f, i as u64)).collect();
            par_sort(&mut pairs, |p| p.0, self.threads);
            pairs.dedup_by_key(|p| p.0);
            let found = if self.store.runs.is_empty() {
                vec![false; pairs.len()]
            } else {
                let q: Vec<u64> = pairs.iter().map(|p| p.0).collect();
                self.store.lookup(&q)?
            };
            for (p, f) in pairs.iter().zip(found) {
                if !f {
                    keep[p.1 as usize] = true;
                }
            }
        }

        let w = self.w;
        let fresh = keep.iter().filter(|&&k| k).count();
        let (mut words, mut fps) = (Vec::with_capacity(fresh * w), Vec::with_capacity(fresh));
        for (i, _) in keep.iter().enumerate().filter(|(_, k)| **k) {
            words.extend_from_slice(&m.words[i * w..(i + 1) * w]);
            fps.push(m.fps[i]);
        }

        m.words.clear();
        m.fps.clear();
        next.push(&mut self.store, &words)?;
        self.insert(&words, &fps)
    }

    /// Adds new states to the hot tier, flushing it whenever it would pass `limit`
    fn insert(&mut self, words: &[u64], fps: &[u64]) -> Result<()> {
        let w = self.w;
        let mut i = 0;
        while i < fps.len() {
            if self.held >= self.limit {
                self.flush()?;
            }

            let mut take = (fps.len() - i).min((self.limit - self.held) as usize);
            loop {
                let was = self.held;
                self.held += take as u64;
                if self.eng.insert(&words[i * w..(i + take) * w], &fps[i..i + take])? == 0 {
                    break;
                }

                // what went in moves to a run with the rest of the hot tier, and the batch goes
                // again into the empty set; a key both hold is dropped when their runs merge
                self.flush()?;
                if was == 0 {
                    if take == 1 {
                        bail!("checker error: compact set full: an empty compact set of {} buckets found no entry for a state", self.eng.geo().nb);
                    }

                    take /= 2;
                }
            }

            i += take;
        }

        Ok(())
    }

    /// Moves every key of the hot tier into runs, and empties it
    fn flush(&mut self) -> Result<()> {
        if self.held == 0 {
            return Ok(());
        }

        self.store.stats.flushes += 1;
        let (store, threads) = (&mut self.store, self.threads);
        self.eng.flush_hot(self.piece, &mut |mut keys| {
            par_sort(&mut keys, |&k| k, threads);
            keys.dedup();
            store.add_run(keys)
        })?;
        self.held = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn rng(mut x: u64) -> impl FnMut() -> u64 {
        move || {
            x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = x;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }
    }

    fn dir(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/spill-tests").join(name)
    }

    /// An engine over one-word states whose successor is the state plus one and fails an
    /// invariant; on its first expansion past Init it deletes the spill directory, as a disk
    /// lost mid-search would, so every later write fails
    struct LosesDisk {
        dir: PathBuf,
    }

    impl Engine for LosesDisk {
        fn chunk(&self) -> usize {
            1
        }

        fn geo(&self) -> cset::Geo {
            cset::Geo::new(cset::MIN_NB)
        }

        fn expand(&mut self, words: &[u64], seed: bool, out: &mut Misses) -> Result<Expanded> {
            let mut c = Counts::default();
            for &x in words {
                let next = if seed { x } else { x + 1 };
                out.words.push(next);
                out.fps.push(next.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
                c.gen_all += 1;
                c.gen_in += 1;
            }
            if !seed {
                std::fs::remove_dir_all(&self.dir)?;
                c.reached = Faults { err: 1, inv: 1 };
            }
            Ok(Expanded::Done(c))
        }

        fn end_level(&mut self) -> Result<()> {
            Ok(())
        }

        fn insert(&mut self, _words: &[u64], _fps: &[u64]) -> Result<u64> {
            Ok(0)
        }

        fn flush_hot(&mut self, _piece: u64, _f: &mut dyn FnMut(Vec<u64>) -> Result<()>) -> Result<()> {
            Ok(())
        }
    }

    /// A level's failure is the run's error even when the disk fails as the level ends
    #[test]
    fn a_failed_write_cannot_hide_the_level_s_failure() {
        let cfg = Config { dir: dir("loses-disk"), ram: 0 };
        let mut eng = LosesDisk { dir: cfg.dir.clone() };
        let check = |err: u64, inv: u32| -> Result<()> {
            if err != 0 {
                bail!("checker error: invariant {inv} violated");
            }
            Ok(())
        };
        let shape = Shape { w: 1, init: &[0], init_generated: 1, check: &check, table_full: 8, init_faults: Faults::default() };
        let err = search(&mut eng, &shape, &cfg, 1, false, None).expect_err("the invariant fails");
        assert_eq!(err.to_string(), "checker error: invariant 1 violated");
    }

    #[test]
    fn par_sort_matches_a_plain_sort() {
        let mut r = rng(3);
        let mut v: Vec<(u64, u64)> = (0..300_000).map(|i| (r() >> (i % 7), i)).collect();
        let mut want = v.clone();
        want.sort_unstable();
        par_sort(&mut v, |p| p.0, 8);
        assert_eq!(v, want);
    }

    /// Runs in memory and in files, merged and looked up, against a set that holds the same
    /// keys; a budget of a few runs puts some of each kind in play
    #[test]
    fn runs_answer_lookups_like_a_set() {
        for (budget, threads) in [(0, 1), (40_000, 3), (1 << 30, 4)] {
            let cfg = Config { dir: dir(&format!("runs-{budget}")), ram: budget };
            let mut st = Store::new(&cfg, threads).unwrap();
            let mut r = rng(budget + 1);
            let mut all = BTreeSet::new();
            for round in 0..40 {
                // runs of uneven sizes, some overlapping keys already held
                let n = 1 + (r() % 30_000) as usize;
                let mut keys: Vec<u64> = (0..n).map(|_| r() % (1 << 40)).collect();
                if round > 0 {
                    keys.extend(all.iter().copied().step_by(97).take(500));
                }

                keys.sort_unstable();
                keys.dedup();
                all.extend(keys.iter().copied());
                st.add_run(keys).unwrap();
            }

            // runs not yet merged may share keys; one merge of them all leaves each once
            let total: u64 = st.runs.iter().map(|r| r.len).sum();
            assert!(total >= all.len() as u64);
            assert!(st.runs.len() <= 2 + (all.len() as f64).log2() as usize, "{} runs", st.runs.len());
            if budget == 0 {
                assert!(st.runs.iter().all(|r| matches!(r.at, Place::File { .. })));
            }

            // half present, half absent, in one sorted batch and then in sparse ones
            let mut q: Vec<u64> = all.iter().copied().step_by(3).collect();
            q.extend((0..50_000).map(|_| r() % (1 << 40)));
            q.extend([0, u64::MAX, *all.first().unwrap(), *all.last().unwrap()]);
            q.sort_unstable();
            q.dedup();
            let found = st.lookup(&q).unwrap();
            for (k, f) in q.iter().zip(&found) {
                assert_eq!(*f, all.contains(k), "key {k} budget {budget}");
            }

            let sparse: Vec<u64> = q.iter().copied().step_by(5000).collect();
            let found = st.lookup(&sparse).unwrap();
            for (k, f) in sparse.iter().zip(&found) {
                assert_eq!(*f, all.contains(k));
            }

            while st.runs.len() > 1 {
                let b = st.runs.pop().unwrap();
                let a = st.runs.pop().unwrap();
                let m = st.merge(a, b).unwrap();
                st.runs.push(m);
            }

            assert_eq!(st.runs[0].len, all.len() as u64, "merges drop shared keys");
            let mut back = Vec::new();
            let mut rd = Reader::new(&st.runs[0]);
            while let Some(k) = rd.next().unwrap() {
                back.push(k);
            }

            assert!(back.iter().copied().eq(all.iter().copied()));
        }
    }

    #[test]
    fn frontier_chunks_round_trip_through_files() {
        // room for three chunks of 10 states of 2 words
        let cfg = Config { dir: dir("frontier"), ram: 3 * 10 * 2 * 8 };
        let mut st = Store::new(&cfg, 2).unwrap();
        let mut f = Frontier::new(2, 10);
        let words: Vec<u64> = (0..2 * 95).collect();
        f.push(&mut st, &words[..30]).unwrap();
        f.push(&mut st, &words[30..]).unwrap();
        f.seal(&mut st).unwrap();
        assert_eq!(f.states, 95);
        assert_eq!(st.stats.file_chunks, 10 - 3);
        let mut back = Vec::new();
        while let Some(c) = f.pop(&mut st).unwrap() {
            back.extend(c);
        }

        assert_eq!(back, words);
        assert_eq!(st.used, 0);
    }
}

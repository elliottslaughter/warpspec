//! The breadth-first search on the GPU: the host side of cu/bfs.cuh, with the same buffers,
//! counters and stops as the per-spec CUDA runner (host/src/generated.rs `bfs_of` and
//! `compact_of`, host/src/spill/gpu.rs), driven through the CUDA driver API with the model's
//! facts from its metadata instead of its Rust code
//!
//! Three searches share the kernels: the plain one keeps every fingerprint in one table;
//! `--compact` keeps the visited set in the compact set (model/cset.rs) and uses the table
//! only within a level; `--spill` adds the spill tier (model/spill.rs) behind the compact set

use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};

use crate::compile::Kernels;
use crate::cset;
use crate::driver::{Arg, Buffer, Device, Driver, DriverError, Function, Image};
use crate::{Model, Stop};

/// Threads a block
const BLOCK: u32 = 256;

/// The error bits the kernels set, as kernels/src/lib.rs numbers them
pub const ERR_INVARIANT: u64 = 1;
pub const ERR_FRONTIER_FULL: u64 = 2;
pub const ERR_ENCODING: u64 = 4;
pub const ERR_TABLE_FULL: u64 = 8;
pub const ERR_DEADLOCK: u64 = 16;
pub const ERR_SET_FULL: u64 = 32;

/// How to search, from the check's flags
#[derive(Clone, Debug)]
pub struct Options {
    /// Fingerprint table slots: the visited set, or with `compact` the level's table
    pub slots: u64,
    /// States a frontier buffer holds
    pub frontier: u64,
    /// Buckets of the compact visited set
    pub compact: Option<u64>,
    /// The spill tier behind the compact set
    pub spill: Option<SpillConfig>,
    /// Host threads the spill tier sorts and decodes with
    pub threads: usize,
    /// Per-level timings on stderr and in the report
    pub levels: bool,
    /// Called as each level starts with the depth, the states generated and distinct so far,
    /// and the states the level expands, for the live progress a long run shows
    pub progress: Option<Progress>,
}

/// A live progress hook: `(depth, generated, distinct, queue)`
pub type Progress = fn(u64, u64, u64, u64);

/// `--spill` and the host memory it may fill before it writes files
#[derive(Clone, Debug)]
pub struct SpillConfig {
    pub dir: PathBuf,
    pub ram: u64,
}

/// What a finished search counted, as TLC counts it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub gen_all: u64,
    pub gen_in: u64,
    pub distinct: u64,
    pub depth: u64,
    pub widest: u64,
}

/// A search that ran: its counts, or the error bits it stopped on
#[derive(Clone, Debug)]
pub struct Searched {
    pub totals: Totals,
    /// Why the search stopped early, if it did
    pub stop: Option<Stop>,
    /// The GPU's name
    pub device: String,
    /// Seconds loading the kernels and allocating
    pub setup_s: f64,
    /// Seconds searching
    pub seconds: f64,
    /// The search's own report: levels, compact set and spill tier
    pub extra: Value,
}

/// Why a search did not run to a verdict
#[derive(Debug)]
pub enum SearchError {
    /// No driver or device to run on
    Device(String),
    /// The driver would not load the kernels, as for a CUBIN of another architecture
    Load(String),
    /// The buffers the options ask for do not fit the GPU
    Capacity(String),
    /// The search stopped with a message in the runner's words, such as
    /// `frontier overflow: ...`, or the driver failed mid-search
    Stopped(String),
}

impl std::fmt::Display for SearchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Device(m) | Self::Load(m) | Self::Capacity(m) | Self::Stopped(m) => {
                write!(f, "{m}")
            }
        }
    }
}

impl std::error::Error for SearchError {}

impl From<DriverError> for SearchError {
    fn from(e: DriverError) -> Self {
        if e.is_out_of_memory() {
            Self::Capacity(format!("the GPU has too little memory for the search: {e}"))
        } else {
            Self::Stopped(format!("CUDA: {e}"))
        }
    }
}

pub(crate) type R<T> = Result<T, SearchError>;

/// The kernels of one loaded model
struct Fns {
    seed: Function,
    expand: Function,
    filter: Function,
    vinsert: Function,
    fingerprints: Function,
}

/// One device and the model's kernels on it
pub(crate) struct Gpu {
    pub(crate) dev: Device,
    fns: Fns,
    /// Words a state
    w: usize,
}

/// Refuses a launch through a buffer smaller than the kernel reads or writes, which
/// `Device::launch` leaves to its caller: each `(buffer, entries, words an entry)`
fn fits(kernel: &str, bufs: &[(&Buffer, u64, usize)]) -> R<()> {
    for &(b, n, words) in bufs {
        let need = usize::try_from(n).ok().and_then(|n| n.checked_mul(words));
        if need.is_none_or(|need| b.len() < need) {
            return Err(SearchError::Stopped(format!(
                "{kernel}: a buffer of {} words is too small for {n} entries of {words} words",
                b.len()
            )));
        }
    }
    Ok(())
}

fn grid(n: u64) -> u32 {
    n.div_ceil(u64::from(BLOCK)).clamp(1, u64::from(u32::MAX)) as u32
}

impl Gpu {
    fn open(kernels: &Kernels) -> R<Self> {
        let drv = Driver::load().map_err(|e| SearchError::Device(e.to_string()))?;
        let dev = drv
            .device(0)
            .map_err(|e| SearchError::Device(e.to_string()))?;
        let image = match (kernels.cubin(), kernels.ptx()) {
            (Some(c), _) => Image::cubin(c),
            (None, Some(p)) => Image::ptx(p),
            (None, None) => return Err(SearchError::Load("no kernels to load".into())),
        }
        .map_err(|e| SearchError::Load(e.to_string()))?;
        let module = dev
            .load_module(image)
            .map_err(|e| SearchError::Load(e.to_string()))?;
        let f = |name: &str| {
            module
                .function(name)
                .map_err(|e| SearchError::Load(e.to_string()))
        };
        // Model::source picks the seed kernel's order from the model's SYMMETRY
        let fns = Fns {
            seed: f("ws_seed")?,
            expand: f("ws_expand")?,
            filter: f("ws_filter")?,
            vinsert: f("ws_vinsert")?,
            fingerprints: f("ws_fingerprints")?,
        };
        // the functions keep the module loaded
        Ok(Self {
            dev,
            fns,
            w: kernels.model().meta.words,
        })
    }

    pub(crate) fn alloc(&self, n: u64, words: usize) -> R<Buffer> {
        let len = usize::try_from(n)
            .ok()
            .and_then(|n| n.checked_mul(words))
            .filter(|len| len.checked_mul(8).is_some())
            .ok_or_else(|| {
                SearchError::Capacity(format!(
                    "buffer of {n} entries of {words} words doesn't fit in memory"
                ))
            })?;
        Ok(self.dev.alloc(len)?)
    }

    /// Launches a seed or expand kernel: `cur`'s `n` states into `next` through `table`
    // one argument per kernel parameter, so a call reads as the kernel's signature
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn expand(
        &self,
        seed: bool,
        cur: &Buffer,
        n: u64,
        next: &Buffer,
        next_len: &Buffer,
        next_cap: u64,
        table: &Buffer,
        slots: u64,
        stats: &Buffer,
    ) -> R<()> {
        let f = if seed {
            &self.fns.seed
        } else {
            &self.fns.expand
        };
        let w = self.w;
        fits(
            f.name(),
            &[
                (cur, n, w),
                (next, next_cap, w),
                (next_len, 1, 1),
                (table, slots, 1),
                (stats, 5, 1),
            ],
        )?;
        // SAFETY: the arguments follow the kernel's parameters in cu/bfs.cuh, all 8 bytes, and
        // fits checked every buffer against the counts the kernel indexes it by
        Ok(unsafe {
            self.dev.launch(
                f,
                grid(n),
                BLOCK,
                &[
                    Arg::Buf(cur),
                    Arg::U64(n),
                    Arg::Buf(next),
                    Arg::Buf(next_len),
                    Arg::U64(next_cap),
                    Arg::Buf(table),
                    Arg::U64(slots),
                    Arg::Buf(stats),
                ],
            )
        }?)
    }

    /// Launches the filter: each of `cand`'s `n` candidates the compact set lacks into `next`
    // one argument per kernel parameter, as for expand
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn filter(
        &self,
        cand: &Buffer,
        n: u64,
        next: &Buffer,
        next_len: &Buffer,
        next_cap: u64,
        set: &Buffer,
        nb: u64,
        fstats: &Buffer,
    ) -> R<()> {
        let w = self.w;
        fits(
            "ws_filter",
            &[
                (cand, n, w),
                (next, next_cap, w),
                (next_len, 1, 1),
                (set, nb, cset::WORDS),
                (fstats, 4, 1),
            ],
        )?;
        // SAFETY: as in expand
        Ok(unsafe {
            self.dev.launch(
                &self.fns.filter,
                grid(n),
                BLOCK,
                &[
                    Arg::Buf(cand),
                    Arg::U64(n),
                    Arg::Buf(next),
                    Arg::Buf(next_len),
                    Arg::U64(next_cap),
                    Arg::Buf(set),
                    Arg::U64(nb),
                    Arg::Buf(fstats),
                ],
            )
        }?)
    }

    pub(crate) fn vinsert(
        &self,
        cur: &Buffer,
        n: u64,
        set: &Buffer,
        nb: u64,
        fstats: &Buffer,
    ) -> R<()> {
        fits(
            "ws_vinsert",
            &[(cur, n, self.w), (set, nb, cset::WORDS), (fstats, 4, 1)],
        )?;
        // SAFETY: as in expand
        Ok(unsafe {
            self.dev.launch(
                &self.fns.vinsert,
                grid(n),
                BLOCK,
                &[
                    Arg::Buf(cur),
                    Arg::U64(n),
                    Arg::Buf(set),
                    Arg::U64(nb),
                    Arg::Buf(fstats),
                ],
            )
        }?)
    }

    /// The fingerprints of `states`' `n` states into `out`
    pub(crate) fn fingerprints(&self, states: &Buffer, n: u64, out: &Buffer) -> R<()> {
        fits("ws_fingerprints", &[(states, n, self.w), (out, n, 1)])?;
        // SAFETY: as in expand
        Ok(unsafe {
            self.dev.launch(
                &self.fns.fingerprints,
                grid(n),
                BLOCK,
                &[Arg::Buf(states), Arg::U64(n), Arg::Buf(out)],
            )
        }?)
    }
}

/// The `invariants_hold` code in stats[4], which the kernels keep as the most of
/// `u32::MAX - code`, so that zero means none and the lowest code wins
pub(crate) fn inv_code(key: u64) -> u32 {
    if key == 0 { 0 } else { u32::MAX - key as u32 }
}

/// A stop on `err`, unless it is zero
fn stopped(err: u64, inv: u64) -> Option<Stop> {
    (err != 0).then(|| Stop {
        err,
        inv: inv_code(inv),
    })
}

/// Searches the model `kernels` were compiled from with them, on CUDA device 0
pub fn run(kernels: &Kernels, opts: &Options) -> R<Searched> {
    let model = kernels.model();
    if let Some(nb) = opts.compact
        && !(cset::MIN_NB..=1 << 32).contains(&nb)
    {
        return Err(SearchError::Stopped(format!(
            "--compact takes {}..=2^32 buckets",
            cset::MIN_NB
        )));
    }
    if opts.slots == 0 || opts.slots > 1 << 32 {
        return Err(SearchError::Stopped(
            "--slots takes 1..=2^32 slots".to_string(),
        ));
    }
    if kernels.program() != crate::Program::Search {
        return Err(SearchError::Load(
            "the search needs the search kernels, not the simulation's".into(),
        ));
    }
    let t_setup = Instant::now();
    let gpu = Gpu::open(kernels)?;
    let device = gpu.dev.name().to_string();
    match (opts.compact, &opts.spill) {
        (None, None) => plain(model, &gpu, opts, t_setup, device),
        (Some(nb), None) => compact(model, &gpu, opts, nb, t_setup, device),
        (Some(nb), Some(cfg)) => crate::spill::run(model, gpu, opts, nb, cfg, t_setup, device),
        (None, Some(_)) => Err(SearchError::Stopped(
            "--spill keeps the hot tier of the visited set in the compact set; it needs --compact"
                .into(),
        )),
    }
}

/// The plain search: one table holds every fingerprint, and each level expands `cur` into
/// `next` through it
fn plain(
    model: &Model,
    gpu: &Gpu,
    opts: &Options,
    t_setup: Instant,
    device: String,
) -> R<Searched> {
    let (w, m) = (model.meta.words, &model.meta);
    let (slots, frontier) = (opts.slots, opts.frontier);
    let n_init = m.init_states() as u64;
    if n_init > frontier {
        return Err(SearchError::Stopped("frontier smaller than Init".into()));
    }
    let mut table = gpu.alloc(slots, 1)?;
    let mut cur = gpu.alloc(frontier, w)?;
    let mut next = gpu.alloc(frontier, w)?;
    let mut next_len = gpu.alloc(1, 1)?;
    // [generated, generated in model, added, error bits, first failed invariant]
    let mut stats = gpu.alloc(5, 1)?;
    for b in [&mut table, &mut cur, &mut next, &mut next_len, &mut stats] {
        b.zero()?;
    }
    gpu.dev.synchronize()?;
    let setup_s = t_setup.elapsed().as_secs_f64();

    // Init's states go up as one buffer and through the same emit path as successors
    let start = Instant::now();
    cur.upload(&m.init)?;
    gpu.expand(
        true, &cur, n_init, &next, &next_len, frontier, &table, slots, &stats,
    )?;
    let mut tot = Totals::default();
    let mut per_level = Vec::new();
    loop {
        let n = next_len.download_prefix(1)?[0];
        let st = stats.download_prefix(5)?;
        // the seed kernel counts no generated states; Init's count comes from the model
        tot.gen_all = st[0] + m.init_generated;
        tot.gen_in = st[1];
        tot.distinct = st[2];
        if let Some(stop) = stopped(st[3], st[4]) {
            return Ok(finish(
                tot,
                Some(stop),
                device,
                setup_s,
                start,
                per_level,
                json!({}),
            ));
        }
        if n > frontier {
            return Err(SearchError::Stopped(format!(
                "frontier overflow: {n} > {frontier}"
            )));
        }
        if n == 0 {
            break;
        }
        tot.depth += 1;
        tot.widest = tot.widest.max(n);
        if let Some(p) = opts.progress {
            p(tot.depth, tot.gen_all, tot.distinct, n);
        }
        std::mem::swap(&mut cur, &mut next);
        next_len.zero()?;
        let t_level = Instant::now();
        gpu.expand(
            false, &cur, n, &next, &next_len, frontier, &table, slots, &stats,
        )?;
        if opts.levels {
            gpu.dev.synchronize()?;
            let ms = t_level.elapsed().as_secs_f64() * 1e3;
            eprintln!("level {} states {n} ms {ms:.3}", tot.depth);
            per_level.push(json!([tot.depth, n, ms]));
        }
    }
    Ok(finish(
        tot,
        None,
        device,
        setup_s,
        start,
        per_level,
        json!({}),
    ))
}

/// The three-phase search over the compact set: per level, expand `cur` into `cand` through
/// the level table, filter `cand` into `next` against the set, and add `next` to it
fn compact(
    model: &Model,
    gpu: &Gpu,
    opts: &Options,
    nb: u64,
    t_setup: Instant,
    device: String,
) -> R<Searched> {
    let (w, m) = (model.meta.words, &model.meta);
    let (slots, frontier) = (opts.slots, opts.frontier);
    // the runner sizes the candidate buffer as the frontier unless told otherwise
    let cands = frontier;
    let g = cset::Geo::new(nb);
    let n_init = m.init_states() as u64;
    if n_init > frontier.min(cands) {
        return Err(SearchError::Stopped(
            "frontier or candidate buffer smaller than Init".into(),
        ));
    }
    let mut set = gpu.alloc(nb, cset::WORDS)?;
    let mut table = gpu.alloc(slots, 1)?;
    let mut cur = gpu.alloc(frontier, w)?;
    let mut cand = gpu.alloc(cands, w)?;
    let mut next = gpu.alloc(frontier, w)?;
    let mut cand_len = gpu.alloc(1, 1)?;
    let mut next_len = gpu.alloc(1, 1)?;
    // expand counts in stats, the filter's new states in fstats; each has error bits, and
    // stats the first failed invariant's code
    let mut stats = gpu.alloc(5, 1)?;
    let mut fstats = gpu.alloc(4, 1)?;
    for b in [
        &mut set,
        &mut table,
        &mut cur,
        &mut cand,
        &mut next,
        &mut cand_len,
        &mut next_len,
        &mut stats,
        &mut fstats,
    ] {
        b.zero()?;
    }
    gpu.dev.synchronize()?;
    let setup_s = t_setup.elapsed().as_secs_f64();

    let start = Instant::now();
    cur.upload(&m.init)?;
    gpu.expand(
        true, &cur, n_init, &cand, &cand_len, cands, &table, slots, &stats,
    )?;
    let mut tot = Totals::default();
    let mut per_level = Vec::new();
    let report = |tot: &Totals| {
        json!({"level_slots": slots, "candidates": cands, "compact": {
            "buckets": g.nb, "entry_bits": g.wbits, "per_bucket": g.per, "bytes": g.bytes(),
            "bytes_per_state": g.bytes() as f64 / tot.distinct.max(1) as f64,
            "load": tot.distinct as f64 / (g.nb * g.per as u64) as f64}})
    };
    loop {
        let t_level = Instant::now();
        let n_cand = cand_len.download_prefix(1)?[0];
        let st = stats.download_prefix(5)?;
        if let Some(stop) = stopped(st[3], st[4]) {
            tot.gen_all = st[0] + m.init_generated;
            tot.gen_in = st[1];
            tot.distinct = fstats.download_prefix(3)?[2];
            let r = report(&tot);
            return Ok(finish(
                tot,
                Some(stop),
                device,
                setup_s,
                start,
                per_level,
                r,
            ));
        }
        if n_cand > cands {
            return Err(SearchError::Stopped(format!(
                "candidate overflow: {n_cand} > {cands}"
            )));
        }

        // filter, then insert once the filter has finished reading the set
        next_len.zero()?;
        gpu.filter(&cand, n_cand, &next, &next_len, frontier, &set, nb, &fstats)?;
        let n_next = next_len.download_prefix(1)?[0];
        let f = fstats.download_prefix(4)?;
        if f[3] != 0 {
            let r = report(&tot);
            return Ok(finish(
                tot,
                stopped(f[3], 0),
                device,
                setup_s,
                start,
                per_level,
                r,
            ));
        }
        if n_next > frontier {
            return Err(SearchError::Stopped(format!(
                "frontier overflow: {n_next} > {frontier}"
            )));
        }
        gpu.vinsert(&next, n_next, &set, nb, &fstats)?;
        let f = fstats.download_prefix(4)?;
        if f[3] & ERR_SET_FULL != 0 {
            // f[2] counts every new state the filter passed, lost ones included
            let (held, lost) = (f[2] - f[0], f[0]);
            let cap = g.nb * g.per as u64;
            return Err(SearchError::Stopped(format!(
                "checker error: compact set full at depth {}: {lost} states found no entry with {held} of {cap} held (load {:.4}, {} buckets of {})",
                tot.depth,
                held as f64 / cap as f64,
                g.nb,
                g.per
            )));
        }

        // the level table only deduplicates within a level
        table.zero()?;
        if opts.levels {
            gpu.dev.synchronize()?;
            let ms = t_level.elapsed().as_secs_f64() * 1e3;
            eprintln!(
                "level {} candidates {n_cand} new {n_next} ms {ms:.3}",
                tot.depth
            );
            per_level.push(json!([tot.depth, n_cand, n_next, ms]));
        }

        if n_next == 0 {
            let st = stats.download_prefix(5)?;
            // the seed kernel counts no generated states; Init's count comes from the model
            tot.gen_all = st[0] + m.init_generated;
            tot.gen_in = st[1];
            tot.distinct = fstats.download_prefix(3)?[2];
            break;
        }
        tot.depth += 1;
        tot.widest = tot.widest.max(n_next);
        if let Some(p) = opts.progress {
            // f[2] counts every new state the filter passed, Init's included
            p(tot.depth, st[0] + m.init_generated, f[2], n_next);
        }
        std::mem::swap(&mut cur, &mut next);
        cand_len.zero()?;
        gpu.expand(
            false, &cur, n_next, &cand, &cand_len, cands, &table, slots, &stats,
        )?;
    }
    let r = report(&tot);
    Ok(finish(tot, None, device, setup_s, start, per_level, r))
}

/// The search's result, with `extra` and the per-level timings
pub(crate) fn finish(
    totals: Totals,
    stop: Option<Stop>,
    device: String,
    setup_s: f64,
    start: Instant,
    per_level: Vec<Value>,
    mut extra: Value,
) -> Searched {
    let seconds = start.elapsed().as_secs_f64();
    extra["levels"] = json!(per_level);
    Searched {
        totals,
        stop,
        device,
        setup_s,
        seconds,
        extra,
    }
}

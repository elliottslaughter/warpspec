//! The CPU engine: the compact search's level table and compact set in host memory, standing in
//! for the device ones, so `gen-cpu-bfs --spill` runs the level loop `gen-gpu-bfs --spill` runs

use std::marker::PhantomData;
use std::sync::atomic::Ordering;
use std::time::Instant;

use color_eyre::eyre::Result;
use serde_json::{Value, json};

use super::{Config, Counts, Engine, Expanded, Faults, Handed, MIN_BATCH, MIN_PIECE, Misses, Store, decode, par_sort, search};
use crate::checkpoint::{CheckpointArgs, Mode, Session};
use crate::cset;
use crate::generated::{Auto, CSet, FpTable, GenSink, LevelSink, Spec, par_over, par_over_at, peak_rss, summary};
use crate::serial::StateSerial;
use crate::shards::Shards;
use warpspec_intern::nursery;
use crate::{ERR_DEADLOCK, ERR_ENCODING, ERR_INVARIANT, ERR_TABLE_FULL, MAX_PROBE};

/// Probes after which a level-table insert overflows the span; linear probing at half load
/// averages under three
const PROBES: u32 = 64;

pub(crate) struct Cpu<P: Spec> {
    level: FpTable,
    hot: CSet,
    threads: usize,
    inline: bool,
    chunk: usize,
    /// Whether the level table doubles when one state's successors overflow it, as a search
    /// with an auto-sized table does, rather than stopping the run as `--slots` sets it
    grow: bool,
    /// Bytes of buckets the hot tier may grow to, rather than flush into runs, the old tier
    /// included while its keys move; 0 keeps it at its size, as `--compact` sets it
    hot_max: u64,
    /// Times the hot tier grew
    hot_grows: u32,
    /// The model's serializer, for a search of records (`Engine::expand_recs`)
    serial: Option<&'static dyn StateSerial>,
    _p: PhantomData<P>,
}

/// Records a worker reads back into its nursery before it drops the nursery's values: a
/// frontier block's worth, as the plain search reads one
const NURSERY_RUN: usize = 1024;

/// Starts a fresh nursery run for the record at `i` of a worker's records when the worker has
/// none yet or `NURSERY_RUN` divides `i`. Nothing holds a nursery handle between two records,
/// as each new successor is written out as it comes, so a run may end at any of them
fn nursery_run(begun: &mut bool, i: usize) {
    if !*begun || i % NURSERY_RUN == 0 {
        nursery::chunk_end();
        nursery::chunk_begin_serial();
        *begun = true;
    }
}

/// A worker's state expanding records: its sink, a state's words and whether its nursery run
/// has begun
struct RecWorker<'a, P: Spec> {
    sink: LevelSink<'a, P>,
    buf: Vec<u64>,
    begun: bool,
}

/// The filter's worker state: misses, packed, with their fingerprints
#[derive(Default)]
struct Fresh {
    words: Vec<u64>,
    fps: Vec<u64>,
}

impl<P: Spec> Engine for Cpu<P> {
    fn chunk(&self) -> usize {
        self.chunk
    }

    fn geo(&self) -> cset::Geo {
        self.hot.g
    }

    fn begin_level(&mut self, depth: u64) {
        crate::rt::set_level(depth);
    }

    fn progress(&self, depth: u64, generated: u64, distinct: u64, queue: u64) {
        crate::progress::level(depth, generated, distinct, queue);
        crate::meas::level(&crate::meas::Level { depth, distinct, generated, width: queue, table_bytes: self.level.0.len() as u64 * 8, hot_bytes: self.hot.g.bytes(), frontier_bytes: 0 });
    }

    fn expand(&mut self, words: &[u64], seed: bool, out: &mut Misses) -> Result<Expanded> {
        let states = [words.chunks_exact(P::W).map(P::load).collect::<Vec<P::St>>()];
        // a span of one state has nowhere smaller to go, so it may probe the whole table
        let probes = if states[0].len() == 1 { MAX_PROBE } else { PROBES };
        let (level, inline) = (&self.level, self.inline);
        let sinks = if seed {
            let mut s = LevelSink::<P>::bounded(level, probes);
            for st in &states[0] {
                s.emit(st);
            }
            vec![s]
        } else {
            par_over(
                &states,
                self.threads,
                || LevelSink::<P>::bounded(level, probes),
                |sink, s| {
                    if P::successors(s, inline, sink) == 0 && P::meta().check_deadlock {
                        sink.err |= ERR_DEADLOCK;
                    }
                },
            )
        };

        let mut c = Counts::default();
        let mut full = false;
        let mut cands = Vec::with_capacity(sinks.len());
        for s in sinks {
            full |= s.err & ERR_TABLE_FULL != 0;
            c.gen_all += s.gen_all;
            c.gen_in += s.gen_in;
            // a successor CONSTRAINT pruned failed an invariant TLC still checks on it
            c.expand.add(Faults { err: s.err, inv: s.inv });
            cands.extend(s.cand.0);
        }

        let hot = &self.hot;
        if full {
            // every key in the level table came from this chunk, so clearing their slots
            // empties it. The successors it kept that the hot tier lacks go out as misses,
            // which the tier keeps only when this state runs no more, so their invariants are
            // checked once the runs show which are new and a failed one still outranks the
            // full table
            for &(ref s, fp, slot) in cands.iter().flatten() {
                level.0[slot].store(0, Ordering::Relaxed);
                if !hot.has(fp) {
                    out.words.extend_from_slice(s.as_ref());
                    out.fps.push(fp);
                }
            }

            // a pruned successor is never a miss, so the invariant it failed rides along here
            return Ok(Expanded::Overflow(Faults { err: c.expand.err & (ERR_DEADLOCK | ERR_ENCODING | ERR_INVARIANT), inv: c.expand.inv }));
        }

        // the misses' invariants are checked once the runs show which are new, in `check_new`
        let fresh = par_over(&cands, self.threads, Fresh::default, |f, &(s, fp, slot)| {
            level.0[slot].store(0, Ordering::Relaxed);
            if !hot.has(fp) {
                f.words.extend_from_slice(s.as_ref());
                f.fps.push(fp);
            }
        });
        for f in fresh {
            out.words.extend(f.words);
            out.fps.extend(f.fps);
        }

        Ok(Expanded::Done(c))
    }

    fn check_new(&mut self, words: &[u64]) -> Result<Faults> {
        let faults = par_over(&[words.chunks_exact(P::W).collect::<Vec<_>>()], self.threads, Faults::default, |f, w| {
            let code = P::invariants_hold(&P::load(w));
            if code != 0 {
                f.add(Faults { err: ERR_INVARIANT, inv: code });
            }
        });
        Ok(faults.into_iter().fold(Faults::default(), |mut a, f| {
            a.add(f);
            a
        }))
    }

    fn expand_recs(&mut self, recs: &[&[u8]], seed: bool, out: &mut Misses) -> Result<Expanded> {
        let z = self.serial.expect("a search of records only with the model's serializer");
        let probes = if recs.len() == 1 { MAX_PROBE } else { PROBES };
        let (level, hot, inline) = (&self.level, &self.hot, self.inline);
        let worker = || RecWorker { sink: LevelSink::<P>::bounded(level, probes).records(z, hot), buf: vec![0u64; P::W], begun: false };
        // each record is read back into the worker's nursery, and each new successor the hot
        // tier lacks written out as it comes
        let sinks: Vec<LevelSink<P>> = if seed {
            let mut w = worker();
            for (i, r) in recs.iter().enumerate() {
                nursery_run(&mut w.begun, i);
                z.decode(r, &mut w.buf);
                w.sink.emit(&P::load(&w.buf));
            }
            vec![w.sink]
        } else {
            let deadlock = P::meta().check_deadlock;
            par_over_at(&[recs], self.threads, worker, |w, i, r| {
                nursery_run(&mut w.begun, i);
                z.decode(r, &mut w.buf);
                if P::successors(&P::load(&w.buf), inline, &mut w.sink) == 0 && deadlock {
                    w.sink.err |= ERR_DEADLOCK;
                }
            })
            .into_iter()
            .map(|w| w.sink)
            .collect()
        };
        // a worker that ran on this thread leaves its last run open
        nursery::chunk_end();

        let mut c = Counts::default();
        let mut full = false;
        for s in &sinks {
            full |= s.err & ERR_TABLE_FULL != 0;
            c.gen_all += s.gen_all;
            c.gen_in += s.gen_in;
            c.expand.add(Faults { err: s.err, inv: s.inv });
        }
        // every key in the level table came from this span, so clearing their slots empties
        // it, as `expand` does; the misses' invariants are checked once the runs show which
        // are new, in `check_new_recs`
        let slots: Vec<&[usize]> = sinks.iter().map(|s| &s.slots[..]).collect();
        par_over(&slots, self.threads, || (), |_, &slot| level.0[slot].store(0, Ordering::Relaxed));
        drop(slots);
        for s in sinks {
            out.append(&s.misses);
        }

        if full {
            // a pruned successor is never a miss, so the invariant it failed rides along here
            return Ok(Expanded::Overflow(Faults { err: c.expand.err & (ERR_DEADLOCK | ERR_ENCODING | ERR_INVARIANT), inv: c.expand.inv }));
        }
        Ok(Expanded::Done(c))
    }

    fn check_new_recs(&mut self, m: &Misses) -> Result<Faults> {
        let z = self.serial.expect("a search of records only with the model's serializer");
        let recs: Vec<&[u8]> = m.each_rec().collect();
        let faults = par_over_at(&[&recs[..]], self.threads, || (Faults::default(), vec![0u64; P::W], false), |(f, buf, begun), i, r| {
            nursery_run(begun, i);
            z.decode(r, buf);
            let code = P::invariants_hold(&P::load(buf));
            if code != 0 {
                f.add(Faults { err: ERR_INVARIANT, inv: code });
            }
        });
        nursery::chunk_end();
        Ok(faults.into_iter().fold(Faults::default(), |mut a, (f, _, _)| {
            a.add(f);
            a
        }))
    }

    fn checks_new(&self) -> bool {
        true
    }

    fn grow_level(&mut self) -> Result<bool> {
        // slot_of's multiply-shift takes 32 bits
        let slots = self.level.0.len() as u64 * 2;
        if !self.grow || slots > 1 << 32 {
            return Ok(false);
        }

        eprintln!("one state's successors overflow the level table; growing it to {slots} slots");
        // the overflow left the table empty
        self.level = FpTable::new(slots);
        Ok(true)
    }

    fn end_level(&mut self) -> Result<()> {
        // `expand` leaves the level table empty
        Ok(())
    }

    fn insert(&mut self, _words: &[u64], fps: &[u64]) -> Result<u64> {
        let hot = &self.hot;
        Ok(par_over(&[fps], self.threads, || 0u64, |lost, &fp| *lost += u64::from(!hot.add(fp))).into_iter().sum())
    }

    fn grow_hot(&mut self, f: &mut dyn FnMut(Vec<u64>) -> Result<()>) -> Result<bool> {
        let bucket = cset::WORDS as u64 * 8;
        let old = self.hot.g;
        let room = (self.hot_max / bucket).min(1 << 32);
        // twice the buckets, within the room, worth it only at half as many again. On Linux the
        // old tier's pages go back to the system as its keys move, so the new tier alone must
        // fit the room; elsewhere both are held until the move ends
        let fits = if RELEASES { room } else { room.saturating_sub(old.nb) };
        let nb = (old.nb * 2).min(fits);
        if nb < old.nb + old.nb / 2 {
            return Ok(false);
        }

        let t = Instant::now();
        let hot = CSet::new(nb)?;
        // the keys are distinct, as inserts need, apart from a copy a retried batch left
        const PIECE: u64 = 1 << 20;
        let mut lost = Vec::new();
        let mut j = 0;
        while j < old.nb {
            let n = PIECE.min(old.nb - j);
            let keys = decode(&old, j, n, |b| std::array::from_fn(|k| self.hot.word(b, k).load(Ordering::Relaxed)), self.threads);
            lost.extend(par_over(&[&keys[..]], self.threads, Vec::new, |v, &k| {
                if !hot.add(k) {
                    v.push(k);
                }
            }).concat());
            release(&self.hot.w[(j * cset::WORDS as u64) as usize..((j + n) * cset::WORDS as u64) as usize]);
            j += n;
        }

        self.hot = hot;
        self.hot_grows += 1;
        eprintln!("compact set grown to {nb} buckets ({}) in {:.1} s", crate::generated::human_bytes(nb * bucket), t.elapsed().as_secs_f64());
        if !lost.is_empty() {
            f(lost)?;
        }
        Ok(true)
    }

    fn flush_hot(&mut self, piece: u64, f: &mut dyn FnMut(Vec<u64>) -> Result<()>) -> Result<()> {
        let g = self.hot.g;
        let step = (piece / g.per as u64).max(1);
        let hot = &self.hot;
        let mut j = 0;
        while j < g.nb {
            let n = step.min(g.nb - j);
            f(decode(&g, j, n, |b| std::array::from_fn(|k| hot.word(b, k).load(Ordering::Relaxed)), self.threads))?;
            j += n;
        }

        let words: &[_] = &self.hot.w;
        par_over(&[words], self.threads, || (), |_, a| a.store(0, Ordering::Relaxed));
        Ok(())
    }
}

/// Whether `release` gives memory back to the system
const RELEASES: bool = cfg!(target_os = "linux");

/// Gives the pages wholly inside `words` back to the system, which reads them as zeros from
/// then on: for a hot tier whose keys have moved to a bigger one, so the two never take all
/// their memory at once. Nothing on other systems
fn release(words: &[std::sync::atomic::AtomicU64]) {
    #[cfg(target_os = "linux")]
    {
        const PAGE: usize = 4096;
        let start = words.as_ptr() as usize;
        let end = start + std::mem::size_of_val(words);
        let (a, b) = (start.div_ceil(PAGE) * PAGE, end / PAGE * PAGE);
        if b > a {
            // SAFETY: [a, b) is whole pages inside the slice, which the caller holds through
            // `&mut self` and reads no more; MADV_DONTNEED on private anonymous memory only
            // makes later reads see zeros, and the slice is dropped without being read again
            unsafe { libc::madvise(a as *mut libc::c_void, b - a, libc::MADV_DONTNEED) };
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = words;
}

/// The largest power of two at most `n`, and at least `lo`
fn floor_pow2(n: u64, lo: u64) -> u64 {
    let n = n.max(lo).max(1);
    1 << (63 - n.leading_zeros())
}

/// Load at most at which the table's keys go into a hot tier of their own: the hot tier
/// flushes at 0.85, so this leaves room for the search to go on in memory
const HOT_TAKES_LOAD: f64 = 0.7;
/// Load the hot tier that takes the table's keys starts at, growing (twice the buckets, as the
/// table doubles) as it fills, so it holds memory in step with the states it holds
const HOT_START_LOAD: f64 = 0.4;

/// Carries on with the compact set and the spill tier a plain CPU search (`gen-cpu-bfs`
/// without `--slots`) whose table can grow no further within `a.ram`, under a level table of
/// `a.ram / 16` bytes (2^20..=2^26 slots).
///
/// When the budget leaves room beside the table, the frontier, the level table and the level
/// loop's working memory for a hot tier that holds the table's keys at most `HOT_TAKES_LOAD`
/// full, as it does when the table filled at its most slots with memory to spare, the keys go
/// into a hot tier that starts `HOT_START_LOAD` full and may grow into that room, up to what
/// leaves a quarter of the budget for runs and frontier chunks (`Engine::grow_hot`), so the visited set stays in memory at about 6
/// bytes a state rather than the table's 8 bytes a slot; a key it finds no entry for goes to a
/// run. Otherwise the table's keys become sorted runs a piece at a time and the hot tier takes
/// `a.ram / 4`; while the keys move, the runs stay in host memory within what the table and
/// the frontier leave of the budget, or a quarter of it if that is more, and the rest go to
/// files under `a.dir`.
///
/// Either way the table is then freed, and runs and frontier chunks may take what the budget
/// leaves beside the hot tier, the level table and the level loop's working memory, at least a
/// quarter of it, before they go to files. `start` is when the
/// search began, and `extra` its summary's extra fields so far
pub(crate) fn resume<P: Spec>(inline: bool, threads: usize, table: FpTable, r: Handed<P>, a: &Auto, start: Instant, extra: Value) -> Result<Value> {
    // the level loop sizes its batches of misses and its flush pieces from a quarter of the
    // budget, as before the store's share of it was more
    let sizing = a.ram / 4;
    // 8 bytes a slot
    let slots = floor_pow2(a.ram / 16 / 8, 1 << 20).min(1 << 26);
    let chunk = chunk_of::<P>(slots, state_bytes(&r));
    let table_bytes = table.0.len() as u64 * 8;
    let keys: u64 = par_over(&[&table.0[..]], threads, || 0u64, |n, s| *n += u64::from(s.load(Ordering::Relaxed) != 0)).into_iter().sum();
    // the hot tier is allocated while the table still holds its keys, and leaves runs and
    // frontier chunks at least a quarter of the budget once the table is freed, as the frontier
    // grows level by level
    let loop_ram = working(slots, 0, chunk, state_bytes(&r), sizing, min_batch(&r));
    let room = a.ram.saturating_sub(table_bytes + r.frontier_bytes() + loop_ram).min(a.ram.saturating_sub(sizing + loop_ram));
    let nb = (room / (cset::WORDS as u64 * 8)).min(1 << 32);
    let takes = nb >= cset::MIN_NB && keys as f64 <= (nb * cset::Geo::new(nb).per as u64) as f64 * HOT_TAKES_LOAD;
    if takes {
        return resume_hot::<P>(inline, threads, table, keys, nb, slots, r, a, start, extra);
    }

    let moving = a.ram.saturating_sub(table.0.len() as u64 * 8 + r.frontier_bytes()).max(sizing);
    let cfg = Config { dir: a.dir.clone(), ram: moving };
    let mut store = Store::new(&cfg, threads)?;
    // each slot holds its key at most once, so the pieces need no dedup, and runs that share
    // no key never drop one merging
    let piece = (sizing / 4 / 8).max(MIN_PIECE) as usize;
    let t_runs = Instant::now();
    for slots in table.0.chunks(piece) {
        let mut keys: Vec<u64> = par_over(&[slots], threads, Vec::new, |v, s| {
            let k = s.load(Ordering::Relaxed);
            if k != 0 {
                v.push(k);
            }
        })
        .concat();
        par_sort(&mut keys, |&k| k, threads);
        store.add_run(keys)?;
    }

    drop(table);
    let runs_s = t_runs.elapsed().as_secs_f64();
    on_runs::<P>(inline, threads, store, r, a, start, extra, runs_s)
}

/// The rest of `resume` once every visited key is in `store`'s runs: the level loop under a
/// fresh hot tier of a quarter of the budget, the runs and frontier chunks taking what it
/// leaves beside the level loop
#[allow(clippy::too_many_arguments)]
fn on_runs<P: Spec>(inline: bool, threads: usize, mut store: Store, mut r: Handed<P>, a: &Auto, start: Instant, mut extra: Value, runs_s: f64) -> Result<Value> {
    let sizing = a.ram / 4;
    let slots = floor_pow2(a.ram / 16 / 8, 1 << 20).min(1 << 26);
    let chunk = chunk_of::<P>(slots, state_bytes(&r));
    let nb = floor_pow2(a.ram / 4 / cset::WORDS as u64 / 8, cset::MIN_NB).min(1 << 32);
    store.set_budget(a.ram.saturating_sub(working(slots, nb, chunk, state_bytes(&r), sizing, min_batch(&r))).max(sizing));
    let mut eng = Cpu::<P> { level: FpTable::new(slots), hot: CSet::new(nb)?, threads, inline, chunk: chunk as usize, grow: true, hot_max: 0, hot_grows: 0, serial: r.serial.map(|(z, _)| z), _p: PhantomData };
    r.held = 0;
    let (tot, spill) = super::resume::<P, _>(&mut eng, store, sizing, threads, r)?;
    extra["auto"]["table_to_runs_s"] = json!(runs_s);
    Ok(finish::<P>(&eng, slots, tot, spill, start, extra))
}

/// `resume` for a search whose table's keys moved into the sharded compact set as the table
/// reached `Auto::compact_slots`, and which then reached the budget: the table's keys and the
/// set's become sorted runs, the set's a shard at a time in ascending order, each shard given
/// back as its keys move, so the runs may take the memory the set gave back before they go
/// to files under `a.dir`. The search then carries on as `resume` does once the table's keys
/// are runs
#[allow(clippy::too_many_arguments)]
pub(crate) fn resume_compact<P: Spec>(inline: bool, threads: usize, table: FpTable, hot: Shards, r: Handed<P>, a: &Auto, start: Instant, extra: Value) -> Result<Value> {
    let sizing = a.ram / 4;
    let front = r.frontier_bytes();
    let mut left = table.0.len() as u64 * 8 + hot.bytes();
    // the runs held in memory may take what the set and the table give back, but no more than
    // the level loop leaves them once it starts (`on_runs`): a run stays in memory once there
    let slots = floor_pow2(a.ram / 16 / 8, 1 << 20).min(1 << 26);
    let nb = floor_pow2(a.ram / 4 / cset::WORDS as u64 / 8, cset::MIN_NB).min(1 << 32);
    let after = a.ram.saturating_sub(working(slots, nb, chunk_of::<P>(slots, state_bytes(&r)), state_bytes(&r), sizing, min_batch(&r)));
    let room = |left: u64| a.ram.saturating_sub(left + front).min(after).max(sizing);
    let mut store = Store::new(&Config { dir: a.dir.clone(), ram: room(left) }, threads)?;
    let piece = (sizing / 4 / 8).max(MIN_PIECE) as usize;
    let t_runs = Instant::now();
    // the table's keys, which the set lacks, each at most once, so the pieces need no dedup
    for slots in table.0.chunks(piece) {
        let mut keys: Vec<u64> = par_over(&[slots], threads, Vec::new, |v, s| {
            let k = s.load(Ordering::Relaxed);
            if k != 0 {
                v.push(k);
            }
        })
        .concat();
        par_sort(&mut keys, |&k| k, threads);
        store.add_run(keys)?;
    }
    left -= table.0.len() as u64 * 8;
    drop(table);

    // each shard's keys lie below the next one's, so shards sorted one by one and laid end to
    // end make a sorted run
    let mut run: Vec<u64> = Vec::new();
    hot.drain(|mut keys, freed| {
        par_sort(&mut keys, |&k| k, threads);
        if run.is_empty() {
            run = Vec::with_capacity(piece.max(keys.len()) + keys.len());
        }
        run.extend_from_slice(&keys);
        drop(keys);
        left -= freed;
        if run.len() >= piece {
            store.set_budget(room(left));
            store.add_run(std::mem::take(&mut run))?;
        }
        Ok(())
    })?;
    if !run.is_empty() {
        store.add_run(run)?;
    }
    let runs_s = t_runs.elapsed().as_secs_f64();
    on_runs::<P>(inline, threads, store, r, a, start, extra, runs_s)
}

/// `resume` with a hot tier that takes the table's `keys` keys and may grow to `room` buckets
#[allow(clippy::too_many_arguments)]
fn resume_hot<P: Spec>(inline: bool, threads: usize, table: FpTable, keys: u64, room: u64, slots: u64, mut r: Handed<P>, a: &Auto, start: Instant, mut extra: Value) -> Result<Value> {
    let sizing = a.ram / 4;
    let chunk = chunk_of::<P>(slots, state_bytes(&r));
    let t_hot = Instant::now();
    // the buckets that hold the keys at the starting load, within the room; random inserts
    // touch every page of the tier, so a tier sized to the room would hold all of it at once
    let mut nb = cset::MIN_NB;
    while nb < room && (keys as f64) > (nb * cset::Geo::new(nb).per as u64) as f64 * HOT_START_LOAD {
        nb = (nb * 2).min(room);
    }
    let hot_max = room * cset::WORDS as u64 * 8;
    let hot = CSet::new(nb)?;
    // the table's keys are distinct, as the hot tier's inserts need; one it finds no entry for
    // goes to a run, which the level loop looks up as any other
    let lost: Vec<u64> = par_over(&[&table.0[..]], threads, Vec::new, |v, s| {
        let k = s.load(Ordering::Relaxed);
        if k != 0 && !hot.add(k) {
            v.push(k);
        }
    })
    .concat();
    drop(table);
    // at least a quarter of the budget, as the room the hot tier may grow into left it
    let cfg = Config { dir: a.dir.clone(), ram: a.ram.saturating_sub(working(slots, room, chunk, state_bytes(&r), sizing, min_batch(&r))) };
    let mut store = Store::new(&cfg, threads)?;
    let mut lost = lost;
    let n_lost = lost.len() as u64;
    par_sort(&mut lost, |&k| k, threads);
    store.add_run(lost)?;
    // the successors kept aside are misses of the table, which the level loop sifts through
    // the runs only, so those the hot tier now holds are dropped here
    r.pending.states.retain(|s| !hot.has(P::fingerprint(s)));
    r.pending.recs.retain_recs(|fp| !hot.has(fp));
    r.held = keys - n_lost;
    let hot_s = t_hot.elapsed().as_secs_f64();
    let mut eng = Cpu::<P> { level: FpTable::new(slots), hot, threads, inline, chunk: chunk as usize, grow: true, hot_max, hot_grows: 0, serial: r.serial.map(|(z, _)| z), _p: PhantomData };
    let (tot, spill) = super::resume::<P, _>(&mut eng, store, sizing, threads, r)?;
    extra["auto"]["table_to_hot_s"] = json!(hot_s);
    extra["auto"]["hot_keys"] = json!(keys - n_lost);
    extra["auto"]["hot_grows"] = json!(eng.hot_grows);
    extra["auto"]["hot_room_bytes"] = json!(hot_max);
    Ok(finish::<P>(&eng, slots, tot, spill, start, extra))
}

/// The summary of a search `resume` carried on
fn finish<P: Spec>(eng: &Cpu<P>, slots: u64, tot: crate::Totals, spill: Value, start: Instant, mut extra: Value) -> Value {
    let secs = start.elapsed().as_secs_f64();
    let g = eng.hot.g;
    extra["level_slots"] = json!(slots);
    extra["compact"] = json!({"buckets": g.nb, "entry_bits": g.wbits, "per_bucket": g.per, "bytes": g.bytes()});
    extra["spill"] = spill;
    extra["peak_rss"] = json!(peak_rss());
    summary::<P>("cpu", &tot, secs, extra)
}

/// The host memory the spill tier's level loop takes beside its store, for a level table of
/// `slots` slots, a hot tier of `nb` buckets, chunks of `chunk` states of `st` bytes each
/// (`state_bytes`), and a loop that sizes its batches and flush pieces from `sizing` bytes: the
/// two tables, one chunk of whole states being expanded, a batch of misses with up to one more
/// span's worth past it (their bytes and 16 each to sort them, and at least `min_batch` of
/// them), and one flush piece
fn working(slots: u64, nb: u64, chunk: u64, st: u64, sizing: u64, min_batch: u64) -> u64 {
    let per_miss = st + 16;
    let batch = (chunk * per_miss).max(sizing / 4).max(min_batch * per_miss);
    slots * 8 + nb * cset::WORDS as u64 * 8 + chunk * st + batch + chunk * per_miss + sizing / 4
}

/// States a frontier chunk, and a span of the level loop, hold under a level table of `slots`
/// slots: an eighth of them, or for a search of states of `st` bytes as many as take the bytes
/// that many states' words would, at least a block's worth. A record is several times a
/// state's words, and its span's successors are written out whole
fn chunk_of<P: Spec>(slots: u64, st: u64) -> u64 {
    let eighth = (slots / 8).max(1);
    (eighth * (P::W as u64 * 8) / st.max(1)).clamp((crate::packed::BLOCK as u64).min(eighth), eighth)
}

/// The fewest misses a batch of the search `r` hands over holds: `MIN_BATCH` of states, none
/// of records, whose batch also drains at a quarter of the loop's budget in bytes
fn min_batch<P: Spec>(r: &Handed<P>) -> u64 {
    if r.serial.is_some() { 0 } else { MIN_BATCH as u64 }
}

/// The bytes a state of the search `r` hands over takes in the level loop's working memory: its
/// words, or for a search of records a record unpacked, where it ends and its fingerprint, and
/// the reference a worker reads it through
fn state_bytes<P: Spec>(r: &Handed<P>) -> u64 {
    match r.serial {
        Some(_) => r.record_bytes() + 32,
        None => P::W as u64 * 8,
    }
}

/// `gen-cpu-bfs --compact <nb> --spill`: the hot tier holds `nb` buckets and the level table
/// `slots` slots, and a frontier chunk `slots / 8` states
pub(crate) fn run<P: Spec>(inline: bool, threads: usize, slots: u64, nb: u64, cfg: &Config, ck: &CheckpointArgs, deadlock: bool) -> Result<Value> {
    let mut ck = Session::open::<P>(ck, Mode::Spill, deadlock)?;
    let t_alloc = Instant::now();
    let mut eng = Cpu::<P> { level: FpTable::new(slots), hot: CSet::new(nb)?, threads, inline, chunk: (slots / 8).max(1) as usize, grow: false, hot_max: 0, hot_grows: 0, serial: None, _p: PhantomData };
    let alloc_s = t_alloc.elapsed().as_secs_f64();
    let start = Instant::now();
    let (tot, spill, paused) = search::<P, _>(&mut eng, cfg, threads, false, ck.as_mut(), deadlock, true)?;
    let secs = start.elapsed().as_secs_f64();
    let g = eng.hot.g;
    let out = summary::<P>("cpu", &tot, secs, json!({"threads": threads, "level_slots": slots, "alloc_s": alloc_s, "inline": inline, "compact": {"buckets": g.nb, "entry_bits": g.wbits, "per_bucket": g.per, "bytes": g.bytes()}, "spill": spill}));
    Ok(crate::checkpoint::reported(ck, out, paused))
}

#[cfg(all(test, not(feature = "sweep")))]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::generated::{Cause, Stopped, lm_c6, trace_diehard};

    /// The spill tier's search of `P` on a level table of `slots` slots that doubles when one
    /// state's successors overflow it if `grow`, with every run in host memory under `dir`
    fn tiny<P: Spec>(slots: u64, grow: bool, dir: &str) -> Result<(u64, u64, u64)> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/spill-tests").join(dir);
        std::fs::create_dir_all(&dir)?;
        let cfg = Config { dir, ram: 1 << 30 };
        let mut eng = Cpu::<P> { level: FpTable::new(slots), hot: CSet::new(1 << 16)?, threads: 4, inline: false, chunk: 1024, grow, hot_max: 0, hot_grows: 0, serial: None, _p: PhantomData };
        let (t, _, _) = search::<P, _>(&mut eng, &cfg, 4, false, None, P::meta().check_deadlock, true)?;
        Ok((t.distinct, t.gen_all, t.depth))
    }

    fn stopped(r: Result<(u64, u64, u64)>) -> Stopped {
        r.expect_err("a stopped run").downcast::<Stopped>().expect("a spec error")
    }

    #[test]
    fn a_level_table_one_states_successors_overflow_grows_and_keeps_the_counts() {
        let want = tiny::<lm_c6::Params>(1 << 16, false, "grow-lm-fixed").expect("lm_c6 holds");
        assert_eq!(want, (724_274, 2_729_079, 61));
        assert_eq!(tiny::<lm_c6::Params>(2, true, "grow-lm-tiny").expect("lm_c6 holds"), want);

        let err = tiny::<lm_c6::Params>(2, false, "grow-lm-off").expect_err("a full level table");
        assert!(err.to_string().contains("table full"), "{err:#}");
    }

    #[test]
    fn a_violation_among_one_states_overflowing_successors_is_found() {
        let want = stopped(tiny::<trace_diehard::Params>(1 << 16, false, "grow-dh-fixed"));
        assert!(matches!(want.cause, Cause::Invariant { .. }), "{:?}", want.cause);
        let got = stopped(tiny::<trace_diehard::Params>(2, true, "grow-dh-tiny"));
        assert_eq!(got.cause, want.cause);
        assert_eq!(got.other, 0);

        // without growing, the overflowing states' successors are dropped and the jugs never
        // reach 4 gallons
        let err = tiny::<trace_diehard::Params>(2, false, "grow-dh-off").expect_err("a full level table");
        assert!(err.downcast_ref::<Stopped>().is_none_or(|s| !matches!(s.cause, Cause::Invariant { .. })), "{err:#}");
        assert!(err.to_string().contains("table full"), "{err:#}");
    }
}

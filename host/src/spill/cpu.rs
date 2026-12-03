//! The CPU engine: the compact search's level table and compact set in host memory, standing in
//! for the device ones, so `gen-cpu-bfs --spill` runs the level loop `gen-gpu-bfs --spill` runs

use std::marker::PhantomData;
use std::sync::atomic::Ordering;
use std::time::Instant;

use color_eyre::eyre::Result;
use serde_json::{Value, json};

use super::{Config, Counts, Engine, Expanded, Faults, Misses, decode, search};
use crate::checkpoint::{CheckpointArgs, Mode, Session};
use crate::cset;
use crate::generated::{CSet, FpTable, GenSink, LevelSink, Spec, first_failure, par_over, summary};
use crate::{ERR_DEADLOCK, ERR_ENCODING, ERR_INVARIANT, ERR_TABLE_FULL, MAX_PROBE};

/// Probes after which a level-table insert overflows the span; linear probing at half load
/// averages under three
const PROBES: u32 = 64;

/// `par_over`, on this thread when the work fits the one chunk `par_over` would hand a single
/// worker anyway; small spans are common here, and spawning a thread costs more than they do
fn par<T: Sync, S: Send, V: AsRef<[T]> + Sync>(segs: &[V], threads: usize, init: impl Fn() -> S + Sync, f: impl Fn(&mut S, &T) + Sync) -> Vec<S> {
    if segs.iter().map(|s| s.as_ref().len()).sum::<usize>() > 1024 {
        return par_over(segs, threads, init, f);
    }

    let mut st = init();
    for x in segs.iter().flat_map(|s| s.as_ref()) {
        f(&mut st, x);
    }

    vec![st]
}

pub(crate) struct Cpu<P: Spec> {
    level: FpTable,
    hot: CSet,
    threads: usize,
    inline: bool,
    chunk: usize,
    _p: PhantomData<P>,
}

/// The filter's worker state: misses, packed, with their fingerprints
#[derive(Default)]
struct Fresh {
    words: Vec<u64>,
    fps: Vec<u64>,
    err: u64,
    inv: u32,
}

impl<P: Spec> Engine<P> for Cpu<P> {
    fn chunk(&self) -> usize {
        self.chunk
    }

    fn geo(&self) -> cset::Geo {
        self.hot.g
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
            par(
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
            c.faults.add(Faults { err: s.err, inv: s.inv });
            cands.extend(s.cand.0);
        }

        if full {
            let mut f = Faults { err: c.faults.err & (ERR_DEADLOCK | ERR_ENCODING | ERR_INVARIANT), inv: c.faults.inv };
            // a span of one state cannot run again, so the run stops on it: the successors the
            // table took are checked first, as the plain search checks what it inserted before
            // it reports the full table
            if states[0].len() == 1 {
                for &(s, fp, _) in cands.iter().flatten() {
                    let code = if self.hot.has(fp) { 0 } else { P::invariants_hold(&s) };
                    if code != 0 {
                        f.err |= ERR_INVARIANT;
                        f.inv = first_failure(f.inv, code);
                    }
                }
            }

            // every key in the level table came from this chunk, so clearing their slots
            // empties it
            for &(_, _, slot) in cands.iter().flatten() {
                level.0[slot].store(0, Ordering::Relaxed);
            }

            return Ok(Expanded::Overflow(f));
        }
        let hot = &self.hot;
        let fresh = par(&cands, self.threads, Fresh::default, |f, &(s, fp, slot)| {
            level.0[slot].store(0, Ordering::Relaxed);
            if !hot.has(fp) {
                let code = P::invariants_hold(&s);
                if code != 0 {
                    f.err |= ERR_INVARIANT;
                    f.inv = first_failure(f.inv, code);
                }

                f.words.extend_from_slice(s.as_ref());
                f.fps.push(fp);
            }
        });
        for f in fresh {
            c.faults.add(Faults { err: f.err, inv: f.inv });
            out.words.extend(f.words);
            out.fps.extend(f.fps);
        }

        Ok(Expanded::Done(c))
    }

    fn init_pruned(&self) -> Faults {
        Faults::init_pruned::<P>()
    }

    fn end_level(&mut self) -> Result<()> {
        // `expand` leaves the level table empty
        Ok(())
    }

    fn insert(&mut self, _words: &[u64], fps: &[u64]) -> Result<u64> {
        let hot = &self.hot;
        Ok(par(&[fps], self.threads, || 0u64, |lost, &fp| *lost += u64::from(!hot.add(fp))).into_iter().sum())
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
        par(&[words], self.threads, || (), |_, a| a.store(0, Ordering::Relaxed));
        Ok(())
    }
}

/// `gen-cpu-bfs --compact <nb> --spill`: the hot tier holds `nb` buckets and the level table
/// `slots` slots, and a frontier chunk `slots / 8` states
pub(crate) fn run<P: Spec>(inline: bool, threads: usize, slots: u64, nb: u64, cfg: &Config, ck: &CheckpointArgs) -> Result<Value> {
    let mut ck = Session::open::<P>(ck, Mode::Spill)?;
    let t_alloc = Instant::now();
    let mut eng = Cpu::<P> { level: FpTable::new(slots), hot: CSet::new(nb)?, threads, inline, chunk: (slots / 8).max(1) as usize, _p: PhantomData };
    let alloc_s = t_alloc.elapsed().as_secs_f64();
    let start = Instant::now();
    let (tot, spill, paused) = search::<P, _>(&mut eng, cfg, threads, false, ck.as_mut())?;
    let secs = start.elapsed().as_secs_f64();
    let g = eng.hot.g;
    let out = summary::<P>("cpu", &tot, secs, json!({"threads": threads, "level_slots": slots, "alloc_s": alloc_s, "inline": inline, "compact": {"buckets": g.nb, "entry_bits": g.wbits, "per_bucket": g.per, "bytes": g.bytes()}, "spill": spill}));
    Ok(crate::checkpoint::reported(ck, out, paused))
}

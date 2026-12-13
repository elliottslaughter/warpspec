//! The host's side of the spill tier (`--spill`): its command-line flags, the `Shape` a
//! generated model gives the shared level loop in model/spill.rs, the checkpoint format the
//! loop saves through, and the two engines it drives, the CPU twins of the kernels (`cpu.rs`)
//! and the kernels themselves (`gpu.rs`). docs/architecture.md, "Spilling to host memory and
//! disk", has the design

pub(crate) mod cpu;
#[cfg(feature = "gpu")]
pub(crate) mod gpu;

// shared with the in-process CUDA backend, which has no Rust model
#[path = "../../model/spill.rs"]
mod tier;

use std::path::PathBuf;

use color_eyre::eyre::{Result, eyre};
use serde_json::Value;

use crate::Totals;
use crate::checkpoint::{Kind, Loaded, Out, Session, Stage};
use crate::generated::{Spec, check, init_error, init_pruned_inv, mask_deadlock};
use tier::{Checkpoints, Handover, Put, Records, Resume, Save, Shape};
pub(crate) use tier::{Config, Counts, Engine, Expanded, Faults, MIN_BATCH, MIN_PIECE, Misses, SpillTotals, Store, as_bytes, as_bytes_mut, decode, first_failure, par_sort};

/// `--spill` and `--spill-ram`, as the command line gives them
#[derive(clap::Args, Clone, Debug, Default)]
pub struct SpillArgs {
    /// With --compact: once the visited set or the frontier outgrows the compact set and its
    /// buffers, keep the rest in host memory and then in files under this directory (put it on
    /// a fast disk). Exact, and off by default
    #[arg(long, value_name = "DIR")]
    pub spill: Option<PathBuf>,
    /// Host memory the spilled fingerprints and frontier chunks may take before they go to
    /// files, in bytes with an optional K, M, G or T suffix [default: half the memory
    /// available when the run starts]
    #[arg(long, value_name = "BYTES", requires = "spill", value_parser = parse_bytes)]
    pub spill_ram: Option<u64>,
}

impl SpillArgs {
    /// The tier's settings, or None without `--spill`
    pub fn config(&self) -> Result<Option<Config>> {
        let Some(dir) = &self.spill else { return Ok(None) };
        let ram = match self.spill_ram {
            Some(r) => r,
            None => crate::memory::available().map(|a| a / 2).ok_or_else(|| eyre!("cannot read the memory available on this system; pass --spill-ram"))?,
        };
        Ok(Some(Config { dir: dir.clone(), ram }))
    }
}

/// A byte count such as `0`, `4096`, `512M`, `64G` or `1TiB`
pub fn parse_bytes(s: &str) -> Result<u64, String> {
    let t = s.trim();
    let t = t.strip_suffix("iB").or_else(|| t.strip_suffix('B')).unwrap_or(t);
    let (num, shift) = match t.chars().last() {
        Some('K' | 'k') => (&t[..t.len() - 1], 10),
        Some('M' | 'm') => (&t[..t.len() - 1], 20),
        Some('G' | 'g') => (&t[..t.len() - 1], 30),
        Some('T' | 't') => (&t[..t.len() - 1], 40),
        _ => (t, 0),
    };
    num.replace('_', "").parse::<u64>().ok().and_then(|n| n.checked_mul(1 << shift)).ok_or_else(|| format!("expected a byte count such as 512M or 64G, not {s:?}"))
}

/// The fingerprints of the states `words` holds, across `threads`
#[cfg(feature = "gpu")]
pub(crate) fn fingerprints<P: Spec>(words: &[u64], threads: usize) -> Vec<u64> {
    let n = words.len() / P::W;
    let part = n.div_ceil(tier::workers(n, threads)).max(1);
    let pieces: Vec<Vec<u64>> = std::thread::scope(|sc| {
        let hs: Vec<_> = words.chunks(part * P::W).map(|c| sc.spawn(move || c.chunks_exact(P::W).map(|s| P::fingerprint(&P::load(s))).collect())).collect();
        hs.into_iter().map(|h| h.join().expect("fingerprint worker panicked")).collect()
    });
    pieces.concat()
}

/// Runs the shared level loop on `eng` for the model `P`, as `tier::search` describes,
/// reporting deadlocks when `deadlock`; the engines find them as the cfg says. `pruned` when
/// the engine checks the states CONSTRAINT prunes, so Init's pruned states join them
#[allow(clippy::too_many_arguments)]
pub(crate) fn search<P: Spec, E: Engine>(eng: &mut E, cfg: &Config, threads: usize, levels: bool, ck: Option<&mut Session>, deadlock: bool, pruned: bool) -> Result<(Totals, Value, bool)> {
    let init: Vec<u64> = P::init().iter().flat_map(|x| x.as_ref().iter().copied()).collect();
    // the first level the tier checks is Init's, after which TLC stops where a later branch
    // of Init raises its error, or evaluating the VIEW of the next initial state fails
    let seeded = std::cell::Cell::new(false);
    let check = |err: u64, inv: u32| {
        check::<P>(mask_deadlock(err, deadlock), inv)?;
        if !seeded.replace(true) {
            init_error::<P>()?;
        }
        Ok(())
    };
    let inv = if pruned { init_pruned_inv::<P>() } else { 0 };
    let init_faults = Faults { err: if inv != 0 { crate::ERR_INVARIANT } else { 0 }, inv };
    let shape = Shape { w: P::W, init: &init, init_generated: P::meta().init_generated, check: &check, table_full: crate::ERR_TABLE_FULL, init_faults, orbits: orbits::<P>() };
    let (t, report, paused) = tier::search(eng, &shape, cfg, threads, levels, ck.map(|c| c as &mut dyn Checkpoints))?;
    Ok((totals(&t), report, paused))
}

/// A search the plain CPU search began with an auto-sized table and hands over partway through
/// a level, once its table can grow no further within the memory budget. Its visited states
/// are the table's keys, which go to the spill tier's runs
pub(crate) struct Handed<P: Spec> {
    /// The levels before this one, with this one's depth and width counted
    pub tot: Totals,
    /// Whether this level is Init's, whose states go through the emit site unexpanded
    pub seed: bool,
    /// This level's states not yet expanded, packed
    pub cur: Vec<crate::packed::Block>,
    /// The next level's states found so far, all in the table, packed
    pub next: Vec<crate::packed::Block>,
    /// Successors found so far that the table had no room for, which may be new or not
    pub pending: crate::generated::Waiting<P::St>,
    /// What expanding this level's states before `cur` counted, its errors as expansion errors
    pub acc: Counts,
    /// Whether the run reports a state with no successor as a deadlock
    pub deadlock: bool,
    /// Keys the engine's hot tier holds already, the table's keys it took; the rest of the
    /// visited states are in the store's runs
    pub held: u64,
    /// The model's serializer, when the plain search kept a serialized frontier: the spill tier
    /// then keeps records too, and its frontier chunks are packed with `codec`
    pub serial: Option<(&'static dyn crate::serial::StateSerial, &'static crate::packed::Codec)>,
    /// `record_bytes`, once worked out
    pub rec_bytes: std::cell::OnceCell<u64>,
}

impl<P: Spec> Handed<P> {
    /// Bytes the frontier handed over holds: this level's states, the next level's so far and
    /// the successors kept aside
    pub fn frontier_bytes(&self) -> u64 {
        let packed: u64 = self.cur.iter().chain(&self.next).map(crate::packed::Block::bytes).sum();
        packed + self.pending.bytes(std::mem::size_of::<P::St>() as u64)
    }

    /// The bytes a record takes unpacked, about, worked out once: the mean over the first block
    /// of records handed over, in memory or spooled, else over a block of Init's states written
    /// out, else over the waiting records; a state's words when there is no record to measure
    pub fn record_bytes(&self) -> u64 {
        *self.rec_bytes.get_or_init(|| {
            let words = (P::W * 8) as u64;
            let Some((z, _)) = self.serial else { return words };
            let blocks = || self.cur.iter().chain(&self.next);
            let (mut total, mut n) = (0u64, 0u64);
            if let Some(b) = blocks().find(|b| b.var && b.n > 0) {
                b.each_rec(|r| {
                    total += r.len() as u64;
                    n += 1;
                });
            } else if let Some(b) = blocks().find(|b| !b.var && b.n > 0) {
                let (mut one, mut rec) = (vec![0u64; P::W], Vec::new());
                b.each(P::W, &mut one, |st| {
                    rec.clear();
                    z.encode(st, &mut rec);
                    total += rec.len() as u64;
                    n += 1;
                });
            } else {
                total = self.pending.recs.recs.len() as u64;
                n = self.pending.recs.fps.len() as u64;
            }
            if n == 0 { words } else { (total / n).max(words) }
        })
    }
}

/// Carries on the search `r` hands over on `eng`, whose `store`'s runs and hot tier (with
/// `r.held` keys) hold every state visited so far; the totals and the tier's report
pub(crate) fn resume<P: Spec, E: Engine>(eng: &mut E, store: Store, ram: u64, threads: usize, r: Handed<P>) -> Result<(Totals, Value)> {
    // the waiting successors are misses of the hot tier (the engine dropped those it holds),
    // whose invariants the tier checks once the runs show which are new; those of a serialized
    // frontier wait as records already
    let recs = r.serial.map(|(_, codec)| Records { codec: Some(codec), bytes: r.record_bytes() });
    let serial = r.serial.map(|(z, _)| z);
    debug_assert!(serial.is_none() || r.pending.states.is_empty());
    let mut pending = r.pending.recs;
    for st in &r.pending.states {
        pending.words.extend_from_slice(st.as_ref());
        pending.fps.push(P::fingerprint(st));
    }

    drop(r.pending.states);
    let cur = r.cur;
    let next = r.next;
    let h = Handover {
        tot: spill_totals(&r.tot),
        seed: r.seed,
        // each block is freed once it is in the frontier
        cur: Box::new(move |out| put_blocks::<P>(out, cur, serial)),
        next: Box::new(move |out| put_blocks::<P>(out, next, serial)),
        pending,
        acc: r.acc,
        held: r.held,
        recs,
    };
    let deadlock = r.deadlock;
    let check = |err: u64, inv: u32| check::<P>(mask_deadlock(err, deadlock), inv);
    // Init's pruned failures, when this is Init's level, are among the handed-over counts
    let shape = Shape { w: P::W, init: &[], init_generated: 0, check: &check, table_full: crate::ERR_TABLE_FULL, init_faults: Faults::default(), orbits: orbits::<P>() };
    let (t, report) = tier::resume(eng, &shape, store, ram, threads, h)?;
    Ok((totals(&t), report))
}

/// Whether one fingerprint of `P` stands for several states, under the cfg's SYMMETRY or VIEW
pub(crate) fn orbits<P: Spec>() -> bool {
    P::meta().symmetry || P::meta().view
}

/// Puts the states of `blocks` about 2^16 at a time, each block freed once its states are put;
/// with `serial`, into a frontier of records: blocks of records as they are, blocks of states
/// (Init's level, whose handles are the seed's) written out
fn put_blocks<P: Spec>(out: &mut dyn Put, blocks: Vec<crate::packed::Block>, serial: Option<&'static dyn crate::serial::StateSerial>) -> Result<()> {
    if let Some(z) = serial {
        let mut rec = Vec::new();
        let mut one = vec![0u64; P::W];
        for b in blocks {
            let b = b.loaded();
            let mut err = Ok(());
            if b.var {
                b.each_rec(|r| {
                    if err.is_ok() {
                        err = out.put_rec(r);
                    }
                });
            } else {
                b.each(P::W, &mut one, |s| {
                    if err.is_ok() {
                        rec.clear();
                        z.encode(s, &mut rec);
                        err = out.put_rec(&rec);
                    }
                });
            }
            err?;
        }
        return Ok(());
    }
    const PIECE: usize = 1 << 16;
    let mut words = Vec::with_capacity(PIECE * P::W);
    let mut one = vec![0u64; P::W];
    for b in blocks {
        b.each(P::W, &mut one, |s| words.extend_from_slice(s));
        if words.len() >= PIECE * P::W {
            out.put(&words)?;
            words.clear();
        }
    }

    if !words.is_empty() {
        out.put(&words)?;
    }

    Ok(())
}

fn totals(t: &SpillTotals) -> Totals {
    Totals { gen_all: t.gen_all, gen_in: t.gen_in, distinct: t.distinct, depth: t.depth, widest: t.widest }
}

fn spill_totals(t: &Totals) -> SpillTotals {
    SpillTotals { gen_all: t.gen_all, gen_in: t.gen_in, distinct: t.distinct, depth: t.depth, widest: t.widest }
}

impl Checkpoints for Session {
    fn take_resume(&mut self) -> Option<Box<dyn Resume>> {
        Session::take_resume(self).map(|l| Box::new(l) as Box<dyn Resume>)
    }

    fn boundary(&mut self, tot: &SpillTotals, write: &mut dyn FnMut(&mut dyn Save) -> Result<()>) -> Result<bool> {
        Session::boundary(self, &totals(tot), |st| write(st))
    }
}

impl Resume for Loaded {
    fn totals(&self) -> SpillTotals {
        spill_totals(&self.tot)
    }

    fn segments(&self) -> Vec<Option<u64>> {
        Loaded::segments(self).iter().map(|seg| (seg.kind == Kind::Sorted).then(|| seg.words())).collect()
    }

    fn read_keys(&self, i: usize, threads: usize, f: &mut dyn FnMut(&[u64]) -> Result<()>) -> Result<()> {
        Loaded::read_keys(self, &Loaded::segments(self)[i], threads, f)
    }

    fn read_frontier(&self, w: usize, f: &mut dyn FnMut(&[u64]) -> Result<()>) -> Result<()> {
        Loaded::read_frontier(self, w, f)
    }
}

impl Save for Stage {
    fn sorted(&mut self, f: &mut dyn FnMut(&mut dyn Put) -> Result<()>) -> Result<()> {
        self.visited(Kind::Sorted, |out| f(out))
    }

    fn frontier(&mut self, w: usize, f: &mut dyn FnMut(&mut dyn Put) -> Result<()>) -> Result<()> {
        Stage::frontier(self, w, |out| f(out))
    }
}

impl Put for Out {
    fn put(&mut self, words: &[u64]) -> Result<()> {
        Out::put(self, words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_counts_parse_with_suffixes() {
        assert_eq!(parse_bytes("0"), Ok(0));
        assert_eq!(parse_bytes("4096"), Ok(4096));
        assert_eq!(parse_bytes("512M"), Ok(512 << 20));
        assert_eq!(parse_bytes("64G"), Ok(64 << 30));
        assert_eq!(parse_bytes("64GiB"), Ok(64 << 30));
        assert_eq!(parse_bytes("2T"), Ok(2 << 40));
        assert_eq!(parse_bytes("1_000k"), Ok(1000 << 10));
        assert!(parse_bytes("lots").is_err());
        assert!(parse_bytes("20000000000T").is_err());
    }
}

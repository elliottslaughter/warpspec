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
use crate::generated::{Spec, check, init_pruned_inv, mask_deadlock};
use tier::{Checkpoints, Put, Resume, Save, Shape};
pub(crate) use tier::{Config, Counts, Engine, Expanded, Faults, Misses, SpillTotals, as_bytes, as_bytes_mut, decode, first_failure};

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
    let check = |err: u64, inv: u32| check::<P>(mask_deadlock(err, deadlock), inv);
    let inv = if pruned { init_pruned_inv::<P>() } else { 0 };
    let init_faults = Faults { err: if inv != 0 { crate::ERR_INVARIANT } else { 0 }, inv };
    let shape = Shape { w: P::W, init: &init, init_generated: P::meta().init_generated, check: &check, table_full: crate::ERR_TABLE_FULL, init_faults };
    let (t, report, paused) = tier::search(eng, &shape, cfg, threads, levels, ck.map(|c| c as &mut dyn Checkpoints))?;
    Ok((totals(&t), report, paused))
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

//! The plain CPU search's compact visited set once its table outgrows `Auto::compact_slots`:
//! the fingerprints, split into shards by their top bits, each shard a sorted set in
//! Elias-Fano code (`ef`) of the bits below them.
//!
//! A shard of `n` keys takes about `log2(2^53 / n) + 2.3` bits a key, 4 to 5 bytes at the
//! sizes a search reaches, within a bit of the least an exact set of 64-bit fingerprints can
//! take; the compact set of model/cset.rs, which takes inserts in place, takes 6 to 7. A shard
//! is only ever read, so the search's table of recent states takes the inserts, and a pass
//! (`take`) merges its keys into every shard they fall in, building each anew and unmapping
//! the old one, a few shards at a time. A pass reads and writes the whole set, a few seconds a
//! billion keys over all threads.
//!
//! Lookups and passes run in separate phases, and a pass adds only keys the set lacks: the
//! search looks a key up here only once its table lacks it, and adds it to the table only if
//! the set lacks it too.

use crate::ef::{self, Ef};
use crate::generated::{FpTable, par_over};
use color_eyre::eyre::Result;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// Top bits of a fingerprint that pick its shard
pub(crate) const SHARD_BITS: u32 = 11;
const SHARDS: usize = 1 << SHARD_BITS;
/// Bits a shard tells its keys apart by
const KBITS: u32 = 64 - SHARD_BITS;
/// Most of the table's keys a pass gathers at once, 256 MiB of them, for the shards it merges
/// them into next
const ROUND_KEYS: u64 = 1 << 25;

/// The compact visited set, sharded
pub(crate) struct Shards {
    sets: Vec<Ef>,
    /// Shards built anew, passes that added keys, and the seconds they took
    pub(crate) grows: u64,
    pub(crate) passes: u64,
    pub(crate) pass_s: f64,
}

/// The shard of `fp`
#[inline(always)]
fn shard_of(fp: u64) -> usize {
    (fp >> KBITS) as usize
}

/// The bits of `fp` its shard keeps
#[inline(always)]
fn low(fp: u64) -> u64 {
    fp & ((1u64 << KBITS) - 1)
}

impl Shards {
    pub(crate) fn new() -> Result<Self> {
        Ok(Self { sets: (0..SHARDS).map(|_| Ef::empty(KBITS)).collect(), grows: 0, passes: 0, pass_s: 0.0 })
    }

    /// Whether the set holds `fp`; no pass may run concurrently
    #[inline(always)]
    pub(crate) fn has(&self, fp: u64) -> bool {
        self.sets[shard_of(fp)].has(low(fp))
    }

    /// Keys held
    pub(crate) fn len(&self) -> u64 {
        self.sets.iter().map(Ef::len).sum()
    }

    /// Bytes the shards take
    pub(crate) fn bytes(&self) -> u64 {
        self.sets.iter().map(Ef::bytes).sum()
    }

    /// Calls `f` with every key, in ascending order, one shard's keys at a time, and the bytes
    /// the shard took; each shard is given back to the system once listed
    pub(crate) fn drain(self, mut f: impl FnMut(Vec<u64>, u64) -> Result<()>) -> Result<()> {
        for (i, s) in self.sets.into_iter().enumerate() {
            let top = (i as u64) << KBITS;
            let mut keys = Vec::with_capacity(s.len() as usize);
            s.each(|k| keys.push(top | k));
            let bytes = s.bytes();
            drop(s);
            f(keys, bytes)?;
        }
        Ok(())
    }

    /// The table's keys a pass gathers before merging them, `ROUND_KEYS` at most unless one
    /// shard takes more
    fn gathered(counts: &[u64]) -> u64 {
        let total: u64 = counts.iter().sum();
        total.min(ROUND_KEYS.max(counts.iter().copied().max().unwrap_or(0)))
    }

    /// The bytes the set takes once it takes `counts[i]` more keys in each shard, and the most
    /// it takes while doing so, `threads` shards built at a time beside their old copies, and
    /// the keys gathered for them
    pub(crate) fn bytes_taking(&self, counts: &[u64], threads: usize) -> (u64, u64) {
        let after: u64 = self.sets.iter().zip(counts).map(|(s, &c)| Ef::bytes_for(s.len() + c, KBITS)).sum();
        let mut olds: Vec<u64> = self.sets.iter().zip(counts).filter(|(_, c)| **c > 0).map(|(s, _)| s.bytes()).collect();
        olds.sort_unstable_by(|a, b| b.cmp(a));
        let held: u64 = olds.iter().take(threads.max(1)).sum();
        (after, after + held + Self::gathered(counts) * 8)
    }

    /// The most bytes a new set would take while it takes `keys` keys spread evenly over its
    /// shards, without making it
    pub(crate) fn new_bytes_for(keys: u64, _threads: usize) -> u64 {
        let n = keys.div_ceil(SHARDS as u64);
        SHARDS as u64 * Ef::bytes_for(n, KBITS) + keys.min(ROUND_KEYS.max(n)) * 8
    }

    /// The keys `table` holds per shard
    pub(crate) fn counts(table: &FpTable, threads: usize) -> Vec<u64> {
        let per = par_over(&[&table.0[..]], threads, || vec![0u64; SHARDS], |c, s| {
            let k = s.load(Ordering::Relaxed);
            if k != 0 {
                c[shard_of(k)] += 1;
            }
        });
        let mut counts = vec![0u64; SHARDS];
        for c in per {
            for (t, n) in counts.iter_mut().zip(c) {
                *t += n;
            }
        }
        counts
    }

    /// Adds every key `table` holds, none of which the set holds; `counts` is `Shards::counts`
    /// of the table. The keys of a round of shards are gathered from the table, sorted per
    /// shard and merged into each, `threads` shards at a time. The table is left as it was
    pub(crate) fn take(&mut self, table: &FpTable, counts: &[u64], threads: usize) -> Result<()> {
        let t = std::time::Instant::now();
        let mut a = 0;
        while a < SHARDS {
            // the next round: shards from `a` whose keys fit in ROUND_KEYS, at least one
            let mut b = a;
            let mut n = 0;
            while b < SHARDS && (b == a || n + counts[b] <= ROUND_KEYS) {
                n += counts[b];
                b += 1;
            }
            if n > 0 {
                self.take_round(table, counts, a, b, n, threads)?;
            }
            a = b;
        }
        self.passes += 1;
        self.pass_s += t.elapsed().as_secs_f64();
        Ok(())
    }

    /// `take` for shards `a..b`, which the table holds `n` keys of
    fn take_round(&mut self, table: &FpTable, counts: &[u64], a: usize, b: usize, n: u64, threads: usize) -> Result<()> {
        let mut at = Vec::with_capacity(b - a + 1);
        let mut o = 0u64;
        for &c in &counts[a..b] {
            at.push(o);
            o += c;
        }
        at.push(o);
        let next: Vec<AtomicU64> = at[..b - a].iter().map(|&o| AtomicU64::new(o)).collect();
        let keys: Vec<AtomicU64> = (0..n).map(|_| AtomicU64::new(0)).collect();
        par_over(&[&table.0[..]], threads, || (), |_, s| {
            let k = s.load(Ordering::Relaxed);
            let i = shard_of(k);
            if k != 0 && (a..b).contains(&i) {
                let j = next[i - a].fetch_add(1, Ordering::Relaxed);
                keys[j as usize].store(low(k), Ordering::Relaxed);
            }
        });
        for (i, c) in next.iter().enumerate() {
            assert_eq!(c.load(Ordering::Relaxed), at[i + 1], "checker error: the table's keys of shard {} changed during a pass", a + i);
        }
        let mut keys: Vec<u64> = keys.into_iter().map(AtomicU64::into_inner).collect();

        // each shard with keys to take, with its own slice of them
        let mut work: Vec<(&mut Ef, &mut [u64])> = Vec::new();
        let mut rest = &mut keys[..];
        for (s, &c) in self.sets[a..b].iter_mut().zip(&counts[a..b]) {
            let (mine, more) = rest.split_at_mut(c as usize);
            rest = more;
            if c > 0 {
                work.push((s, mine));
            }
        }
        let jobs = work.len();
        let work = Mutex::new(work);
        let failed = Mutex::new(None);
        let done = AtomicUsize::new(0);
        let run = || {
            loop {
                let Some((s, add)) = work.lock().unwrap().pop() else { break };
                add.sort_unstable();
                // the old shard is unmapped as the new one replaces it
                match ef::merged(s, add, KBITS) {
                    Ok(new) => *s = new,
                    Err(e) => {
                        failed.lock().unwrap().get_or_insert(e);
                        break;
                    }
                }
                done.fetch_add(1, Ordering::Relaxed);
            }
        };
        let workers = threads.min(jobs).max(1);
        if workers == 1 {
            run();
        } else {
            std::thread::scope(|sc| {
                for _ in 0..workers {
                    sc.spawn(&run);
                }
            });
        }
        if let Some(e) = failed.into_inner().unwrap() {
            return Err(e);
        }
        self.grows += done.into_inner() as u64;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mix(mut x: u64) -> u64 {
        x ^= x >> 33;
        x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
        x ^= x >> 33;
        x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        x ^ (x >> 33)
    }

    /// A table of the distinct nonzero keys `f(i)` for i in `range`
    fn table(range: std::ops::Range<u64>, f: impl Fn(u64) -> u64) -> FpTable {
        let t = FpTable::new((range.end - range.start).next_power_of_two() * 4);
        for i in range {
            let k = f(i);
            if k != 0 {
                let cap = t.0.len() as u64;
                let mut j = (k >> 20) % cap;
                loop {
                    let cur = t.0[j as usize].load(Ordering::Relaxed);
                    if cur == k {
                        break;
                    }
                    if cur == 0 {
                        t.0[j as usize].store(k, Ordering::Relaxed);
                        break;
                    }
                    j = (j + 1) % cap;
                }
            }
        }
        t
    }

    #[test]
    fn passes_of_keys_grow_the_shards_and_lose_nothing() {
        let mut set = Shards::new().unwrap();
        let mut all = Vec::new();
        // passes of growing size, as a search's table hands its keys over
        let mut at = 1;
        for pass in 0..6u64 {
            let n = 20_000 << pass;
            let t = table(at..at + n, mix);
            let counts = Shards::counts(&t, 8);
            assert_eq!(counts.iter().sum::<u64>(), n);
            let (after, peak) = set.bytes_taking(&counts, 8);
            set.take(&t, &counts, 8).unwrap();
            assert_eq!(set.bytes(), after);
            assert!(peak >= after);
            all.extend((at..at + n).map(mix));
            at += n;
            assert_eq!(set.len(), all.len() as u64);
        }

        for &k in &all {
            assert!(set.has(k), "lost {k:#x}");
        }
        let absent = (at..at + 100_000).map(mix).filter(|k| set.has(*k)).count();
        assert_eq!(absent, 0);
        // 1.26 million keys, about 620 a shard, so each shard is about the page it rounds to
        assert!(set.bytes() <= (set.len() * 6).max(SHARDS as u64 * 4096), "{} bytes", set.bytes());

        let mut listed = Vec::new();
        let mut last = 0u64;
        set.drain(|keys, _| {
            for &k in &keys {
                assert!(k >= last, "{k:#x} after {last:#x}");
                last = k;
            }
            listed.extend(keys);
            Ok(())
        })
        .unwrap();
        all.sort_unstable();
        assert_eq!(listed, all);
    }

    #[test]
    fn a_pass_past_one_round_gathers_its_keys_in_several() {
        // a pass of more than ROUND_KEYS keys would take a big table, so take the rounds a pass
        // splits into by hand: the shards' halves, then check the seam between them
        let mut set = Shards::new().unwrap();
        let t = table(1..200_001, mix);
        let counts = Shards::counts(&t, 4);
        let h = SHARDS / 2;
        set.take_round(&t, &counts, 0, h, counts[..h].iter().sum(), 4).unwrap();
        set.take_round(&t, &counts, h, SHARDS, counts[h..].iter().sum(), 4).unwrap();
        assert_eq!(set.len(), 200_000);
        assert!((1..200_001).all(|i| set.has(mix(i))));
        assert!(!(200_001..250_000).any(|i| set.has(mix(i))));
    }

    #[test]
    fn keys_in_one_shard_are_told_apart_by_their_low_bits() {
        // every key in shard 5, differing only below the shard bits, and many in few buckets
        let f = |i: u64| (5u64 << KBITS) | mix(i) >> SHARD_BITS;
        let mut set = Shards::new().unwrap();
        let t = table(0..50_000, f);
        let counts = Shards::counts(&t, 4);
        assert_eq!(counts[5], 50_000);
        set.take(&t, &counts, 4).unwrap();
        assert!((0..50_000).all(|i| set.has(f(i))));
        assert!(!(50_000..60_000).any(|i| set.has(f(i))));
        // the same low bits under another shard are another key
        assert!(!(0..1000).any(|i| set.has(f(i) ^ (1 << KBITS))));
    }

    /// Lookups a second and pass times at a search's sizes; run with --ignored --nocapture
    #[test]
    #[ignore]
    fn probe_lookup_and_pass_speed() {
        let threads = std::thread::available_parallelism().map_or(8, |n| n.get());
        let mut set = Shards::new().unwrap();
        let per = 1u64 << 26;
        let mut at = 1;
        for pass in 0..8u64 {
            let t = table(at..at + per, mix);
            let counts = Shards::counts(&t, threads);
            let s = std::time::Instant::now();
            set.take(&t, &counts, threads).unwrap();
            let take_s = s.elapsed().as_secs_f64();
            at += per;
            let n = 1u64 << 24;
            let s = std::time::Instant::now();
            let hits: u64 = par_over(&[&(0..n).collect::<Vec<u64>>()[..]], threads, || 0u64, |h, &i| {
                *h += set.has(mix(if i & 1 == 0 { 1 + i % (at - 1) } else { at + i })) as u64;
            })
            .iter()
            .sum();
            let look_s = s.elapsed().as_secs_f64();
            println!(
                "pass {pass}: {} keys, {:.2} bytes a key, take {take_s:.2} s, {:.0} M lookups a second over {threads} threads ({hits} hits)",
                set.len(),
                set.bytes() as f64 / set.len() as f64,
                n as f64 / look_s / 1e6
            );
        }
    }
}

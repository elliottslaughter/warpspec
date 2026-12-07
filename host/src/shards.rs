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
use color_eyre::eyre::{Result, bail};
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
        let slots = &table.0[..];
        // the table in parts, each counted and gathered by one thread, so that each part writes
        // each shard's keys to slots of its own, and no two threads share a cursor
        let parts = (threads.max(1) * 4).min(slots.len().div_ceil(1 << 12)).max(1);
        let len = slots.len().div_ceil(parts);
        let part = |p: usize| &slots[(p * len).min(slots.len())..((p + 1) * len).min(slots.len())];
        let per: Vec<Vec<u64>> = par_map(parts, threads, |p| {
            let mut c = vec![0u64; SHARDS];
            for x in part(p) {
                let k = x.load(Ordering::Relaxed);
                if k != 0 {
                    c[shard_of(k)] += 1;
                }
            }
            c
        });
        for (i, &c) in counts.iter().enumerate() {
            let held: u64 = per.iter().map(|p| p[i]).sum();
            if held != c {
                bail!("checker error: the table holds {held} keys of shard {i}, not the {c} counted before the pass");
            }
        }

        // rounds of shards from `a` whose keys fit in ROUND_KEYS, at least one a round
        let mut rounds = Vec::new();
        let mut a = 0;
        while a < SHARDS {
            let mut b = a;
            let mut n = 0;
            while b < SHARDS && (b == a || n + counts[b] <= ROUND_KEYS) {
                n += counts[b];
                b += 1;
            }
            if n > 0 {
                rounds.push((a, b, n));
            }
            a = b;
        }
        let most = rounds.iter().map(|r| r.2).max().unwrap_or(0) as usize;
        if most > 0 {
            // one buffer for every round, faulted in at once
            let mut map = memmap2::MmapOptions::new().len(most * 8).populate().map_anon()?;
            // SAFETY: the mapping is page-aligned and `most` words long, and lives to the end
            let buf = unsafe { std::slice::from_raw_parts_mut(map.as_mut_ptr().cast::<u64>(), most) };
            for (a, b, n) in rounds {
                let keys = &mut buf[..n as usize];
                Self::gather(&per, part, a, b, counts, keys, threads);
                self.merge_round(a, b, counts, keys, threads)?;
            }
        }
        self.passes += 1;
        self.pass_s += t.elapsed().as_secs_f64();
        Ok(())
    }

    /// Writes the low bits of the keys of shards `a..b` the parts of the table hold to `keys`,
    /// shard by shard; `per[p][i]` are the keys of shard `i` part `p` holds
    fn gather<'t>(per: &[Vec<u64>], part: impl Fn(usize) -> &'t [AtomicU64] + Sync, a: usize, b: usize, counts: &[u64], keys: &mut [u64], threads: usize) {
        // where part `p` writes its keys of shard `i`: after the earlier shards' keys, and the
        // earlier parts' keys of shard `i`
        let mut at: Vec<Vec<u64>> = vec![vec![0; b - a]; per.len()];
        let mut base = 0;
        for i in a..b {
            let mut o = base;
            for (p, row) in at.iter_mut().enumerate() {
                row[i - a] = o;
                o += per[p][i];
            }
            base += counts[i];
        }
        struct Out(*mut u64);
        // SAFETY: each part writes only the slots `at` gives it, which no other part writes
        unsafe impl Sync for Out {}
        let out = Out(keys.as_mut_ptr());
        let out = &out;
        par_map(per.len(), threads, |p| {
            let mut o = at[p].clone();
            for x in part(p) {
                let k = x.load(Ordering::Relaxed);
                let i = shard_of(k);
                if k != 0 && (a..b).contains(&i) {
                    // SAFETY: o[i - a] stays within part p's slots of shard i, inside `keys`
                    unsafe { *out.0.add(o[i - a] as usize) = low(k) };
                    o[i - a] += 1;
                }
            }
        });
    }

    /// Merges into each of shards `a..b` its keys in `keys`, laid end to end in shard order,
    /// `threads` shards at a time
    fn merge_round(&mut self, a: usize, b: usize, counts: &[u64], keys: &mut [u64], threads: usize) -> Result<()> {
        // each shard with keys to take, with its own slice of them
        let mut work: Vec<(&mut Ef, &mut [u64])> = Vec::new();
        let mut rest = keys;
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
                match ef::EfBuild::new(s.len() + add.len() as u64, KBITS) {
                    Ok(b) => *s = ef::merge_into(b, s, add),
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

/// `f(i)` for i in 0..n, `threads` at a time, in order
fn par_map<R: Send>(n: usize, threads: usize, f: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let out: Vec<Mutex<Option<R>>> = (0..n).map(|_| Mutex::new(None)).collect();
    let run = || {
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= n {
                break;
            }
            let r = f(i);
            *out[i].lock().unwrap() = Some(r);
        }
    };
    let workers = threads.min(n).max(1);
    if workers == 1 {
        run();
    } else {
        std::thread::scope(|sc| {
            for _ in 0..workers {
                sc.spawn(&run);
            }
        });
    }
    out.into_iter().map(|m| m.into_inner().unwrap().expect("every index ran")).collect()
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
        // a pass of more than ROUND_KEYS keys would take a big table, so gather and merge the
        // rounds a pass splits into by hand: the shards' halves, then check the seam between them
        let mut set = Shards::new().unwrap();
        let t = table(1..200_001, mix);
        let counts = Shards::counts(&t, 4);
        let slots = &t.0[..];
        let per = vec![counts.clone()];
        let h = SHARDS / 2;
        for (a, b) in [(0, h), (h, SHARDS)] {
            let mut keys = vec![0u64; counts[a..b].iter().sum::<u64>() as usize];
            Shards::gather(&per, |_| slots, a, b, &counts, &mut keys, 4);
            set.merge_round(a, b, &counts, &mut keys, 4).unwrap();
        }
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

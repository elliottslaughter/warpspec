//! Geometry of the compact visited set, shared by the CPU driver and the kernels
//!
//! The set holds 64-bit fingerprints in `nb` buckets of 64 bytes (8 words). A key's first
//! bucket `h1` comes from its top 32 bits by multiply-shift, so all keys with the same `h1`
//! lie in a run of at most 2^(64-k) consecutive integers, k = floor(log2 nb). The low
//! `64 - k` bits (the remainder) therefore tell such keys apart, and a bucket stores only
//! the remainder plus 4 bits of placement: which of the key's two buckets it hangs off
//! (`c`), and how many buckets past it the entry landed (`d`, at most `MAX_D`). Together
//! with the bucket's index these recover the key exactly, so the set loses nothing a
//! plain 64-bit table keeps.
//!
//! The second bucket is `h1` plus an offset in 1..nb that depends only on the remainder,
//! so it too is recoverable. A bucket holds `per` entries of `wbits` bits packed from bit
//! 0, and its count of used entries in the top byte of word 7. At nb >= 2^28 an entry is
//! always 40 bits (a 36-bit remainder) and a bucket holds 12, 5.33 bytes a slot; smaller
//! tables, for tests, use the exact remainder width and fewer, wider entries.
//!
//! Lookups and inserts run in separate phases and inserts only ever add keys known to be
//! absent and distinct, so an insert claims a slot by bumping the count with a CAS and
//! ORs its bits into words that start at zero; no lock is needed. A non-full bucket ends a
//! probe chain: an entry is placed past a bucket only when that bucket was full, and counts
//! never fall.

/// Words in a bucket
pub const WORDS: usize = 8;
/// Furthest an entry may land past its home bucket
pub const MAX_D: u64 = 7;
/// Fewest buckets: below 16 an entry would need more than 64 bits, and `step` assumes
/// MAX_D < nb
pub const MIN_NB: u64 = 16;
/// Bit where the count byte starts in word 7
pub const COUNT_SHIFT: u32 = 56;

/// Entry width of the layout every table of at least `WIDE_NB` buckets uses
pub const WIDE_BITS: u32 = 40;
/// Smallest bucket count with the 40-bit layout; its 36-bit remainder field is at least the
/// 64 - k bits exactness needs
pub const WIDE_NB: u64 = 1 << 28;
/// Bits below the count byte, where entries go
const ENTRY_BITS: u32 = 7 * 64 + COUNT_SHIFT;
/// Most entries that start in one word: every layout's entries are at least WIDE_BITS wide
const PER_WORD: u32 = 64_u32.div_ceil(WIDE_BITS);

/// Sizes derived from the bucket count
#[derive(Clone, Copy, Debug)]
pub struct Geo {
    pub nb: u64,
    pub rbits: u32,
    pub wbits: u32,
    pub per: u32,
}

impl Geo {
    /// The geometry for `nb` buckets, MIN_NB <= nb <= 2^32
    pub const fn new(nb: u64) -> Self {
        let k = 63 - nb.leading_zeros();
        // a wide table stores 36 bits even where fewer would do, so its layout is fixed
        let rbits = if nb >= WIDE_NB { WIDE_BITS - 4 } else { 64 - k };
        let wbits = rbits + 4;
        Self { nb, rbits, wbits, per: ENTRY_BITS / wbits }
    }

    /// Whether this is the fixed 40-bit, 12-entry layout
    pub const fn wide(&self) -> bool {
        self.wbits == WIDE_BITS
    }

    /// Bytes the buckets take
    pub const fn bytes(&self) -> u64 {
        self.nb * WORDS as u64 * 8
    }

    /// The key's first bucket
    #[inline(always)]
    pub fn home(&self, fp: u64) -> u64 {
        ((fp >> 32) * self.nb) >> 32
    }

    #[inline(always)]
    pub fn rem(&self, fp: u64) -> u64 {
        fp & mask(self.rbits)
    }

    /// The second bucket, `h1` plus an offset in 1..nb set by the remainder alone
    #[inline(always)]
    pub fn alt(&self, h1: u64, rem: u64) -> u64 {
        let m = mix(rem);
        let off = 1 + (((m >> 32) * (self.nb - 1)) >> 32);
        self.step(h1, off)
    }

    /// Bucket `d` past `h`, d < nb
    #[inline(always)]
    pub fn step(&self, h: u64, d: u64) -> u64 {
        let j = h + d;
        if j >= self.nb { j - self.nb } else { j }
    }

    /// The stored form of a key placed off bucket choice `c` at distance `d`
    #[inline(always)]
    pub fn entry(rem: u64, c: u64, d: u64) -> u64 {
        (rem << 4) | (c << 3) | d
    }

    /// Whether the bucket `w` holds `want` among its first `n` entries
    #[inline(always)]
    pub fn find(&self, w: &[u64; WORDS], n: u32, want: u64) -> bool {
        // the wide layout's width as a constant, so its shifts fold
        if self.wide() { scan(w, WIDE_BITS, n, want) } else { scan(w, self.wbits, n, want) }
    }

    /// Whether `fp` is in the set; `load` reads bucket `j`'s words, with no insert running
    #[inline(always)]
    pub fn has(&self, load: impl Fn(u64) -> [u64; WORDS], fp: u64) -> bool {
        let rem = self.rem(fp);
        let h1 = self.home(fp);
        let h2 = self.alt(h1, rem);
        let mut c = 0;
        while c < 2 {
            let h = if c == 0 { h1 } else { h2 };
            let mut d = 0;
            while d <= MAX_D {
                let w = load(self.step(h, d));
                let n = count(w[7]);
                if self.find(&w, if n < self.per { n } else { self.per }, Self::entry(rem, c, d)) {
                    return true;
                }

                // nothing of this chain lies past a bucket that is not full
                if n < self.per {
                    break;
                }

                d += 1;
            }

            c += 1;
        }

        false
    }

    /// Adds `fp`, which must be absent and differ from every key added concurrently; false
    /// when every bucket it may use is full. `peek` reads bucket `j`'s count, `claim` takes
    /// its next free entry, and `or` ORs bits into one of its words
    #[inline(always)]
    pub fn add(&self, peek: impl Fn(u64) -> u32, claim: impl Fn(u64) -> Option<u32>, or: impl Fn(u64, usize, u64), fp: u64) -> bool {
        let rem = self.rem(fp);
        let h1 = self.home(fp);
        let h2 = self.alt(h1, rem);
        // the lighter of the two buckets first, which keeps chains short at high load
        let first = if peek(h2) < peek(h1) { 1 } else { 0 };
        let mut d = 0;
        while d <= MAX_D {
            let mut k = 0;
            while k < 2 {
                let c = first ^ k;
                let j = self.step(if c == 0 { h1 } else { h2 }, d);
                if let Some(i) = claim(j) {
                    let ((a, x), (b, y)) = self.put(Self::entry(rem, c, d), i);
                    or(j, a, x);
                    if y != 0 {
                        or(j, b, y);
                    }

                    return true;
                }

                k += 1;
            }

            d += 1;
        }

        false
    }

    /// The words and bits to OR into a zeroed bucket to store `e` as entry `i`; the second
    /// pair has zero bits when the entry fits one word
    #[inline(always)]
    pub fn put(&self, e: u64, i: u32) -> ((usize, u64), (usize, u64)) {
        let p = i * self.wbits;
        let (lo, sh) = ((p / 64) as usize, p % 64);
        let hi = if sh + self.wbits > 64 { e >> (64 - sh) } else { 0 };
        ((lo, e << sh), (lo + 1, hi))
    }
}

/// Whether `want` is among the first `n` entries of `wbits` bits in bucket `w`. Indexing
/// the bucket by an entry's bit offset `/ 64` puts it in local memory on the GPU, since
/// that index isn't constant even once the loop is unrolled; walking the words in a fixed
/// order, with at most PER_WORD entries starting in each, keeps every index constant and
/// the bucket in registers once the word loop unrolls; each body starts with the including
/// crate's `unroll_full!` so the whole nest unrolls
#[inline(always)]
fn scan(w: &[u64; WORDS], wbits: u32, n: u32, want: u64) -> bool {
    let m = mask(wbits);
    let (mut i, mut p) = (0, 0);
    let mut k = 0;
    while k < WORDS {
        // cuda-oxide's O2 pipeline leaves this nest rolled, which puts `w` in local memory
        unroll_full!();
        let (lo, hi) = (w[k], if k + 1 < WORDS { w[k + 1] } else { 0 });
        let end = (k as u32 + 1) * 64;
        let mut t = 0;
        while t < PER_WORD {
            unroll_full!();
            if i < n && p < end {
                let sh = p - k as u32 * 64;
                let mut v = lo >> sh;
                // sh > 0 here, since an entry is at most 64 bits
                if sh + wbits > 64 {
                    v |= hi << (64 - sh);
                }

                if v & m == want {
                    return true;
                }

                (i, p) = (i + 1, p + wbits);
            }

            t += 1;
        }

        k += 1;
    }

    false
}

/// Used entries recorded in a bucket's word 7
#[inline(always)]
pub fn count(w7: u64) -> u32 {
    (w7 >> COUNT_SHIFT) as u32
}

#[inline(always)]
fn mask(bits: u32) -> u64 {
    if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 }
}

#[inline(always)]
fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

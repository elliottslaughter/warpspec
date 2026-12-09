//! PROTOTYPE (branch `sweep-proto`, never pushed): a psi-ordered sweep-line safety search,
//! turned on by `WS_SWEEP=1` on `gen-cpu-bfs` without `--slots`, `--compact` or `--spill`.
//!
//! psi is a sum of state variables that only ever increase (`WS_SWEEP_VARS`, names from the
//! model's layout, `WS_SWEEP_DESC` the model.json that holds it). If psi(s') >= psi(s) on every
//! transition, no state reaches a state of lower psi, so the search runs one slice of psi at a
//! time, lowest first:
//!
//! 1. the slice's seeds are the states earlier slices sent it, in files per (psi, depth) under
//!    `WS_SWEEP_DIR`, read depth by depth, each kept at the lowest depth it arrived with;
//! 2. inside the slice a BFS by depth: a depth's frontier is its seeds plus what the previous
//!    depth found; a successor of the same psi is looked up in the slice's visited set, one of
//!    higher psi is appended to the bucket file of (its psi, depth + 1);
//! 3. at the slice's end its visited set is freed whole.
//!
//! Every state is then expanded once, at its shortest depth, so distinct, generated, depth and
//! the verdict equal the plain search's. psi is checked on every transition: one that lowers it
//! stops the run, naming the action, the two states' psi and each variable's part of it. A
//! sample of states also has psi computed again through the model's decoder (`decode_var`).
//!
//! The slice's visited set is the plain search's: an `FpTable` doubling at half load up to
//! `--auto-compact-slots`, then its keys moving into the compact set (`Shards`). A level is a
//! `packed::Level`, packed as the plain search packs it. Errors are ranked by level as the plain
//! search ranks them (the level that expanding depth d is: d + 1 for a deadlock or overflow at
//! depth d and an invariant failing at depth d + 1), the lowest level across all slices
//! reported; once one is found, later slices run only to that level. No trace is built.

use std::collections::BTreeMap;
use std::io::{Read, Write as _};
use std::path::PathBuf;
use std::sync::Mutex;

use super::*;

/// One term of psi: the `mask` bits at `off` of word `word`, as a number or counted
#[derive(Clone, Copy)]
struct Term {
    word: usize,
    off: u32,
    mask: u64,
    pop: bool,
    coef: i64,
    var: usize,
    /// Added to the bits when the term counts
    add: i64,
    /// The domain bit (word, bit) that must be set for the term to count, for a member of a
    /// function whose domain varies (`Dom`)
    guard: Option<(usize, u32)>,
}

impl Term {
    #[inline(always)]
    fn val(&self, s: &[u64]) -> i64 {
        let raw = (s[self.word] >> self.off) & self.mask;
        self.coef * (self.add + if self.pop { raw.count_ones() as i64 } else { raw as i64 })
    }

    #[inline(always)]
    fn counts(&self, s: &[u64]) -> bool {
        self.guard.is_none_or(|(w, b)| (s[w] >> b) & 1 == 1)
    }
}

/// psi of a model's states, from its layout
pub(crate) struct Psi {
    terms: Vec<Term>,
    /// The terms a domain bit guards
    guarded: Vec<Term>,
    /// The unguarded terms by word, for `of_from`: the words that hold any, and each one's terms
    words: Vec<(usize, Vec<Term>)>,
    /// The constant part: each Int leaf's `lo`
    base: i64,
    /// The variables psi sums, by name, with their index in `SpecMeta::var_names` and coefficient
    vars: Vec<(String, usize, i64)>,
    base_per_var: Vec<i64>,
}

fn pos_of(v: &Value) -> Result<(usize, u32, u32)> {
    let w = v["word"].as_u64().ok_or_else(|| eyre!("layout: no word in {v}"))? as usize;
    let off = v["off"].as_u64().ok_or_else(|| eyre!("layout: no off in {v}"))? as u32;
    let width = v["width"].as_u64().ok_or_else(|| eyre!("layout: no width in {v}"))? as u32;
    Ok((w, off, width))
}

fn mask_of(width: u32) -> u64 {
    if width >= 64 { u64::MAX } else { (1u64 << width) - 1 }
}

impl Psi {
    /// psi over `vars` (`name` or `-name`, comma separated), from the layout in `desc`
    pub(crate) fn load<P: Spec>(desc: &str, vars: &str) -> Result<Self> {
        let j: Value = serde_json::from_str(&std::fs::read_to_string(desc).map_err(|e| eyre!("WS_SWEEP_DESC {desc}: {e}"))?)?;
        let lay_vars = j["layout"]["vars"].as_array().ok_or_else(|| eyre!("{desc} has no layout.vars"))?;
        let names = P::meta().var_names;
        let mut p = Psi { terms: Vec::new(), guarded: Vec::new(), words: Vec::new(), base: 0, vars: Vec::new(), base_per_var: Vec::new() };
        for raw in vars.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (coef, name) = match raw.strip_prefix('-') {
                Some(n) => (-1, n),
                None => (1, raw),
            };
            let lv = lay_vars.iter().find(|v| v["name"].as_str() == Some(name)).ok_or_else(|| eyre!("WS_SWEEP_VARS: the layout has no variable {name}; it has {:?}", lay_vars.iter().filter_map(|v| v["name"].as_str()).collect::<Vec<_>>()))?;
            let idx = names.iter().position(|n| *n == name).ok_or_else(|| eyre!("the model names no variable {name}"))?;
            let k = p.vars.len();
            p.vars.push((name.to_string(), idx, coef));
            p.base_per_var.push(0);
            p.lay(&lv["lay"], coef, k).map_err(|e| eyre!("variable {name}: {e}"))?;
        }
        if p.vars.is_empty() {
            bail!("WS_SWEEP_VARS names no variable");
        }
        p.base = p.base_per_var.iter().sum();
        let mut ws: Vec<usize> = p.terms.iter().map(|t| t.word).collect();
        ws.sort_unstable();
        ws.dedup();
        p.words = ws.into_iter().map(|w| (w, p.terms.iter().filter(|t| t.word == w).map(|t| Term { guard: None, ..*t }).collect())).collect();
        Ok(p)
    }

    #[allow(clippy::too_many_arguments)]
    fn term(&mut self, word: usize, off: u32, width: u32, pop: bool, coef: i64, var: usize, add: i64, guard: Option<(usize, u32)>) {
        if guard.is_none() {
            self.base_per_var[var] += coef * add;
        }
        if width > 0 || guard.is_some() {
            let t = Term { word, off, mask: mask_of(width), pop, coef, var, add: if guard.is_some() { add } else { 0 }, guard };
            if guard.is_some() { self.guarded.push(t) } else { self.terms.push(t) }
        }
    }

    /// The terms of a `Lay`
    fn lay(&mut self, l: &Value, coef: i64, var: usize) -> Result<()> {
        if let Some(leaf) = l.get("Leaf") {
            let (w, off, width) = pos_of(&leaf["at"])?;
            return self.ty(&leaf["ty"], w, off, width, coef, var, None);
        }
        if let Some(s) = l.get("Set") {
            for c in s["chunks"].as_array().ok_or_else(|| eyre!("Set without chunks"))? {
                let (w, off, width) = pos_of(c)?;
                self.term(w, off, width, true, coef, var, 0, None);
            }
            return Ok(());
        }
        if let Some(s) = l.get("Sparse") {
            // the member count is the cardinality
            let (w, off, width) = pos_of(&s["count"])?;
            self.term(w, off, width, false, coef, var, 0, None);
            return Ok(());
        }
        if let Some(dm) = l.get("Dom") {
            // key k's value counts when bit k of the domain's chunks is set
            let chunks = dm["chunks"].as_array().ok_or_else(|| eyre!("Dom without chunks"))?;
            let vals = dm["vals"].as_array().ok_or_else(|| eyre!("Dom without vals"))?;
            for (k, v) in vals.iter().enumerate() {
                let (cw, coff, cwidth) = pos_of(chunks.get(k / 64).ok_or_else(|| eyre!("Dom key {k} has no chunk"))?)?;
                if (k % 64) as u32 >= cwidth {
                    bail!("Dom key {k} lies past its chunk");
                }
                let (w, off, width) = pos_of(v)?;
                self.ty(&dm["dom"]["val"], w, off, width, coef, var, Some((cw, coff + (k % 64) as u32)))?;
            }
            return Ok(());
        }
        if let Some(m) = l.get("Map") {
            for x in map_members(m)? {
                self.lay(x, coef, var)?;
            }
            return Ok(());
        }
        bail!("psi does not handle the layout {}", truncate(l))
    }

    /// The terms of a leaf of type `ty` at bits `off..off + width` of word `w`
    #[allow(clippy::too_many_arguments)]
    fn ty(&mut self, ty: &Value, w: usize, off: u32, width: u32, coef: i64, var: usize, guard: Option<(usize, u32)>) -> Result<()> {
        if ty.as_str() == Some("Bool") {
            self.term(w, off, width, false, coef, var, 0, guard);
            return Ok(());
        }
        if let Some(i) = ty.get("Int") {
            let lo = i["lo"].as_i64().ok_or_else(|| eyre!("Int without lo"))?;
            self.term(w, off, width, false, coef, var, lo, guard);
            return Ok(());
        }
        if ty.get("Set").is_some() {
            self.term(w, off, width, true, coef, var, 0, guard);
            return Ok(());
        }
        if let Some(m) = ty.get("Map") {
            // members packed in order from bit 0 of the leaf
            let mut at = off;
            for f in map_members(m)? {
                let bits = f["bits"].as_u64().ok_or_else(|| eyre!("Map field without bits"))? as u32;
                self.ty(&f["ty"], w, at, bits, coef, var, guard)?;
                at += bits;
            }
            if at > off + width {
                bail!("a packed map's fields pass its leaf");
            }
            return Ok(());
        }
        bail!("psi does not handle the leaf type {}", truncate(ty))
    }

    #[inline(always)]
    pub(crate) fn of(&self, s: &[u64]) -> i64 {
        let mut v = self.base;
        for t in &self.terms {
            v += t.val(s);
        }
        for t in &self.guarded {
            if t.counts(s) {
                v += t.val(s);
            }
        }
        v
    }

    /// The part of psi the domain-guarded terms give
    #[inline(always)]
    fn guarded_part(&self, s: &[u64]) -> i64 {
        let mut v = 0;
        for t in &self.guarded {
            if t.counts(s) {
                v += t.val(s);
            }
        }
        v
    }

    /// psi of `s`, a successor of `parent` whose psi is `parent_psi` and whose guarded terms give
    /// `parent_guarded`: the parent's, moved by the terms of the words the two states differ in
    #[inline(always)]
    pub(crate) fn of_from(&self, parent: &[u64], parent_psi: i64, parent_guarded: i64, s: &[u64]) -> i64 {
        let mut v = parent_psi - parent_guarded;
        for (w, ts) in &self.words {
            let (a, b) = (parent[*w], s[*w]);
            if a != b {
                for t in ts {
                    v += t.val(s) - t.val(parent);
                }
            }
        }
        v + self.guarded_part(s)
    }

    /// Each variable's part of psi
    fn per_var(&self, s: &[u64]) -> Vec<i64> {
        let mut v = self.base_per_var.clone();
        for t in self.terms.iter().chain(&self.guarded) {
            if t.counts(s) {
                v[t.var] += t.val(s);
            }
        }
        v
    }

    /// psi again, through the model's decoder: Int as itself, Bool as 0 or 1, a set by its
    /// cardinality, a function, record or sequence by the sum of its members
    fn decoded<P: Spec>(&self, s: &P::St) -> Result<i64> {
        fn num(v: &trace::Val) -> Result<i64> {
            Ok(match v {
                trace::Val::Int(i) => *i,
                trace::Val::Bool(b) => *b as i64,
                trace::Val::Set(xs) => xs.len() as i64,
                trace::Val::Seq(xs) => xs.iter().map(num).sum::<Result<i64>>()?,
                trace::Val::Rec(fs) => fs.iter().map(|(_, x)| num(x)).sum::<Result<i64>>()?,
                trace::Val::Fun(kv) => kv.iter().map(|(_, x)| num(x)).sum::<Result<i64>>()?,
                trace::Val::Str(_) | trace::Val::Model(_) => bail!("a string or model value has no number"),
            })
        }
        let mut v = 0;
        for (name, idx, coef) in &self.vars {
            v += coef * num(&P::decode_var(s, *idx)?).map_err(|e| eyre!("{name}: {e}"))?;
        }
        Ok(v)
    }

    fn describe(&self) -> Value {
        let per: Vec<Value> = self.vars.iter().enumerate().map(|(k, (n, _, c))| json!({"var": n, "coef": c, "terms": self.terms.iter().chain(&self.guarded).filter(|t| t.var == k).count(), "base": self.base_per_var[k]})).collect();
        json!({"vars": per, "terms": self.terms.len(), "guarded_terms": self.guarded.len(), "base": self.base})
    }
}

fn map_members(m: &Value) -> Result<Vec<&Value>> {
    if let Some(xs) = m.get("Seq").and_then(Value::as_array) {
        return Ok(xs.iter().collect());
    }
    for k in ["Rec", "Fun"] {
        if let Some(xs) = m.get(k).and_then(Value::as_array) {
            return xs.iter().map(|p| p.get(1).ok_or_else(|| eyre!("a {k} member is no pair"))).collect();
        }
    }
    bail!("a Map neither Seq, Rec nor Fun: {}", truncate(m))
}

fn truncate(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 200 { format!("{}...", &s[..200]) } else { s }
}

/// The bucket files: one per (psi, depth) of states sent to a later slice, each a sequence of
/// chunks: the states, a u32; the bytes `Packer::into_bytes` gave, a u32; their zstd length, a
/// u32; the zstd bytes
struct Buckets {
    dir: PathBuf,
    level: i32,
    files: Mutex<BTreeMap<(i64, u64), (u64, u64)>>,
    live: AtomicU64,
    peak: AtomicU64,
    total: AtomicU64,
    states: AtomicU64,
    /// Bytes past which an append fails, a backstop for the cap checked between levels
    hard_cap: u64,
    /// How the workers write their chunks (`Sink::flush_bytes`, `Sink::sort_chunks`)
    flush_bytes: usize,
    sort_chunks: bool,
    /// `WS_SWEEP_STATS`: each chunk's header also names the slice that wrote it, an i64, and the
    /// run records where the cross-slice edges go and how often the seeds repeat (`stats_of`)
    stats: bool,
}

/// A chunk's header
const CHUNK_HDR: usize = 12;
/// Raw bytes a worker holds for one target slice before it writes them out, by default
const FLUSH_BYTES: usize = 2 << 20;

impl Buckets {
    fn path(&self, q: i64, d: u64) -> PathBuf {
        self.dir.join(format!("p{q}_d{d}.bin"))
    }

    /// Appends `n` states, `raw` as `Packer::into_bytes` gave them, to the file of (q, d)
    fn append(&self, q: i64, d: u64, n: u64, raw: &[u8], src: i64) -> std::io::Result<()> {
        thread_local! {
            static Z: std::cell::RefCell<Option<zstd::bulk::Compressor<'static>>> = const { std::cell::RefCell::new(None) };
        }
        let z = Z.with_borrow_mut(|c| {
            let c = c.get_or_insert_with(|| zstd::bulk::Compressor::new(self.level).expect("zstd"));
            c.compress(raw)
        })?;
        let mut chunk = Vec::with_capacity(CHUNK_HDR + z.len());
        chunk.extend_from_slice(&(n as u32).to_le_bytes());
        chunk.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        chunk.extend_from_slice(&(z.len() as u32).to_le_bytes());
        if self.stats {
            chunk.extend_from_slice(&src.to_le_bytes());
        }
        chunk.extend_from_slice(&z);
        let len = chunk.len() as u64;
        if self.live.load(Ordering::Relaxed) + len > self.hard_cap {
            return Err(std::io::Error::other(format!("the bucket files would pass the hard cap of {} bytes", self.hard_cap)));
        }
        let mut files = self.files.lock().unwrap_or_else(|e| e.into_inner());
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(self.path(q, d))?;
        f.write_all(&chunk)?;
        let e = files.entry((q, d)).or_insert((0, 0));
        e.0 += len;
        e.1 += n;
        let live = self.live.fetch_add(len, Ordering::Relaxed) + len;
        self.peak.fetch_max(live, Ordering::Relaxed);
        self.total.fetch_add(len, Ordering::Relaxed);
        self.states.fetch_add(n, Ordering::Relaxed);
        Ok(())
    }

    /// The lowest psi a file waits for
    fn next_slice(&self) -> Option<i64> {
        self.files.lock().unwrap_or_else(|e| e.into_inner()).keys().next().map(|k| k.0)
    }

    /// The files of slice `q`, by depth: (depth, bytes, states)
    fn take_slice(&self, q: i64) -> Vec<(u64, u64, u64)> {
        let mut files = self.files.lock().unwrap_or_else(|e| e.into_inner());
        let ks: Vec<(i64, u64)> = files.range((q, 0)..=(q, u64::MAX)).map(|(k, _)| *k).collect();
        ks.into_iter().map(|k| {
            let (b, n) = files.remove(&k).unwrap();
            (k.1, b, n)
        }).collect()
    }

    fn remove(&self, q: i64, d: u64, bytes: u64) {
        let _ = std::fs::remove_file(self.path(q, d));
        self.live.fetch_sub(bytes, Ordering::Relaxed);
    }
}

/// The source slice of Init's states in a chunk header
const INIT_SRC: i64 = i64::MIN;

/// `WS_SWEEP_STATS`: a seed as read, by its fingerprint, the slice that sent it and its depth
#[derive(Clone, Copy)]
struct SeedKey {
    fp: u64,
    src: i64,
    d: u64,
}

/// Most target-minus-source psi steps `WS_SWEEP_STATS` tells apart; larger ones count in the last
const DELTAS: usize = 64;

/// A bucket file being read, a chunk at a time, by the workers admitting its states
struct SeedReader {
    f: Mutex<std::io::BufReader<std::fs::File>>,
    left: AtomicU64,
    /// Whether the chunks' headers name the slice that wrote them (`Buckets::stats`)
    stats: bool,
}

impl SeedReader {
    fn open(p: &std::path::Path, bytes: u64, stats: bool) -> Result<Self> {
        let f = std::fs::File::open(p).map_err(|e| eyre!("opening {}: {e}", p.display()))?;
        Ok(Self { f: Mutex::new(std::io::BufReader::with_capacity(1 << 20, f)), left: AtomicU64::new(bytes), stats })
    }

    /// The next chunk's states, its bytes unpacked and the slice that wrote it (`INIT_SRC` for
    /// Init, or when the headers do not say), or None at the file's end
    fn next(&self, z: &mut Vec<u8>) -> Option<(u32, usize, i64)> {
        let mut f = self.f.lock().unwrap_or_else(|e| e.into_inner());
        if self.left.load(Ordering::Relaxed) == 0 {
            return None;
        }
        let mut hdr = [0u8; CHUNK_HDR];
        f.read_exact(&mut hdr).expect("checker error: reading a bucket chunk's header failed");
        let n = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
        let raw = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
        let zl = u32::from_le_bytes(hdr[8..12].try_into().unwrap()) as usize;
        let mut src = INIT_SRC;
        if self.stats {
            let mut b = [0u8; 8];
            f.read_exact(&mut b).expect("checker error: reading a bucket chunk's source failed");
            src = i64::from_le_bytes(b);
        }
        z.resize(zl, 0);
        f.read_exact(z).expect("checker error: reading a bucket chunk failed");
        self.left.fetch_sub((CHUNK_HDR + if self.stats { 8 } else { 0 } + zl) as u64, Ordering::Relaxed);
        Some((n, raw, src))
    }
}

/// What a sweep worker counts and holds
struct Sink<'a, P: Spec> {
    table: &'a FpTable,
    hot: Option<&'a Shards>,
    probes: u32,
    psi: &'a Psi,
    /// The slice's psi, and the depth this level's successors are at
    slice: i64,
    out_depth: u64,
    buckets: &'a Buckets,
    next: Packer,
    /// Per later slice, the states for it so far
    cross: Vec<(i64, Vec<u64>)>,
    /// Raw bytes a target's states are written out at, and whether each chunk is sorted (words
    /// last to first) and its duplicates dropped before it is packed
    flush_bytes: usize,
    sort_chunks: bool,
    pending: Vec<P::St>,
    parent: Option<P::St>,
    /// What the parent's domain-guarded terms give to psi (`Psi::of_from`)
    parent_guarded: i64,
    gen_all: u64,
    gen_in: u64,
    added: u64,
    told: u64,
    err: u64,
    inv: u32,
    cross_n: u64,
    seeds_in: u64,
    /// The first transition that lowered psi, as (parent, successor)
    mono: Option<(P::St, P::St)>,
    /// Decoder checks of psi made, and the first that disagreed
    check_every: u64,
    checks: u64,
    bad: Option<String>,
    io: Option<std::io::Error>,
    /// `WS_SWEEP_STATS`: cross-slice edges by target psi minus source psi (empty when off), and
    /// the seeds read
    delta_hist: Vec<u64>,
    seed_keys: Vec<SeedKey>,
}

impl<'a, P: Spec> Sink<'a, P> {
    #[allow(clippy::too_many_arguments)]
    fn new(table: &'a FpTable, hot: Option<&'a Shards>, psi: &'a Psi, slice: i64, out_depth: u64, buckets: &'a Buckets, front: Front, check_every: u64) -> Self {
        let mut s = Self::new_(table, hot, psi, slice, out_depth, buckets, front, check_every);
        s.flush_bytes = buckets.flush_bytes;
        s.sort_chunks = buckets.sort_chunks;
        if buckets.stats {
            s.delta_hist = vec![0; DELTAS];
        }
        s
    }

    #[allow(clippy::too_many_arguments)]
    fn new_(table: &'a FpTable, hot: Option<&'a Shards>, psi: &'a Psi, slice: i64, out_depth: u64, buckets: &'a Buckets, front: Front, check_every: u64) -> Self {
        let mut next = Packer::with(P::W, front.codec);
        if front.sort {
            next = next.sorted();
        }
        Self {
            table, hot, probes: AUTO_PROBES, psi, slice, out_depth, buckets, next, cross: Vec::new(), flush_bytes: FLUSH_BYTES, sort_chunks: false, pending: Vec::new(), parent: None, parent_guarded: 0,
            gen_all: 0, gen_in: 0, added: 0, told: 0, err: 0, inv: 0, cross_n: 0, seeds_in: 0, mono: None, check_every, checks: 0, bad: None, io: None, delta_hist: Vec::new(), seed_keys: Vec::new(),
        }
    }

    /// Adds `s`, of this slice's psi, to the slice's set and, when new, to the next level
    #[inline(always)]
    fn admit(&mut self, s: &P::St) {
        let fp = P::fingerprint(s);
        if let Some(h) = self.hot
            && !self.table.holds_within::<P>(fp, self.probes)
            && h.has(fp)
        {
            return;
        }
        match self.table.insert_within::<P>(fp, self.probes).0 {
            0 => {}
            1 => {
                self.added += 1;
                let c = P::invariants_hold(s);
                if c != 0 {
                    self.err |= ERR_INVARIANT;
                    self.inv = first_failure(self.inv, c);
                }
                if self.check_every != 0 && fp % self.check_every == 0 {
                    self.check(s);
                }
                self.next.push(s.as_ref());
            }
            _ => self.pending.push(*s),
        }
    }

    #[cold]
    fn check(&mut self, s: &P::St) {
        self.checks += 1;
        let mine = self.psi.of(s.as_ref());
        match self.psi.decoded::<P>(s) {
            Ok(d) if d == mine => {}
            Ok(d) => {
                self.bad.get_or_insert_with(|| format!("psi {mine} from the layout, {d} from the decoder, on a state of slice {}", self.slice));
            }
            Err(e) => {
                self.bad.get_or_insert_with(|| format!("decoding psi failed: {e}"));
            }
        }
    }

    #[inline]
    fn cross_push(&mut self, q: i64, s: &P::St) {
        self.cross_n += 1;
        let k = match self.cross.iter().position(|c| c.0 == q) {
            Some(k) => k,
            None => {
                self.cross.push((q, Vec::new()));
                self.cross.len() - 1
            }
        };
        let c = &mut self.cross[k];
        c.1.extend_from_slice(s.as_ref());
        if c.1.len() * 8 >= self.flush_bytes {
            self.flush(k);
        }
    }

    #[cold]
    fn flush(&mut self, k: usize) {
        let raw = std::mem::take(&mut self.cross[k].1);
        let q = self.cross[k].0;
        if raw.is_empty() {
            return;
        }
        let w = P::W;
        let rows = raw.len() / w;
        let row = |i: u32| &raw[i as usize * w..][..w];
        let mut p = Packer::new(w);
        let mut n = 0u64;
        if self.sort_chunks {
            let mut order: Vec<u32> = (0..rows as u32).collect();
            order.sort_unstable_by(|&a, &b| row(a).iter().rev().cmp(row(b).iter().rev()));
            order.dedup_by(|a, b| row(*a) == row(*b));
            for &i in &order {
                p.push(row(i));
            }
            n = order.len() as u64;
        } else {
            for i in 0..rows as u32 {
                p.push(row(i));
                n += 1;
            }
        }
        let bytes = p.into_bytes();
        if let Err(e) = self.buckets.append(q, self.out_depth, n, &bytes, self.slice) {
            self.io.get_or_insert(e);
        }
        // the buffer is kept for the target's next states
        let mut raw = raw;
        raw.clear();
        self.cross[k].1 = raw;
    }

    fn flush_all(&mut self) {
        for k in 0..self.cross.len() {
            self.flush(k);
        }
    }
}

impl<P: Spec> GenSink<P::St> for Sink<'_, P> {
    fn generated(&mut self) {
        self.gen_all += 1;
    }

    #[inline(always)]
    fn emit(&mut self, s: &P::St) {
        self.gen_in += 1;
        let p = self.parent.as_ref().expect("a successor without a parent");
        let q = self.psi.of_from(p.as_ref(), self.slice, self.parent_guarded, s.as_ref());
        // a validation run checks the incremental psi against the whole sum on every successor
        if self.check_every == 1 && q != self.psi.of(s.as_ref()) {
            self.bad.get_or_insert_with(|| format!("psi {q} moved from the parent, {} summed whole", self.psi.of(s.as_ref())));
        }
        if q == self.slice {
            self.admit(s);
        } else if q > self.slice {
            if !self.delta_hist.is_empty() {
                self.delta_hist[((q - self.slice) as usize).min(DELTAS - 1)] += 1;
            }
            self.cross_push(q, s);
        } else if self.mono.is_none() {
            self.mono = Some((self.parent.expect("a successor without a parent"), *s));
        }
    }

    fn overflow(&mut self) {
        self.err |= ERR_ENCODING;
    }

    fn pruned(&mut self, code: u32) {
        PrunedFail::parse::<P>(code).fold_safety(&mut self.err, &mut self.inv);
    }
}

/// What a pass of workers over a level or a seed file found
struct Got<St> {
    gen_all: u64,
    gen_in: u64,
    added: u64,
    err: u64,
    inv: u32,
    cross_n: u64,
    seeds_in: u64,
    next: Vec<Block>,
    next_bytes: u64,
    pending: Vec<St>,
    mono: Option<(St, St)>,
    checks: u64,
    bad: Option<String>,
    io: Option<std::io::Error>,
    delta_hist: Vec<u64>,
    seed_keys: Vec<SeedKey>,
}

impl<St> Default for Got<St> {
    fn default() -> Self {
        Self { gen_all: 0, gen_in: 0, added: 0, err: 0, inv: 0, cross_n: 0, seeds_in: 0, next: Vec::new(), next_bytes: 0, pending: Vec::new(), mono: None, checks: 0, bad: None, io: None, delta_hist: Vec::new(), seed_keys: Vec::new() }
    }
}

impl<St> Got<St> {
    fn take<P: Spec<St = St>>(&mut self, mut s: Sink<'_, P>) {
        s.flush_all();
        self.gen_all += s.gen_all;
        self.gen_in += s.gen_in;
        self.added += s.added;
        self.err |= s.err;
        self.inv = first_failure(self.inv, s.inv);
        self.cross_n += s.cross_n;
        self.seeds_in += s.seeds_in;
        self.checks += s.checks;
        if self.mono.is_none() {
            self.mono = s.mono;
        }
        if self.bad.is_none() {
            self.bad = s.bad;
        }
        if self.io.is_none() {
            self.io = s.io;
        }
        let (blocks, bytes) = s.next.finish();
        self.next.extend(blocks);
        self.next_bytes += bytes;
        self.pending.extend(s.pending);
        if self.delta_hist.len() < s.delta_hist.len() {
            self.delta_hist.resize(s.delta_hist.len(), 0);
        }
        for (a, b) in self.delta_hist.iter_mut().zip(&s.delta_hist) {
            *a += b;
        }
        self.seed_keys.extend(s.seed_keys);
    }
}

/// Runs `threads` workers, each with a sink from `make`, calling `step` until it returns false
/// or the states they add reach `trip` or one keeps a state for room
fn workers<'t, P: Spec>(threads: usize, trip: u64, make: impl Fn() -> Sink<'t, P> + Sync, step: impl Fn(&mut Sink<'t, P>) -> bool + Sync) -> Vec<Sink<'t, P>> {
    let added = AtomicU64::new(0);
    let stop = AtomicBool::new(false);
    let run = || {
        let mut sink = make();
        while !stop.load(Ordering::Relaxed) {
            if !step(&mut sink) {
                break;
            }
            let d = sink.added - sink.told;
            sink.told = sink.added;
            if added.fetch_add(d, Ordering::Relaxed) + d >= trip || !sink.pending.is_empty() {
                stop.store(true, Ordering::Relaxed);
            }
        }
        // the worker writes out what it holds for later slices itself: written on one thread,
        // every worker's leftovers serialized the end of every pass
        sink.flush_all();
        sink
    };
    if threads <= 1 {
        return vec![run()];
    }
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..threads).map(|_| sc.spawn(run)).collect();
        hs.into_iter().map(|h| h.join().expect("sweep worker panicked")).collect()
    })
}

/// The slice's visited set: the table, and the compact set its keys move into
struct Set {
    table: FpTable,
    hot: Option<Shards>,
    keys: u64,
    compact_slots: u64,
    peak_bytes: u64,
    grows: u64,
    moves: u64,
}

impl Set {
    fn new(compact_slots: u64) -> Self {
        Self { table: FpTable::new(AUTO_START), hot: None, keys: 0, compact_slots, peak_bytes: AUTO_START * 8, grows: 0, moves: 0 }
    }

    fn bytes(&self) -> u64 {
        self.table.0.len() as u64 * 8 + self.hot.as_ref().map_or(0, Shards::bytes)
    }

    fn in_table(&self) -> u64 {
        self.keys - self.hot.as_ref().map_or(0, Shards::len)
    }

    /// Grows the table, or moves its keys into the compact set, until `extra` more keys fit
    /// under half load; the states the table may take before it must grow again
    fn room<P: Spec>(&mut self, extra: u64, threads: usize) -> Result<u64> {
        loop {
            let cap = self.table.0.len() as u64;
            let fill = (cap as f64 * GROW_LOAD) as u64;
            let in_table = self.in_table();
            if in_table + extra <= fill {
                return Ok(fill - in_table);
            }
            if self.hot.is_none() && cap * 2 <= self.compact_slots {
                self.table = doubled::<P>(&self.table, threads)?;
                self.grows += 1;
            } else if in_table > 0 {
                let counts = Shards::counts(&self.table, threads);
                let h = match self.hot.as_mut() {
                    Some(h) => h,
                    None => self.hot.insert(Shards::new()?),
                };
                h.take(&self.table, &counts, threads)?;
                par_over(&[&self.table.0[..]], threads, || (), |_, slot| slot.store(0, Ordering::Relaxed));
                self.moves += 1;
            } else {
                return Ok(fill.max(1));
            }
            self.peak_bytes = self.peak_bytes.max(self.bytes());
        }
    }
}

/// `WS_SWEEP_STATS`: a slice's seeds summed up. `distinct` fingerprints; and per source slice
/// `[src, n, dist, impr, first]`: seeds it sent, the distinct ones among them, those that were the
/// first or a strictly shallower copy of their fingerprint in the order the sources wrote them
/// (sources in psi order, each a depth at a time), and the fingerprints it sent first
fn stats_of(keys: &mut [SeedKey]) -> Value {
    keys.sort_unstable_by(|a, b| (a.fp, a.src, a.d).cmp(&(b.fp, b.src, b.d)));
    let mut per: BTreeMap<i64, [u64; 4]> = BTreeMap::new();
    let mut distinct = 0u64;
    let mut i = 0;
    while i < keys.len() {
        let fp = keys[i].fp;
        let mut j = i;
        while j < keys.len() && keys[j].fp == fp {
            j += 1;
        }
        distinct += 1;
        per.entry(keys[i].src).or_default()[3] += 1;
        let (mut best, mut prev) = (u64::MAX, None);
        for k in &keys[i..j] {
            let e = per.entry(k.src).or_default();
            e[0] += 1;
            if prev != Some(k.src) {
                e[1] += 1;
                prev = Some(k.src);
            }
            if k.d < best {
                e[2] += 1;
                best = k.d;
            }
        }
        i = j;
    }
    let by: Vec<Value> = per.into_iter().map(|(src, v)| json!([if src == INIT_SRC { Value::Null } else { json!(src) }, v[0], v[1], v[2], v[3]])).collect();
    json!({"seeds_in": keys.len(), "distinct": distinct, "by_src": by})
}

/// The current resident set, from /proc/self/status
fn rss_now() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|x| x.parse::<u64>().ok())).unwrap_or(0) * 1024
}

fn env_u64(k: &str, d: u64) -> u64 {
    std::env::var(k).ok().and_then(|v| crate::spill::parse_bytes(&v).ok()).unwrap_or(d)
}

/// The lowest level an error was found at, its error bits and lowest invariant code
#[derive(Clone, Copy)]
struct Found {
    level: u64,
    err: u64,
    inv: u32,
}

fn found_at(best: &mut Option<Found>, level: u64, err: u64, inv: u32, slice: i64) {
    let err = err & SPEC_ERRORS;
    if err == 0 {
        return;
    }
    if best.is_none_or(|b| level < b.level) {
        eprintln!("SWEEP_ERROR found at level {level} in slice {slice} (err {err:#x}, inv {inv}); lowest so far {:?}", best.map(|b| b.level));
    }
    match best {
        Some(b) if b.level < level => {}
        Some(b) if b.level == level => {
            b.err |= err;
            b.inv = first_failure(b.inv, inv);
        }
        _ => *best = Some(Found { level, err, inv }),
    }
}

/// The sweep search; `WS_SWEEP_*` set it up. The bucket directory is removed when it ends,
/// however it ends
pub(crate) fn run<P: Spec>(inline: bool, threads: usize, deadlock: bool, compact_slots: u64) -> Result<Value> {
    let dir = PathBuf::from(std::env::var("WS_SWEEP_DIR").map_err(|_| eyre!("WS_SWEEP_DIR must name the bucket directory"))?);
    let r = run_in::<P>(inline, threads, deadlock, compact_slots, &dir);
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    r
}

fn run_in<P: Spec>(inline: bool, threads: usize, deadlock: bool, compact_slots: u64, dir: &std::path::Path) -> Result<Value> {
    let m = P::meta();
    // interned values are handles into this process's arena, which the bucket files keep as
    // they are, as the run never leaves the process
    if m.symmetry || m.view || m.runtime.is_some() {
        bail!("the sweep prototype runs no model under SYMMETRY or VIEW, or with TLC's runtime operators");
    }
    let desc = std::env::var("WS_SWEEP_DESC").map_err(|_| eyre!("WS_SWEEP_DESC must name the model.json"))?;
    let vars = std::env::var("WS_SWEEP_VARS").map_err(|_| eyre!("WS_SWEEP_VARS must list psi's variables"))?;
    let disk_cap = env_u64("WS_SWEEP_DISK_CAP", 140 << 30);
    let rss_cap = env_u64("WS_SWEEP_RSS_CAP", 56 << 30);
    let secs_cap = std::env::var("WS_SWEEP_SECS").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(f64::INFINITY);
    let check_every = std::env::var("WS_SWEEP_CHECK_EVERY").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(1 << 16);
    let level = std::env::var("WS_SWEEP_ZSTD").ok().and_then(|v| v.parse::<i32>().ok()).unwrap_or(3);
    let psi = Psi::load::<P>(&desc, &vars)?;
    eprintln!("SWEEP psi {}", psi.describe());
    std::fs::create_dir_all(dir)?;
    if std::fs::read_dir(dir)?.next().is_some() {
        bail!("the bucket directory {} is not empty", dir.display());
    }
    let buckets = Buckets { dir: dir.to_path_buf(), level, files: Mutex::new(BTreeMap::new()), live: AtomicU64::new(0), peak: AtomicU64::new(0), total: AtomicU64::new(0), states: AtomicU64::new(0), hard_cap: disk_cap + (disk_cap / 16).max(1 << 30), flush_bytes: env_u64("WS_SWEEP_CHUNK_BYTES", FLUSH_BYTES as u64) as usize, sort_chunks: std::env::var_os("WS_SWEEP_SORT").is_some(), stats: std::env::var_os("WS_SWEEP_STATS").is_some() };
    let start = Instant::now();
    // Init's states count in `generated_in_model` as the plain search's seed level emits them
    let mut tot = Totals { gen_all: m.init_generated, gen_in: P::init().len() as u64, ..Default::default() };
    let mut best: Option<Found> = None;
    let mut checks = 0u64;

    // the initial states: their invariants are level 0, then they wait in the files of depth 0
    let init = P::init();
    let code = init_pruned_inv::<P>();
    if code != 0 {
        found_at(&mut best, 0, ERR_INVARIANT, code, i64::MIN);
    }
    for s in init {
        let c = P::invariants_hold(s);
        if c != 0 {
            found_at(&mut best, 0, ERR_INVARIANT, c, i64::MIN);
        }
        let mine = psi.of(s.as_ref());
        let d = psi.decoded::<P>(s)?;
        checks += 1;
        if d != mine {
            bail!("SWEEP psi check failed on an initial state: {mine} from the layout, {d} from the decoder");
        }
    }
    if best.is_none() {
        init_error::<P>()?;
        let mut by: BTreeMap<i64, Packer> = BTreeMap::new();
        let mut n: BTreeMap<i64, u64> = BTreeMap::new();
        for s in init {
            let q = psi.of(s.as_ref());
            by.entry(q).or_insert_with(|| Packer::new(P::W)).push(s.as_ref());
            *n.entry(q).or_default() += 1;
        }
        for (q, p) in by {
            buckets.append(q, 0, n[&q], &p.into_bytes(), INIT_SRC)?;
        }
    }

    let mut slices: Vec<Value> = Vec::new();
    // `WS_SWEEP_STATS`: cross-slice edges by psi step, and each slice's seeds
    let mut delta_hist = vec![0u64; DELTAS];
    let mut stats_targets: Vec<Value> = Vec::new();
    let mut stopped: Option<String> = None;
    let mut set_peak = 0u64;
    let mut keys_peak = 0u64;
    let mut front_peak = 0u64;
    let mut cross_total = 0u64;
    let mut seeds_total = 0u64;
    let mut widest = 0u64;
    while let Some(q) = buckets.next_slice() {
        let t_slice = Instant::now();
        let files = buckets.take_slice(q);
        let mut set = Set::new(compact_slots);
        let mut fi = 0;
        let mut d = files[0].0;
        let d_first = d;
        let mut cur_next: Vec<Block> = Vec::new();
        let (mut s_gen, mut s_cross, mut s_seeds_in, mut s_seeds_new, mut s_widest, mut s_front, mut s_last) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, d);
        let mut s_levels = 0u64;
        // `WS_SWEEP_STATS`: the slice's seeds as read, and its cross-slice edges by psi step
        let mut slice_keys: Vec<SeedKey> = Vec::new();
        let mut s_delta = vec![0u64; DELTAS];
        // seconds admitting seeds, expanding (the workers' passes), and growing the set
        let (mut t_seeds, mut t_expand, mut t_room) = (0f64, 0f64, 0f64);
        loop {
            if best.is_some_and(|b| d > b.level) {
                break;
            }
            // the seeds of depth d
            let mut seeds: Vec<Block> = Vec::new();
            if fi < files.len() && files[fi].0 == d {
                let (_, bytes, states) = files[fi];
                let t0 = Instant::now();
                let reader = SeedReader::open(&buckets.path(q, d), bytes, buckets.stats)?;
                let mut got = Got::<P::St>::default();
                loop {
                    let trip = set.room::<P>(states.min(1 << 22), threads)?;
                    let front = front_of::<P>(set.hot.is_some(), None);
                    let sinks = {
                        let (table, hot) = (&set.table, set.hot.as_ref());
                        let (psi, buckets, reader) = (&psi, &buckets, &reader);
                        let bad_psi = AtomicU64::new(0);
                        let r = workers::<P>(threads, trip, || Sink::new(table, hot, psi, q, d + 1, buckets, front, check_every), |sink| {
                            let mut z = Vec::new();
                            let Some((n, raw_len, src)) = reader.next(&mut z) else { return false };
                            let raw = zstd::bulk::decompress(&z, raw_len).expect("checker error: a bucket chunk did not unpack");
                            let mut buf = vec![0u64; P::W];
                            let mut k = 0u32;
                            packed::each_in(&raw, P::W, &mut buf, |w| {
                                let s = P::load(w);
                                // the files are routed by psi, so this is a sample check only
                                if (check_every != 0 && P::fingerprint(&s) % check_every == 0) && psi.of(s.as_ref()) != q {
                                    bad_psi.fetch_add(1, Ordering::Relaxed);
                                }
                                sink.seeds_in += 1;
                                if buckets.stats {
                                    sink.seed_keys.push(SeedKey { fp: P::fingerprint(&s), src, d });
                                }
                                sink.admit(&s);
                                k += 1;
                            });
                            assert_eq!(k, n, "checker error: a bucket chunk held {k} states, not {n}");
                            true
                        });
                        if bad_psi.load(Ordering::Relaxed) != 0 {
                            bail!("checker error: {} seeds of slice {q} have another psi", bad_psi.load(Ordering::Relaxed));
                        }
                        r
                    };
                    let a0 = got.added;
                    for s in sinks {
                        got.take(s);
                    }
                    set.keys += got.added - a0;
                    // the states that found no room go in now, the table grown first
                    while !got.pending.is_empty() {
                        let pend = std::mem::take(&mut got.pending);
                        set.room::<P>(pend.len() as u64, threads)?;
                        let mut sink = Sink::<P>::new(&set.table, set.hot.as_ref(), &psi, q, d + 1, &buckets, front_of::<P>(set.hot.is_some(), None), check_every);
                        sink.probes = MAX_PROBE;
                        for s in &pend {
                            sink.admit(s);
                        }
                        let a0 = got.added;
                        got.take(sink);
                        set.keys += got.added - a0;
                    }
                    set.peak_bytes = set.peak_bytes.max(set.bytes());
                    if reader.left.load(Ordering::Relaxed) == 0 {
                        break;
                    }
                }
                drop(reader);
                buckets.remove(q, d, bytes);
                t_seeds += t0.elapsed().as_secs_f64();
                fi += 1;
                if let Some(b) = got.bad.take() {
                    bail!("SWEEP psi check failed: {b}");
                }
                checks += got.checks;
                s_seeds_in += got.seeds_in;
                let new: u64 = got.next.iter().map(|b| b.n as u64).sum();
                s_seeds_new += new;
                found_at(&mut best, d, got.err, got.inv, q);
                slice_keys.append(&mut got.seed_keys);
                seeds = got.next;
            }
            let mut blocks = std::mem::take(&mut cur_next);
            blocks.extend(seeds);
            let level = packed::Level::new(blocks);
            let width = level.width;
            if width == 0 {
                if fi >= files.len() {
                    break;
                }
                d = files[fi].0;
                continue;
            }
            tot.distinct += width;
            tot.depth = tot.depth.max(d + 1);
            s_widest = s_widest.max(width);
            s_last = d;
            s_levels += 1;
            // expanding depth d is level d + 1, so it is skipped past the lowest error's level
            if best.is_some_and(|b| d + 1 > b.level) {
                break;
            }
            let level = level;
            let nblocks = level.blocks.len();
            let mut from = 0;
            let mut got = Got::<P::St>::default();
            while from < nblocks {
                let left: u64 = (nblocks - from) as u64 * packed::BLOCK as u64;
                let tr = Instant::now();
                let trip = set.room::<P>((left * 2).min(1 << 22), threads)?;
                t_room += tr.elapsed().as_secs_f64();
                let front = front_of::<P>(set.hot.is_some(), None);
                let frontier = level.bytes_from(from) + got.next_bytes;
                s_front = s_front.max(frontier);
                let sinks = {
                    let (table, hot) = (&set.table, set.hot.as_ref());
                    let (psi, buckets) = (&psi, &buckets);
                    let idx = AtomicUsize::new(from);
                    let lv = &level;
                    let tw = Instant::now();
                    let r = workers::<P>(threads.min(nblocks - from).max(1), trip, || Sink::new(table, hot, psi, q, d + 1, buckets, front, check_every), |sink| {
                        let k = idx.fetch_add(1, Ordering::Relaxed);
                        if k >= nblocks {
                            return false;
                        }
                        let block = lv.take(k);
                        let mut buf = vec![0u64; P::W];
                        block.each(P::W, &mut buf, |w| {
                            let s = P::load(w);
                            sink.parent = Some(s);
                            sink.parent_guarded = psi.guarded_part(s.as_ref());
                            if P::successors(&s, inline, sink) == 0 && deadlock {
                                sink.err |= ERR_DEADLOCK;
                            }
                        });
                        true
                    });
                    from = idx.load(Ordering::Relaxed).min(nblocks);
                    t_expand += tw.elapsed().as_secs_f64();
                    r
                };
                let added_before = got.added;
                for s in sinks {
                    got.take(s);
                }
                set.keys += got.added - added_before;
                while !got.pending.is_empty() {
                    let pend = std::mem::take(&mut got.pending);
                    set.room::<P>(pend.len() as u64, threads)?;
                    let mut sink = Sink::<P>::new(&set.table, set.hot.as_ref(), &psi, q, d + 1, &buckets, front_of::<P>(set.hot.is_some(), None), check_every);
                    sink.probes = MAX_PROBE;
                    for s in &pend {
                        sink.admit(s);
                    }
                    let a0 = got.added;
                    got.take(sink);
                    set.keys += got.added - a0;
                }
                set.peak_bytes = set.peak_bytes.max(set.bytes());
                if let Some(e) = got.io.take() {
                    bail!("writing a bucket file failed: {e}");
                }
            }
            if let Some((p, c)) = got.mono {
                let mut slot = None;
                P::traced_successors(&p, &mut |k, t| {
                    if slot.is_none() && t.as_ref() == c.as_ref() {
                        slot = Some(k);
                    }
                });
                let action = slot.and_then(|k| m.slot_names.get(k as usize)).copied().unwrap_or("?");
                let names: Vec<&str> = psi.vars.iter().map(|v| v.0.as_str()).collect();
                bail!(
                    "SWEEP MONOTONICITY VIOLATED: action {action} takes psi from {} to {} at depth {d}; per variable {names:?}: parent {:?}, successor {:?}",
                    psi.of(p.as_ref()),
                    psi.of(c.as_ref()),
                    psi.per_var(p.as_ref()),
                    psi.per_var(c.as_ref())
                );
            }
            if let Some(b) = got.bad.take() {
                bail!("SWEEP psi check failed: {b}");
            }
            checks += got.checks;
            tot.gen_all += got.gen_all;
            tot.gen_in += got.gen_in;
            s_gen += got.gen_all;
            s_cross += got.cross_n;
            s_front = s_front.max(got.next_bytes);
            found_at(&mut best, d + 1, got.err, got.inv, q);
            for (k, n) in got.delta_hist.iter().enumerate() {
                delta_hist[k] += n;
                s_delta[k] += n;
            }
            cur_next = got.next;
            d += 1;
            let live = buckets.live.load(Ordering::Relaxed);
            if live > disk_cap {
                stopped = Some(format!("bucket files reached {} on disk, past the cap of {}", human_bytes(live), human_bytes(disk_cap)));
            }
            let r = rss_now();
            if r > rss_cap {
                stopped = Some(format!("resident set reached {}, past the cap of {}", human_bytes(r), human_bytes(rss_cap)));
            }
            if start.elapsed().as_secs_f64() > secs_cap {
                stopped = Some(format!("the run passed its {secs_cap} s"));
            }
            if stopped.is_some() {
                break;
            }
            if set.keys > 50_000_000 {
                eprintln!("SWEEP_LEVEL psi={q} depth={} slice_distinct={} set={} frontier={} disk_live={} rss={} t={:.0}s", d, set.keys, human_bytes(set.bytes()), human_bytes(s_front), human_bytes(live), human_bytes(r), start.elapsed().as_secs_f64());
            }
        }
        // a slice cut short leaves its states uncounted as a whole: report it as partial
        let complete = stopped.is_none();
        // the files past the lowest error's level are not needed
        if complete {
            for &(fd, bytes, _) in &files[fi..] {
                buckets.remove(q, fd, bytes);
            }
        }
        set_peak = set_peak.max(set.peak_bytes);
        keys_peak = keys_peak.max(set.keys);
        front_peak = front_peak.max(s_front);
        cross_total += s_cross;
        seeds_total += s_seeds_in;
        widest = widest.max(s_widest);
        if buckets.stats {
            let (fb, fs) = files.iter().fold((0u64, 0u64), |a, f| (a.0 + f.1, a.1 + f.2));
            let mut st = stats_of(&mut slice_keys);
            st["t"] = json!(q);
            st["bytes"] = json!(fb);
            st["states_written"] = json!(fs);
            st["seeds_new"] = json!(s_seeds_new);
            st["cross_out"] = json!(s_cross);
            st["delta_out"] = json!(s_delta);
            stats_targets.push(st);
            slice_keys = Vec::new();
        }
        let rec = json!({
            "psi": q, "distinct": set.keys, "seeds_in": s_seeds_in, "seeds_new": s_seeds_new, "depth_first": d_first, "depth_last": s_last, "levels": s_levels,
            "widest_level": s_widest, "peak_frontier_bytes": s_front, "set_peak_bytes": set.peak_bytes, "set_keys_in_compact": set.hot.as_ref().map_or(0, Shards::len),
            "table_grows": set.grows, "compact_moves": set.moves, "generated": s_gen, "cross_out": s_cross, "complete": complete,
            "total_distinct": tot.distinct, "disk_live": buckets.live.load(Ordering::Relaxed), "rss": rss_now(), "secs": t_slice.elapsed().as_secs_f64(), "seeds_s": t_seeds, "expand_s": t_expand, "room_s": t_room, "t": start.elapsed().as_secs_f64(),
        });
        eprintln!("SWEEP_SLICE {rec}");
        slices.push(rec);
        drop(set);
        if stopped.is_some() {
            break;
        }
    }

    let secs = start.elapsed().as_secs_f64();
    let pending: u64 = buckets.files.lock().unwrap_or_else(|e| e.into_inner()).values().map(|v| v.1).sum();
    let sweep = json!({
        "psi": psi.describe(), "slices": slices.len(), "slice_profile": slices, "psi_checks": checks,
        "set_peak_bytes": set_peak, "slice_keys_peak": keys_peak, "frontier_peak_bytes": front_peak,
        "disk_peak_bytes": buckets.peak.load(Ordering::Relaxed), "disk_total_bytes": buckets.total.load(Ordering::Relaxed), "disk_states_written": buckets.states.load(Ordering::Relaxed),
        "cross_edges": cross_total, "seeds_read": seeds_total, "pending_states_left": pending,
        "stopped": stopped, "error_level": best.map(|b| b.level), "zstd_level": level, "check_every": check_every, "chunk_bytes": buckets.flush_bytes, "sort_chunks": buckets.sort_chunks,
        "stats": if buckets.stats { json!({"delta_hist": delta_hist, "targets": stats_targets}) } else { Value::Null },
    });
    let extra = json!({"threads": threads, "inline": inline, "peak_rss": peak_rss(), "sweep": sweep});
    tot.widest = widest;
    let out = summary::<P>("cpu-sweep", &tot, secs, extra);
    if let Some(b) = best {
        return match check::<P>(b.err, b.inv) {
            Err(e) => match e.downcast::<Stopped>() {
                Ok(mut stop) => {
                    let mut o = out;
                    o["sweep_violation"] = json!({"level": b.level, "err": b.err, "inv": b.inv, "cause": format!("{:?}", stop.cause)});
                    eprintln!("SWEEP_VIOLATION level={} cause={:?}", b.level, stop.cause);
                    stop.summary = Some(o);
                    Err(Report::new(stop))
                }
                Err(e) => Err(e),
            },
            Ok(()) => Ok(out),
        };
    }
    Ok(out)
}

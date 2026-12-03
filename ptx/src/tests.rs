//! The emitted PTX, run on the host simulator, against `warpspec_lir::interp`: the
//! differential fuzz cases of warpspec-lir (lir/tests/diff_fuzz), and over every checked-in
//! model (model/gen) each entry point on reachable states and on those states with random
//! bits flipped, then whole searches through the real kernels, with the exact visited table
//! and with the compact set

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use warpspec_lir::interp::{self, Interp, Value};
use warpspec_lir::ir::{Int, Module};

use crate::Target;
use crate::isa::{Body, Class, Function, Inst, It, Kind, Module as Ptx, Src};
use crate::kernels::{ERR_DEADLOCK, ERR_INVARIANT};
use crate::lower::{DataSet, ModuleCx, Val, reg_bits, translate};
use crate::test_support::{Machine, Stop};

// shared with warpspec-lir's differential tests, which use only part of each
#[allow(dead_code)]
#[path = "../../lir/tests/diff_fuzz/case.rs"]
mod case;
#[allow(dead_code)]
#[path = "../../lir/tests/diff_fuzz/curated.rs"]
mod curated;
#[allow(dead_code)]
#[path = "../../lir/tests/diff_fuzz/random.rs"]
mod random;

const ERR_ENCODING: u64 = crate::lower::ERR_ENCODING;

fn models() -> Vec<(String, Module)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../model/gen");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("model/gen")
        .map(|e| e.expect("an entry").path())
        .collect();
    paths.sort();
    assert!(paths.len() >= 30, "{paths:?}");
    paths
        .iter()
        .map(|p| {
            let name = p
                .file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            let src = std::fs::read_to_string(p).expect("read the model");
            let m = warpspec_lir::lower(&src).unwrap_or_else(|b| panic!("{name}: {b}"));
            (name, m)
        })
        .collect()
}

/// The kernels `emit` builds, optimizer included, as instructions the simulator runs; the
/// tests compare them with the interpreter of the unoptimized module
fn ptx(m: &Module) -> Ptx {
    let o = warpspec_lir::opt::optimize(m);
    crate::kernels::module(&o, Target::new(89).expect("sm_89"), m.meta.symmetry)
        .expect("the kernels")
}

fn state(s: &[u64]) -> Value {
    Value::Array(
        s.iter()
            .map(|&w| Value::Int(Int::U64, i128::from(w)))
            .collect(),
    )
}

fn words(v: &Value) -> Vec<u64> {
    let Value::Array(ws) = v else {
        panic!("a state: {v:?}")
    };
    ws.iter()
        .map(|w| w.bits().expect("a word") as u64)
        .collect()
}

fn scalar(v: &Value) -> u64 {
    v.bits().expect("a scalar") as u64
}

/// What `successors` reports, as the interpreter runs it
#[derive(Default)]
struct Rec {
    generated: u64,
    overflow: bool,
    emitted: Vec<Vec<u64>>,
}

impl interp::Sink for Rec {
    fn generated(&mut self) {
        self.generated += 1;
    }
    fn overflow(&mut self) {
        self.overflow = true;
    }
    fn emit(&mut self, s: Value) {
        self.emitted.push(words(&s));
    }
}

/// A call's result: a value, or a panic of a release build
fn interp_call(it: &Interp, f: &str, s: &[u64], sink: Option<&mut Rec>) -> Option<Value> {
    let sink = sink.map(|r| r as &mut dyn interp::Sink);
    match it.call(f, &mut [state(s)], sink) {
        Ok(v) => Some(v),
        Err(interp::Error::Panic(_)) => None,
        Err(e) => panic!("{f}: {e}"),
    }
}

fn sim<T>(r: Result<T, Stop>) -> Option<T> {
    match r {
        Ok(v) => Some(v),
        Err(Stop::Trap) => None,
        Err(e) => panic!("the simulator stopped: {e:?}"),
    }
}

/// A small deterministic generator, so a failure reproduces
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Up to `n` states reachable from Init, breadth first, then each with a random bit flipped
fn sample(m: &Module, it: &Interp, n: usize) -> Vec<Vec<u64>> {
    let w = m.meta.words as usize;
    let mut seen = HashSet::new();
    let mut queue: std::collections::VecDeque<Vec<u64>> =
        m.meta.init.chunks(w).map(<[u64]>::to_vec).collect();
    let mut out = Vec::new();
    while let Some(s) = queue.pop_front() {
        if out.len() >= n {
            break;
        }
        if !seen.insert(s.clone()) {
            continue;
        }
        let mut rec = Rec::default();
        if interp_call(it, "successors", &s, Some(&mut rec)).is_some() {
            queue.extend(rec.emitted);
        }
        out.push(s);
    }
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let flipped: Vec<Vec<u64>> = out
        .iter()
        .map(|s| {
            let mut t = s.clone();
            let bit = rng.next() % (64 * w as u64);
            t[(bit / 64) as usize] ^= 1 << (bit % 64);
            t
        })
        .collect();
    out.extend(flipped);
    out
}

/// What one state gives under one build: fingerprint, invariant code, and from `successors`
/// the counters a level kernel flushes and the states it emitted
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    fingerprint: Option<u64>,
    invariants: Option<u64>,
    successors: Option<([u64; 5], Vec<Vec<u64>>)>,
}

/// What the emit function returns for the `k`th emit of a state, made up so the expand
/// kernel's unpacking of it is checked too: (result, new, error bits, invariant code)
fn made_up(k: u64) -> (u64, u64, u64, u64) {
    let added = k % 2;
    let err = if k % 3 == 2 { 8 } else { 0 } | if k % 5 == 4 { 2 } else { 0 };
    let code = [0, 3, 0, 1 << 30 | 2, 5][(k % 5) as usize];
    (code << 32 | err << 8 | added, added, err, code)
}

fn interp_outcome(m: &Module, it: &Interp, s: &[u64]) -> Outcome {
    let mut rec = Rec::default();
    let successors = interp_call(it, "successors", s, Some(&mut rec)).map(|n| {
        let mut st = [rec.generated, rec.emitted.len() as u64, 0, 0, 0];
        let mut inv = 0;
        for k in 0..rec.emitted.len() as u64 {
            let (_, added, err, code) = made_up(k);
            st[2] += added;
            st[3] |= err;
            if code != 0 {
                inv = if inv == 0 { code } else { inv.min(code) };
            }
        }
        if rec.overflow {
            st[3] |= ERR_ENCODING;
        }
        if scalar(&n) == 0 && m.meta.check_deadlock {
            st[3] |= ERR_DEADLOCK;
        }
        if inv != 0 {
            st[4] = 0xffff_ffff - inv;
        }
        (st, rec.emitted)
    });
    Outcome {
        fingerprint: interp_call(it, "fingerprint", s, None).map(|v| scalar(&v)),
        invariants: interp_call(it, "invariants_hold", s, None).map(|v| scalar(&v)),
        successors,
    }
}

fn ptx_outcome(p: &Ptx, w: u64, s: &[u64]) -> Outcome {
    let emitted = RefCell::new(Vec::new());
    let mut mc = Machine::new(p);
    mc.hook(
        crate::lower::EMIT_FN,
        Box::new(|_, args| {
            let mut e = emitted.borrow_mut();
            e.push(args[5..].to_vec());
            made_up(e.len() as u64 - 1).0
        }),
    );
    let fingerprint = sim(mc.call("ws_fingerprint", s)).map(|v| v.expect("a value"));
    let invariants = sim(mc.call("ws_invariants", s)).map(|v| v.expect("a value"));
    let cur = mc.mem.buffer(w);
    mc.mem.write_words(cur, s);
    let (next, next_len, table, stats) = (
        mc.mem.buffer(1),
        mc.mem.buffer(1),
        mc.mem.buffer(1),
        mc.mem.buffer(5),
    );
    let ran = sim(mc.launch(
        "ws_expand",
        &[cur, 1, next, next_len, 0, table, 1, stats],
        1,
    ));
    let successors = ran.map(|()| {
        let st: [u64; 5] = mc.mem.words(stats, 5).try_into().expect("5 words");
        (st, emitted.take())
    });
    Outcome {
        fingerprint,
        invariants,
        successors,
    }
}

#[test]
fn entry_points_match_the_interpreter() {
    let mut failed = Vec::new();
    let mut checked = 0;
    for (name, m) in models() {
        let it = Interp::new(&m).expect("an interpreter");
        let p = ptx(&m);
        for s in sample(&m, &it, 60) {
            let (want, got) = (
                interp_outcome(&m, &it, &s),
                ptx_outcome(&p, m.meta.words, &s),
            );
            checked += 1;
            if want != got {
                failed.push(format!(
                    "{name} {s:x?}:\n  interp {want:?}\n  ptx    {got:?}"
                ));
                break;
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(checked > 3000, "{checked} states");
}

/// The counters after a launch: stats words, then the next frontier
type Level = ([u64; 5], Vec<u64>);

/// A search as the kernels run it, on the interpreter: the level table and its counters as
/// the expand kernel keeps them, level by level, until a level reports an error, a panic stops
/// it (`None`), the frontier empties or `limit` states are found
fn interp_search(m: &Module, it: &Interp, limit: u64) -> Vec<Option<Level>> {
    let w = m.meta.words as usize;
    let mut table = HashSet::new();
    let mut st = [0u64; 5];
    let mut inv = 0u64;
    let mut levels = Vec::new();
    let mut cur: Vec<Vec<u64>> = m.meta.init.chunks(w).map(<[u64]>::to_vec).collect();
    let mut seeding = true;
    loop {
        let mut next = Vec::new();
        let mut panicked = false;
        let mut emit = |t: Vec<u64>, st: &mut [u64; 5], next: &mut Vec<u64>| -> bool {
            st[1] += 1;
            let Some(fp) = interp_call(it, "fingerprint", &t, None) else {
                return false;
            };
            if !table.insert(scalar(&fp)) {
                return true;
            }
            st[2] += 1;
            let Some(c) = interp_call(it, "invariants_hold", &t, None) else {
                return false;
            };
            let c = scalar(&c);
            if c != 0 {
                st[3] |= ERR_INVARIANT;
                inv = if inv == 0 { c } else { inv.min(c) };
            }
            next.extend(t);
            true
        };
        'states: for s in &cur {
            if seeding {
                if !emit(s.clone(), &mut st, &mut next) {
                    panicked = true;
                    break;
                }
                continue;
            }
            let mut rec = Rec::default();
            let Some(n) = interp_call(it, "successors", s, Some(&mut rec)) else {
                panicked = true;
                break;
            };
            st[0] += rec.generated;
            if rec.overflow {
                st[3] |= ERR_ENCODING;
            }
            if scalar(&n) == 0 && m.meta.check_deadlock {
                st[3] |= ERR_DEADLOCK;
            }
            for t in rec.emitted {
                if !emit(t, &mut st, &mut next) {
                    panicked = true;
                    break 'states;
                }
            }
        }
        if panicked {
            levels.push(None);
            return levels;
        }
        seeding = false;
        if inv != 0 {
            st[4] = 0xffff_ffff - inv;
        }
        levels.push(Some((st, next.clone())));
        if st[3] != 0 || next.is_empty() || table.len() as u64 >= limit {
            return levels;
        }
        cur = next.chunks(w).map(<[u64]>::to_vec).collect();
    }
}

/// The same search through the PTX kernels on the simulator
fn ptx_search(m: &Module, p: &Ptx, limit: u64) -> Vec<Option<Level>> {
    let w = m.meta.words;
    let (frontier, slots) = (4 * limit, 8 * limit);
    let mut mc = Machine::new(p);
    let cur = mc.mem.buffer(frontier * w);
    let next = mc.mem.buffer(frontier * w);
    let (next_len, table, stats) = (mc.mem.buffer(1), mc.mem.buffer(slots), mc.mem.buffer(5));
    let init = &m.meta.init;
    let mut n = init.len() as u64 / w;
    mc.mem.write_words(cur, init);
    let mut kernel = "ws_seed";
    let mut levels = Vec::new();
    loop {
        mc.mem.zero(next_len, 1);
        let ran = mc.launch(
            kernel,
            &[cur, n, next, next_len, frontier, table, slots, stats],
            n,
        );
        if sim(ran).is_none() {
            levels.push(None);
            return levels;
        }
        kernel = "ws_expand";
        let st: [u64; 5] = mc.mem.words(stats, 5).try_into().expect("5 words");
        n = mc.mem.words(next_len, 1)[0];
        assert!(n <= frontier, "frontier overflow");
        let states = mc.mem.words(next, n * w);
        levels.push(Some((st, states.clone())));
        let distinct = st[2];
        if st[3] != 0 || n == 0 || distinct >= limit {
            return levels;
        }
        mc.mem.write_words(cur, &states);
    }
}

/// The compact-set search (--compact) through the PTX kernels: each level's states after the
/// filter, then the distinct count, or the reason it stopped
fn ptx_compact_search(m: &Module, p: &Ptx, limit: u64, nb: u64) -> (Vec<Vec<u64>>, u64) {
    let w = m.meta.words;
    let (frontier, slots) = (4 * limit, 8 * limit);
    let mut mc = Machine::new(p);
    let set = mc.mem.buffer(nb * 8);
    let cur = mc.mem.buffer(frontier * w);
    let cand = mc.mem.buffer(frontier * w);
    let next = mc.mem.buffer(frontier * w);
    let (cand_len, next_len, table) = (mc.mem.buffer(1), mc.mem.buffer(1), mc.mem.buffer(slots));
    let (stats, fstats) = (mc.mem.buffer(5), mc.mem.buffer(4));
    let init = &m.meta.init;
    let n_init = init.len() as u64 / w;
    mc.mem.write_words(cur, init);
    let level = [cur, n_init, cand, cand_len, frontier, table, slots, stats];
    sim(mc.launch("ws_seed", &level, n_init)).expect("the seed runs");
    let mut levels = Vec::new();
    loop {
        let st = mc.mem.words(stats, 5);
        assert_eq!(st[3], 0, "an error in a level the exact search passed");
        let n_cand = mc.mem.words(cand_len, 1)[0];
        mc.mem.zero(next_len, 1);
        let filter = [cand, n_cand, next, next_len, frontier, set, nb, fstats];
        sim(mc.launch("ws_filter", &filter, n_cand)).expect("the filter runs");
        let n_next = mc.mem.words(next_len, 1)[0];
        let f = mc.mem.words(fstats, 4);
        assert_eq!(f[3], 0, "the filter's error bits");
        sim(mc.launch("ws_vinsert", &[next, n_next, set, nb, fstats], n_next))
            .expect("the insert runs");
        let f = mc.mem.words(fstats, 4);
        assert_eq!((f[0], f[3]), (0, 0), "the compact set lost a state");
        let states = mc.mem.words(next, n_next * w);
        levels.push(states.clone());
        if n_next == 0 || f[2] >= limit {
            return (levels, f[2]);
        }
        mc.mem.zero(table, slots);
        mc.mem.zero(cand_len, 1);
        mc.mem.write_words(cur, &states);
        let level = [cur, n_next, cand, cand_len, frontier, table, slots, stats];
        sim(mc.launch("ws_expand", &level, n_next)).expect("the expand runs");
    }
}

#[test]
fn searches_match_the_interpreter() {
    const LIMIT: u64 = 400;
    let mut failed = Vec::new();
    let mut compared = 0;
    for (name, m) in models() {
        let it = Interp::new(&m).expect("an interpreter");
        let p = ptx(&m);
        let want = interp_search(&m, &it, LIMIT);
        let got = ptx_search(&m, &p, LIMIT);
        if want != got {
            let at = want.iter().zip(&got).position(|(a, b)| a != b);
            failed.push(format!(
                "{name}: levels {} vs {}, first difference at {at:?}: {:?} vs {:?}",
                want.len(),
                got.len(),
                at.map(|i| &want[i]),
                at.map(|i| &got[i]),
            ));
            continue;
        }
        compared += 1;

        // a search with no error and no panic runs the compact set the same way
        let clean = want
            .iter()
            .all(|l| matches!(l, Some((st, _)) if st[3] == 0));
        if clean && want.len() > 1 {
            let (levels, distinct) = ptx_compact_search(&m, &p, LIMIT, 256);
            let exact: Vec<Vec<u64>> = want.iter().map(|l| l.clone().expect("a level").1).collect();
            let found = want.last().expect("a level").as_ref().expect("a level").0[2];
            if levels != exact || distinct != found {
                failed.push(format!(
                    "{name}: compact search found {distinct} in {} levels, exact {found} in {}",
                    levels.len(),
                    exact.len()
                ));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(compared >= 30, "{compared} models");
}

#[test]
fn fingerprints_kernel_matches_the_model() {
    let (name, m) = models()
        .into_iter()
        .find(|(n, _)| n == "kvs_small")
        .expect("kvs_small");
    let it = Interp::new(&m).expect("an interpreter");
    let states = sample(&m, &it, 50);
    let w = m.meta.words;
    let flat: Vec<u64> = states.concat();
    let n = states.len() as u64;
    let p = ptx(&m);
    let mut mc = Machine::new(&p);
    let (buf, out) = (mc.mem.buffer(n * w), mc.mem.buffer(n));
    mc.mem.write_words(buf, &flat);
    sim(mc.launch("ws_fingerprints", &[buf, n, out], n)).expect("runs");
    let want: Vec<u64> = states
        .iter()
        .map(|s| scalar(&interp_call(&it, "fingerprint", s, None).expect("a fingerprint")))
        .collect();
    assert_eq!(mc.mem.words(out, n), want, "{name}");
}

#[test]
fn targets_parse_to_the_nearest_known_arch() {
    let t = |a: &str| Target::parse(a).map(|t| (t.sm(), t.ptx_version()));
    assert_eq!(t("sm_89"), Some((89, (7, 8))));
    assert_eq!(t("sm_90a"), Some((90, (7, 8))));
    assert_eq!(t("compute_75"), Some((75, (6, 3))));
    // a GPU newer than every known arch runs the newest PTX
    assert_eq!(t("sm_130"), Some((121, (8, 8))));
    assert_eq!(t("sm_88"), Some((87, (7, 4))));
    assert_eq!(t("sm_61"), None);
    assert_eq!(t("gfx90a"), None);
}

/// The lowering drops the checks of the states CONSTRAINT prunes, so a search on the kernels
/// would pass the violation TLC finds on pruned x = 4
#[test]
fn pruned_state_checks_are_a_blocker() {
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../model/gen/trace_pruned.rs"),
    )
    .expect("read the model");
    let m = warpspec_lir::lower(&src).expect("lowers");
    assert!(m.meta.pruned_checks);
    let target = Target::new(89).expect("sm_89");
    let b = crate::emit(&m, target).expect_err("a blocker");
    assert_eq!(b.kind, warpspec_lir::gpu::Kind::PrunedChecks);
    assert!(crate::emit_skipping_pruned_checks(&m, target).is_ok());
}

#[test]
fn wide_integers_are_a_blocker() {
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../model/gen/trace_diehard.rs"),
    )
    .expect("read the model")
    .replace(
        "pub fn fingerprint(s: &State) -> u64 {\n    fmix(",
        "pub fn fingerprint(s: &State) -> u64 {\n    let wide: u128 = s[0] as u128;\n    fmix((wide as u64) ^ ",
    );
    assert!(src.contains("u128"), "the edit applies");
    let b = crate::emit_model(&src, Target::new(89).expect("sm_89")).expect_err("a blocker");
    assert_eq!(
        b.kind,
        warpspec_lir::gpu::Kind::WideInteger {
            bits: 128,
            limit: 64
        }
    );
}

/// A device function computing fuzz case `c`'s function of its arguments, a bool result as
/// 0 or 1
fn case_function(cx: &ModuleCx, data: &mut DataSet, c: &case::Case) -> Result<Function, String> {
    let f = cx.func(&c.name)?;
    let mut b = Body::default();
    let class = |i: Int| {
        if i.bits() == 64 {
            Class::B64
        } else {
            Class::B32
        }
    };
    let params: Vec<_> = c.params.iter().map(|&i| b.reg(class(i))).collect();
    let ret = b.reg(match c.ret {
        case::Ret::Int(i) => class(i),
        case::Ret::Bool => Class::B32,
    });
    let args = params.iter().map(|&r| Val::S(r)).collect();
    let Val::S(v) = translate(cx, data, &mut b, f, args, None)? else {
        return Err("no scalar result".into());
    };
    let v = match c.ret {
        case::Ret::Bool => b.selp(It::U32, 1u64, 0u64, v),
        case::Ret::Int(_) => v,
    };
    b.push(Inst::Mov {
        d: ret,
        a: Src::Reg(v),
    });
    b.push(Inst::Ret);
    Ok(Function {
        name: c.name.clone(),
        kind: Kind::Func {
            params,
            ret: Some(ret),
        },
        body: b,
    })
}

fn env_num(name: &str) -> Option<u64> {
    let v = std::env::var(name).ok()?;
    let v = v.trim();
    let parsed = match v.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16),
        None => v.parse(),
    };
    Some(parsed.unwrap_or_else(|_| panic!("{name}={v} is not a number")))
}

/// ptxas, when this machine has it: `WARPSPEC_PTXAS`, /usr/local/cuda/bin/ptxas or on PATH
fn ptxas() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("WARPSPEC_PTXAS") {
        return Some(p.into());
    }
    let cuda = PathBuf::from("/usr/local/cuda/bin/ptxas");
    if cuda.is_file() {
        return Some(cuda);
    }
    std::process::Command::new("ptxas")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|_| "ptxas".into())
}

/// The fuzz cases of warpspec-lir's differential tests, each row through the PTX on the
/// simulator against the interpreter, and the whole batch through ptxas where there is one.
/// `WARPSPEC_LIR_FUZZ_SEED` and `WARPSPEC_LIR_FUZZ_CASES` pick the random cases, as there
#[test]
fn fuzz_cases_match_the_interpreter() {
    let seed = env_num("WARPSPEC_LIR_FUZZ_SEED").unwrap_or(0x5eed_1a5e_d1ff_f022);
    let count = env_num("WARPSPEC_LIR_FUZZ_CASES").unwrap_or(300) as usize;
    let mut cases = curated::all();
    cases.extend(random::cases(seed, count, "r", 24));
    let mut src = String::from(case::PRELUDE);
    for c in &cases {
        src.push('\n');
        src.push_str(&c.src);
        src.push('\n');
    }
    let m = warpspec_lir::lower(&src).expect("the cases lower");
    let it = Interp::new(&m).expect("an interpreter");
    let cx = ModuleCx::new(&m).expect("a context");
    let mut data = DataSet::default();
    let mut funcs = Vec::new();
    let mut run = Vec::new();
    for c in &cases {
        // 128-bit integers are a blocker of the whole model, not a case to run
        if c.src.contains("128") {
            continue;
        }
        let f = case_function(&cx, &mut data, c).unwrap_or_else(|e| panic!("{}: {e}", c.name));
        funcs.push(f);
        run.push(c);
    }
    assert!(
        run.len() > cases.len() / 2,
        "{} of {} cases",
        run.len(),
        cases.len()
    );
    let target = Target::new(89).expect("sm_89");
    let p = Ptx {
        version: target.ptx_version(),
        sm: target.sm(),
        data: data.data,
        funcs,
    };
    let mut mc = Machine::new(&p);
    let (mut failed, mut rows) = (Vec::new(), 0);
    for c in &run {
        for row in &c.rows {
            let mut args: Vec<Value> = row
                .iter()
                .zip(&c.params)
                .map(|(&v, &i)| Value::int(i, v))
                .collect();
            let want = match it.call(&c.name, &mut args, None) {
                Ok(v) => Some(v.bits().expect("a scalar") as i128),
                Err(interp::Error::Panic(_)) => None,
                Err(interp::Error::OutOfFuel) => continue,
                Err(e) => panic!("{}: {e}", c.name),
            };
            let want = want.map(|v| match c.ret {
                case::Ret::Int(i) => reg_bits(i, v),
                case::Ret::Bool => v as u64,
            });
            let regs: Vec<u64> = row
                .iter()
                .zip(&c.params)
                .map(|(&v, &i)| reg_bits(i, v))
                .collect();
            mc.fuel = 1 << 26;
            let got = match mc.call(&c.name, &regs) {
                Ok(v) => Some(v.expect("a value")),
                Err(Stop::Trap) => None,
                Err(Stop::OutOfFuel) => continue,
                Err(e) => panic!("{}: {e:?}\n{}", c.name, c.src),
            };
            rows += 1;
            if want != got {
                failed.push(format!(
                    "{} {row:?}: interp {want:x?}, ptx {got:x?}\n{}",
                    c.name, c.src
                ));
            }
        }
    }
    assert!(
        failed.is_empty(),
        "{} mismatches:\n{}",
        failed.len(),
        failed[..failed.len().min(5)].join("\n")
    );
    assert!(rows > 2000, "{rows} rows");

    assembles(&p, "fuzz");
}

/// Assembles `p`'s functions for sm_89 with ptxas, when this machine has it
fn assembles(p: &Ptx, tag: &str) {
    let Some(ptxas) = ptxas() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("warpspec-ptx-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    let path = dir.join(format!("{tag}.ptx"));
    std::fs::write(&path, p.print()).expect("write the PTX");
    let out = std::process::Command::new(ptxas)
        .args(["--gpu-name", "sm_89", "-c", "-o"])
        .arg(dir.join(format!("{tag}.cubin")))
        .arg(&path)
        .output()
        .expect("run ptxas");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "{tag}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A store nothing reads at an index out of its array's range still traps once the
/// optimizer has folded the index to a literal, and one in range goes; a read out of range
/// traps where Rust reaches it and nowhere else
#[test]
fn literal_indices_out_of_range_trap_where_reached() {
    let src = format!(
        "{}\n{}",
        case::PRELUDE,
        r#"
pub fn dead_oob(x: u64) -> u64 {
    let mut a = [0u64; 1];
    a[((x & 0) + 1) as usize] = 42;
    7
}
pub fn dead_oob_inner(x: u64) -> u64 {
    let mut g = [[0u64; 2]; 1];
    g[0][((x & 0) + 2) as usize] = 1;
    7
}
pub fn dead_in_bounds(x: u64) -> u64 {
    let mut g = [[0u64; 2]; 1];
    g[0][((x & 0) + 1) as usize] = x;
    7
}
pub fn guarded_oob(x: u64) -> u64 {
    let a = [0u64; 1];
    let c = x != 0 && a[((x & 0) + 1) as usize] == 0;
    if c { 1 } else { 0 }
}
pub fn tabled_oob(x: u64) -> u64 {
    let a = [0u64; 1];
    let c = (a[((x & 0) + 1) as usize] == 0) && false;
    if c { 1 } else { 0 }
}
"#
    );
    let m = warpspec_lir::opt::optimize(&warpspec_lir::lower(&src).expect("lowers"));
    let cx = ModuleCx::new(&m).expect("a context");
    let mut data = DataSet::default();
    let names = [
        "dead_oob",
        "dead_oob_inner",
        "dead_in_bounds",
        "guarded_oob",
        "tabled_oob",
    ];
    let funcs = names
        .iter()
        .map(|&name| {
            let c = case::Case {
                name: name.to_string(),
                src: String::new(),
                params: vec![Int::U64],
                ret: case::Ret::Int(Int::U64),
                rows: Vec::new(),
            };
            case_function(&cx, &mut data, &c).unwrap_or_else(|e| panic!("{name}: {e}"))
        })
        .collect();
    let target = Target::new(89).expect("sm_89");
    let p = Ptx {
        version: target.ptx_version(),
        sm: target.sm(),
        data: data.data,
        funcs,
    };
    let mut mc = Machine::new(&p);
    for x in [0, 4, u64::MAX] {
        for name in ["dead_oob", "dead_oob_inner", "tabled_oob"] {
            let r = mc.call(name, &[x]);
            assert!(matches!(r, Err(Stop::Trap)), "{name}({x}): {r:?}");
        }
        assert_eq!(mc.call("dead_in_bounds", &[x]), Ok(Some(7)), "{x}");
        let r = mc.call("guarded_oob", &[x]);
        match x {
            0 => assert_eq!(r, Ok(Some(0)), "guarded_oob(0)"),
            _ => assert!(matches!(r, Err(Stop::Trap)), "guarded_oob({x}): {r:?}"),
        }
    }
    drop(mc);
    assembles(&p, "literal-indices");
}

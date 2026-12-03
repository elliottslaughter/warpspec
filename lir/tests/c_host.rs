//! The C dialect's host builds: every checked-in model lowered to C compiles warning-free as a
//! shared library under `-std=c99 -Wall -Wextra -Werror -pedantic` with every C compiler at
//! hand, and searched by tests/host/c_bfs.h through the `ws_*` entry points it reaches TLC's
//! counts, and on every model small enough to search quickly the CUDA host build's exact
//! result. Each search also checks `ws_traced_successors` against the kept successors, and
//! the liveness atoms of the `live_*` models, built under UBSan and ASan, give the
//! interpreter's bits and codes on every state and step the search reaches
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use warpspec_lir::interp::{Interp, Value};
use warpspec_lir::ir::{Int, Liveness};
// the models here are searched for TLC's counts and built for their code, never for a verdict,
// so the ones that check pruned states lower too, leaving those checks out
use warpspec_lir::{Dialect, ModelMeta, lower, lower_model, lower_model_skipping_pruned_checks};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn host_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host")
}

fn model(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("model/gen/{name}.rs"))).expect("read the model")
}

fn names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root().join("model/gen"))
        .expect("model/gen")
        .filter_map(|e| Some(e.ok()?.path().file_stem()?.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    assert!(names.len() >= 38, "{names:?}");
    names
}

/// The C compilers to hold the output to: `CC` when set, else each of cc, gcc, clang and
/// `zig cc` that runs
fn compilers() -> Vec<Vec<String>> {
    if let Ok(cc) = std::env::var("CC") {
        return vec![cc.split_whitespace().map(String::from).collect()];
    }
    let runs = |c: &[&str]| {
        Command::new(c[0])
            .args(&c[1..])
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    };
    let all: Vec<Vec<String>> = [&["cc"][..], &["gcc"], &["clang"], &["zig", "cc"]]
        .into_iter()
        .filter(|c| runs(c))
        .map(|c| c.iter().map(|s| s.to_string()).collect())
        .collect();
    assert!(!all.is_empty(), "no C compiler (set CC)");
    all
}

/// A scratch directory under the test target dir, one per call so parallel builds never share
/// a file
fn scratch(tag: &str) -> PathBuf {
    static BUILDS: AtomicUsize = AtomicUsize::new(0);
    let n = BUILDS.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("c-host/{tag}-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch dir");
    dir
}

/// Builds `src` with `cc` and `flags`, giving the compiler's complaint on failure
fn build(cc: &[String], src: &Path, out: &Path, flags: &[&str]) -> Result<(), String> {
    let o = Command::new(&cc[0])
        .args(&cc[1..])
        .args(flags)
        .arg("-o")
        .arg(out)
        .arg(src)
        .output()
        .map_err(|e| format!("run {cc:?}: {e}"))?;
    if !o.status.success() {
        let err = String::from_utf8_lossy(&o.stderr);
        let head: String = err.lines().take(40).collect::<Vec<_>>().join("\n");
        return Err(format!(
            "{cc:?} {flags:?} refused {}:\n{head}",
            src.display()
        ));
    }
    Ok(())
}

const STRICT: [&str; 7] = [
    "-std=c99",
    "-Wall",
    "-Wextra",
    "-Werror",
    "-pedantic",
    "-O2",
    "-fPIC",
];

/// Init's states and the BFS, after the model
fn driver(meta: &ModelMeta) -> String {
    let words = meta.words as u64;
    let mut init: Vec<String> = meta.init.iter().map(|w| format!("{w}ull")).collect();
    // C has no empty array
    if init.is_empty() {
        init.push("0ull".into());
    }
    format!(
        "#define WS_NINIT {n}ull\n#define WS_INIT_GENERATED {gen}ull\n\
         static const uint64_t ws_init_words[] = {{{init}}};\n#define WS_CHECK_TRACE\n#include \"{bfs}\"\n",
        n = meta.init.len() as u64 / words,
        gen = meta.init_generated,
        init = init.join(", "),
        bfs = host_dir().join("c_bfs.h").display(),
    )
}

/// The search of model/gen/`name` lowered to C, built strictly with the first compiler
fn c_search(name: &str) -> Result<String, String> {
    let low = lower_model_skipping_pruned_checks(&model(name), name, Dialect::C)
        .map_err(|b| format!("{name}: {b}"))?;
    let dir = scratch(name);
    let (src, exe) = (dir.join(format!("{name}.c")), dir.join(name));
    std::fs::write(&src, format!("{}\n{}", low.code, driver(&low.meta))).unwrap();
    build(&compilers()[0], &src, &exe, &STRICT)?;
    let out = Command::new(&exe).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "{name}: the C build exited with {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The CUDA host build's search, as tests/cuda_host.rs builds it
fn cuda_search(name: &str) -> Result<String, String> {
    let low = lower_model_skipping_pruned_checks(&model(name), name, Dialect::Cuda)
        .map_err(|b| format!("{name}: {b}"))?;
    let words = low.meta.words as u64;
    let mut init: Vec<String> = low.meta.init.iter().map(|w| format!("{w}ull")).collect();
    if init.is_empty() {
        init.push("0ull".into());
    }
    let tu = format!(
        "#define WS_HOST\n#define WS_W {words}\n#include \"{prelude}\"\n{code}\n\
         #define WS_NINIT {n}ull\n#define WS_INIT_GENERATED {gen}ull\n\
         static const unsigned long long ws_init_words[] = {{{init}}};\n#include \"{bfs}\"\n",
        prelude = root().join("cuda/cu/prelude.cuh").display(),
        code = low.code,
        n = low.meta.init.len() as u64 / words,
        gen = low.meta.init_generated,
        init = init.join(", "),
        bfs = host_dir().join("bfs.h").display(),
    );
    let dir = scratch(&format!("{name}-cuda"));
    let (src, exe) = (dir.join(format!("{name}.cpp")), dir.join(name));
    std::fs::write(&src, tu).unwrap();
    let cxx = std::env::var("CXX").unwrap_or_else(|_| "c++".into());
    build(&[cxx], &src, &exe, &["-std=c++17", "-O1", "-w"])?;
    let out = Command::new(&exe).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "{name}: the CUDA host build exited with {}",
            out.status
        ));
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn line(distinct: u64, generated: u64, depth: u64) -> String {
    format!(
        "{{\"distinct\":{distinct},\"generated\":{generated},\"depth\":{depth},\"stop\":\"none\",\"code\":0}}"
    )
}

/// Runs `job` on every name across the host's cores, giving each failure
fn each(names: &[String], job: impl Fn(&str) -> Result<(), String> + Sync) -> Vec<String> {
    let next = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Err(e) = job(name) {
                        failed.lock().unwrap().push(e);
                    }
                }
            });
        }
    });
    failed.into_inner().unwrap()
}

#[test]
fn every_model_compiles_as_strict_c99() {
    let names = names();
    let ccs = compilers();
    let failed = each(&names, |name| {
        let low = lower_model_skipping_pruned_checks(&model(name), name, Dialect::C)
            .map_err(|b| format!("{name}: {b}"))?;
        assert!(
            low.code
                .contains("static WS_UNUSED void ws_traced_successors(")
        );
        let dir = scratch(&format!("{name}-lib"));
        let src = dir.join(format!("{name}.c"));
        std::fs::write(&src, &low.code).unwrap();
        for cc in &ccs {
            let mut flags = STRICT.to_vec();
            flags.push("-shared");
            build(cc, &src, &dir.join(format!("lib{name}.so")), &flags)?;
        }
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn c_searches_to_tlc_counts() {
    // TLC's distinct/generated/depth, as tests/cuda_host.rs, cranelift/tests/models.rs and
    // xtask's gen-gpu-bfs tables (xtask/src/gpu_run.rs) give them
    let models: Vec<String> = [
        "ewd998_n3",
        "kvs_small",
        "lm_c8",
        "voting",
        "pc_a4",
        "ewd998big_n2",
    ]
    .map(String::from)
    .to_vec();
    let want = |name: &str| match name {
        "ewd998_n3" => line(1_520_618, 11_238_019, 59),
        "kvs_small" => line(3_409_605, 56_349_379, 23),
        "lm_c8" => line(2_763_329, 10_216_216, 72),
        "voting" => line(77, 451, 11),
        "pc_a4" => line(21_180_165, 299_056_063, 34),
        _ => line(16_354, 83_308, 35),
    };
    let failed = each(&models, |name| {
        let got = c_search(name)?;
        (got == want(name))
            .then_some(())
            .ok_or_else(|| format!("{name}: C {got}, TLC {}", want(name)))
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// Checked-in models whose search takes more than a few seconds, which
/// `c_searches_to_tlc_counts` covers where TLC's counts are known
const TOO_LARGE: [&str; 16] = [
    "ewd998_n3",
    "ewd998_n4",
    "ewd998big_n4",
    "ewd998p5_n4",
    "kvs_large",
    "kvs_medium",
    "kvs_medium_nosym",
    "kvs_small",
    "lm_c7",
    "lm_c8",
    "lm_c9",
    "lm_c10",
    "lm_n4c4",
    "lm_n4c5",
    "pc_a4",
    "pc_r3",
];

#[test]
fn c_and_cuda_host_builds_agree() {
    let names: Vec<String> = names()
        .into_iter()
        .filter(|n| !TOO_LARGE.contains(&n.as_str()))
        .collect();
    let compared = AtomicUsize::new(0);
    let failed = each(&names, |name| {
        // a model the CUDA dialect refuses, or with no initial state to search from (the
        // harness's loop over none fails -Wtype-limits), has nothing to compare
        match lower_model_skipping_pruned_checks(&model(name), name, Dialect::Cuda) {
            Ok(low) if !low.meta.init.is_empty() => {}
            _ => return Ok(()),
        }
        let (c, cuda) = (c_search(name)?, cuda_search(name)?);
        if c != cuda {
            return Err(format!("{name}: C {c}, CUDA {cuda}"));
        }
        compared.fetch_add(1, Ordering::Relaxed);
        Ok(())
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(compared.into_inner() >= 20);
}

/// A model with the entry points and none of the slot functions
const BARE: &str = r#"
pub const W: usize = 1;
pub const CHECK_DEADLOCK: bool = true;
pub const INIT_GENERATED: u64 = 0;
pub const INV_EVAL_ERROR: u32 = 1 << 30;
pub const INV_OVERFLOW: u32 = 1 << 29;
pub type State = [u64; W];

pub trait Sink {
    fn generated(&mut self);
    fn emit(&mut self, s: &State);
    fn overflow(&mut self);
}

pub fn successors<S: Sink>(s: &State, sink: &mut S) -> u32 {
    0
}

pub fn invariants_hold(s: &State) -> u32 {
    0
}

pub fn fingerprint(s: &State) -> u64 {
    s[0]
}
"#;

#[test]
fn lower_model_refuses_a_model_without_slot_functions() {
    let err = lower_model(BARE, "bare", Dialect::C).expect_err("no enabled or build");
    assert!(err.reason.contains("the model has no enabled"), "{err}");
    // emit still writes the entry points, without the traced successors
    let m = warpspec_lir::lower(BARE).expect("lowers");
    let code = warpspec_lir::emit(&m, Dialect::C).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        code.contains("static WS_UNUSED uint32_t ws_successors(const uint64_t *s, ws_sink *sink)")
    );
    assert!(code.contains("static const bool ws_check_deadlock WS_UNUSED = true;"));
    assert!(code.contains("#define WS_WORDS 1"));
    assert!(!code.contains("ws_traced_successors"));
    assert_eq!(Dialect::C.backend(), "C");
    assert_eq!(Dialect::C.max_int_bits(), 128);
}

/// `n` words read from hex fields
fn words(fields: &mut dyn Iterator<Item = &str>, n: u64) -> Vec<u64> {
    (0..n)
        .map(|_| u64::from_str_radix(fields.next().expect("a word"), 16).expect("hex"))
        .collect()
}

fn u64s(ws: &[u64]) -> Value {
    Value::Array(
        ws.iter()
            .map(|&w| Value::int(Int::U64, i128::from(w)))
            .collect(),
    )
}

fn from_u64s(v: &Value) -> Vec<u64> {
    match v {
        Value::Array(xs) => xs
            .iter()
            .map(|x| x.bits().expect("a word") as u64)
            .collect(),
        v => panic!("not words: {v:?}"),
    }
}

/// The C build of `name`'s liveness atoms under UBSan and ASan, on every state and step its
/// search reaches, against the interpreter on the same IR; the lines compared
fn live_atoms_agree(name: &str) -> Result<usize, String> {
    let src = model(name);
    let low = lower_model_skipping_pruned_checks(&src, name, Dialect::C)
        .map_err(|b| format!("{name}: {b}"))?;
    let mut module = lower(&src).map_err(|b| format!("{name}: {b}"))?;
    let Liveness::Lowered(live) = std::mem::take(&mut module.live) else {
        return Err(format!("{name}: no lowered liveness atoms"));
    };
    let (sw, ew, words_n) = (live.state_words(), live.step_words(), module.meta.words);
    module.funcs.extend(live.funcs);
    let it = Interp::new(&module).map_err(|e| format!("{name}: {e:?}"))?;

    let dir = scratch(&format!("{name}-live"));
    let (c, exe) = (dir.join(format!("{name}.c")), dir.join(name));
    std::fs::write(
        &c,
        format!("{}\n#define WS_LIVE_DUMP\n{}", low.code, driver(&low.meta)),
    )
    .unwrap();
    build(
        &compilers()[0],
        &c,
        &exe,
        &[
            "-std=c99",
            "-O1",
            "-g",
            "-fsanitize=undefined,address",
            "-fno-sanitize-recover=all",
            "-fno-omit-frame-pointer",
        ],
    )?;
    // the driver keeps its buffers to the end, which LeakSanitizer would call leaks
    let out = Command::new(&exe)
        .env("ASAN_OPTIONS", "detect_leaks=0")
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "{name}: the sanitized C build exited with {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut n = 0;
    for line in text.lines().filter(|l| l.starts_with(['S', 'E'])) {
        let mut f = line.split(' ');
        let kind = f.next().expect("a kind");
        let flag = f.next().expect("a flag") == "1";
        let (func, mut args, out_words) = if kind == "S" {
            let s = words(&mut f, words_n);
            let args = vec![u64s(&s), Value::Bool(flag), u64s(&vec![0; sw as usize])];
            ("live_state", args, sw)
        } else {
            let s = words(&mut f, words_n);
            let t = words(&mut f, words_n);
            let args = vec![
                u64s(&s),
                u64s(&t),
                Value::Bool(flag),
                u64s(&vec![0; ew as usize]),
            ];
            ("live_step", args, ew)
        };
        let code = u32::from_str_radix(f.next().expect("a code"), 16).expect("hex");
        let bits = words(&mut f, out_words);
        let want_code = it
            .call(func, &mut args, None)
            .map_err(|e| format!("{name}: {line}: the interpreter: {e:?}"))?;
        let want = (
            want_code.bits().map(|b| b as u32),
            from_u64s(args.last().expect("out")),
        );
        if want != (Some(code), bits.clone()) {
            return Err(format!(
                "{name}: {line}: C {code:x} {bits:x?}, interpreter {want:x?}"
            ));
        }
        n += 1;
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(n)
}

#[test]
fn c_liveness_atoms_match_the_interpreter_under_sanitizers() {
    // live_aba_asyn_byz reaches 5,843,977 states, whose every state and step the debug
    // interpreter would replay for hours; the GPU suite gates it against TLC's counts
    let names: Vec<String> = names()
        .into_iter()
        .filter(|n| n.starts_with("live_") && n != "live_aba_asyn_byz")
        .collect();
    assert!(names.len() >= 8, "{names:?}");
    let compared = AtomicUsize::new(0);
    let failed = each(&names, |name| {
        compared.fetch_add(live_atoms_agree(name)?, Ordering::Relaxed);
        Ok(())
    });
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    let compared = compared.into_inner();
    assert!(compared > 100, "{compared} lines compared");
}

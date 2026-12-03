//! The CUDA dialect's host oracle: the CUDA C++ NVRTC compiles (cuda/src/lib.rs `source()`:
//! `#define WS_W`, cuda/cu/prelude.cuh and the model), with `#define WS_HOST` first and the
//! host BFS of tests/host/bfs.h in place of cuda/cu/bfs.cuh, built with the host's C++
//! compiler and searched on the CPU. It must reach TLC's counts, and on every checked-in
//! model small enough to search quickly, the MSL host build's exact result
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use warpspec_lir::{Dialect, ModelMeta, lower_model, lower_model_skipping_pruned_checks};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn host_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host")
}

fn model(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("model/gen/{name}.rs"))).expect("read the model")
}

/// Init's states and the host BFS, after the model
fn driver(meta: &ModelMeta) -> String {
    let words = meta.words as u64;
    let mut init: Vec<String> = meta.init.iter().map(|w| format!("{w}ull")).collect();
    // C++ has no empty array
    if init.is_empty() {
        init.push("0ull".into());
    }
    format!(
        "#define WS_NINIT {n}ull\n#define WS_INIT_GENERATED {gen}ull\n\
         static const unsigned long long ws_init_words[] = {{{init}}};\n#include \"{bfs}\"\n",
        n = meta.init.len() as u64 / words,
        gen = meta.init_generated,
        init = init.join(", "),
        bfs = host_dir().join("bfs.h").display(),
    )
}

/// The CUDA translation unit: NVRTC's source for the model, built for the host
fn cuda_tu(code: &str, meta: &ModelMeta) -> String {
    format!(
        "#define WS_HOST\n#define WS_W {words}\n#include \"{prelude}\"\n{code}\n{driver}",
        words = meta.words,
        prelude = root().join("cuda/cu/prelude.cuh").display(),
        driver = driver(meta),
    )
}

/// The CUDA translation unit of cuda/cu/sim.cuh's walks over model/gen/`name`, built for the
/// host, which walks `traces` behaviors of at most `depth` steps from `seed`
fn sim_tu(name: &str, traces: u64, depth: u64, seed: u64) -> (String, ModelMeta) {
    // the walks are compared with the CPU's, never judged, so a model that checks pruned states
    // lowers too, leaving those checks out
    let low = lower_model_skipping_pruned_checks(&model(name), name, Dialect::Cuda)
        .unwrap_or_else(|b| panic!("{name}: {b}"));
    let meta = low.meta;
    let words = meta.words as u64;
    let init: Vec<String> = meta.init.iter().map(|w| format!("{w}ull")).collect();
    let tu = format!(
        "#define WS_HOST\n#define WS_W {words}\n#include \"{prelude}\"\n{code}\n#include \"{sim}\"\n\
         #define WS_NINIT {n}ull\n#define WS_SIM_TRACES {traces}ull\n#define WS_SIM_DEPTH {depth}ull\n\
         #define WS_SIM_SEED {seed}ull\n#define WS_SIM_DEADLOCK {deadlock}\n\
         static const unsigned long long ws_init_words[] = {{{init}}};\n#include \"{driver}\"\n",
        prelude = root().join("cuda/cu/prelude.cuh").display(),
        code = low.code,
        sim = root().join("cuda/cu/sim.cuh").display(),
        n = meta.init.len() as u64 / words,
        deadlock = meta.check_deadlock,
        init = init.join(", "),
        driver = host_dir().join("sim.h").display(),
    );
    (tu, meta)
}

/// The MSL translation unit, as tests/lower.rs builds it: metal/msl/prelude.metal behind the
/// MSL shim
fn msl_tu(code: &str, meta: &ModelMeta) -> String {
    let prelude: String = std::fs::read_to_string(root().join("metal/msl/prelude.metal"))
        .expect("the MSL prelude")
        .lines()
        .filter(|l| !l.starts_with("#include <metal_stdlib>") && !l.starts_with("using namespace"))
        .map(|l| format!("{l}\n"))
        .collect();
    format!(
        "#include <cstdio>\n#include \"{shim}\"\n#define WS_W {words}\n{prelude}\n{code}\n{driver}",
        shim = host_dir().join("msl_shim.h").display(),
        words = meta.words,
        driver = driver(meta),
    )
}

/// Builds `tu` as `tag` with `c++ -std=c++17 -O1` (or `CXX`), runs it and gives its JSON line
fn build_run(tag: &str, tu: &str, flags: &[&str]) -> Result<String, String> {
    // tests build the same model at once, and a build being written cannot be run
    static BUILDS: AtomicUsize = AtomicUsize::new(0);
    let n = BUILDS.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cuda-host");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (src, exe) = (
        dir.join(format!("{tag}-{n}.cpp")),
        dir.join(format!("{tag}-{n}")),
    );
    std::fs::write(&src, tu).map_err(|e| e.to_string())?;
    let cxx = std::env::var("CXX").unwrap_or_else(|_| "c++".into());
    let out = Command::new(&cxx)
        .args(["-std=c++17", "-O1", "-w"])
        .args(flags)
        .arg("-o")
        .arg(&exe)
        .arg(&src)
        .output()
        .map_err(|e| format!("run {cxx} (set CXX to a C++17 compiler): {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{tag}: {cxx} failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let out = Command::new(&exe).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("{tag}: the host build exited with {}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// The CUDA host build's search of model/gen/`name`, which counts only the states it keeps, so
/// a model's checks on pruned states may be left out
fn cuda_search(name: &str) -> Result<String, String> {
    let low = lower_model_skipping_pruned_checks(&model(name), name, Dialect::Cuda)
        .map_err(|b| format!("{name}: {b}"))?;
    build_run(&format!("{name}.cuda"), &cuda_tu(&low.code, &low.meta), &[])
}

/// The MSL host build's search of model/gen/`name`
fn msl_search(name: &str) -> Result<String, String> {
    let low = lower_model_skipping_pruned_checks(&model(name), name, Dialect::Msl)
        .map_err(|b| format!("{name}: {b}"))?;
    // MSL's char is signed, which AArch64 Linux's C++ char is not
    build_run(
        &format!("{name}.msl"),
        &msl_tu(&low.code, &low.meta),
        &["-fsigned-char"],
    )
}

fn line(distinct: u64, generated: u64, depth: u64, stop: &str, code: u64) -> String {
    format!(
        "{{\"distinct\":{distinct},\"generated\":{generated},\"depth\":{depth},\"stop\":\"{stop}\",\"code\":{code}}}"
    )
}

#[test]
fn cuda_searches_to_tlc_counts_on_the_host() {
    // TLC's distinct/generated/depth: results/tlc/ewd998-n3-w8.log, ewd998big-n2-w8.log, the
    // tlaplus/Examples manifest's MCLamportMutex.cfg and PaxosCommit.cfg, and xtask's
    // gen-gpu-bfs table (xtask/src/gpu_run.rs) for lm_n4c3
    for (name, (d, g, depth)) in [
        ("ewd998big_n2", (16354, 83308, 35)),
        ("lm_c6", (724274, 2729079, 61)),
        ("lm_n4c3", (955798, 7302151, 33)),
        ("pc_r2", (1321761, 16959159, 28)),
        ("ewd998_n3", (1520618, 11238019, 59)),
    ] {
        let got = cuda_search(name).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(got, line(d, g, depth, "none", 0), "{name}");
    }
}

#[test]
fn cuda_stops_where_tlc_does_on_the_host() {
    // TraceDeadlock.cfg is a deadlock failure and TraceValues.cfg a violation of Inv in
    // specs/regress/manifest.json, which records no counts for either; the deadlock's counts
    // are the MSL host build's
    assert_eq!(
        cuda_search("trace_deadlock").unwrap(),
        line(7, 8, 3, "deadlock", 0)
    );
    let low = lower_model(&model("trace_values"), "trace_values", Dialect::Cuda).unwrap();
    // invariants_hold numbers the cfg's invariants from 1
    let code = 1 + low
        .meta
        .invariant_names
        .iter()
        .position(|n| n == "Inv")
        .unwrap();
    let got = cuda_search("trace_values").unwrap();
    assert!(
        got.ends_with(&format!("\"stop\":\"invariant\",\"code\":{code}}}")),
        "{got}"
    );
}

/// cuda/cu/sim.cuh walks the behaviors the CPU walks from a seed: the counts are
/// host/src/simulate.rs `seeded_counts_are_fixed`'s and metal/tests/sim.rs's, built with the
/// undefined behavior and address sanitizers
#[test]
fn cuda_simulates_the_cpu_s_behaviors_on_the_host() {
    let sanitize = ["-fsanitize=undefined,address", "-fno-sanitize-recover=all"];
    let run = |name: &str, traces, depth, seed| {
        let (tu, meta) = sim_tu(name, traces, depth, seed);
        let out =
            build_run(&format!("{name}.sim"), &tu, &sanitize).unwrap_or_else(|e| panic!("{e}"));
        let v: serde_json::Value =
            serde_json::from_str(&out).unwrap_or_else(|e| panic!("{out}: {e}"));
        (v, meta)
    };
    let (v, meta) = run("trace_diehard", 2000, 30, 7);
    assert_eq!(v["failing"], 141, "{v}");
    assert_eq!(v["completed"], 141, "{v}");
    // an invariant failed; the trace has the walk's states and the failing successor
    assert_eq!(v["err"], 1, "{v}");
    assert_eq!(v["failing_steps"].as_u64().unwrap() + 2, 27, "{v}");
    assert_eq!(
        v["generated"].as_u64().unwrap() + meta.init_generated,
        25537,
        "{v}"
    );

    let (v, meta) = run("ewd998_n3", 500, 100, 1);
    assert_eq!(v["failing"], serde_json::Value::Null, "{v}");
    assert_eq!(
        (
            v["completed"].as_u64(),
            v["steps"].as_u64(),
            v["max_depth"].as_u64()
        ),
        (Some(500), Some(25097), Some(100)),
        "{v}"
    );
    assert_eq!(
        v["generated"].as_u64().unwrap() + meta.init_generated,
        156050,
        "{v}"
    );

    // a deadlock (16) and an overflow computing a successor (4)
    assert_eq!(run("trace_deadlock", 50, 100, 1).0["err"], 16);
    assert_eq!(run("trace_overflow", 50, 100, 3).0["err"], 4);
    let (v, _) = run("trace_initinv", 10, 10, 1);
    assert!(v["init_failure"].is_u64(), "{v}");
}

/// Checked-in models whose search takes more than about two seconds on the host (most for
/// minutes, from millions to over a billion states); the test above covers the CUDA build of
/// ewd998_n3, and these are left out of the differential test to keep it quick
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
fn cuda_and_msl_host_builds_agree() {
    let mut names: Vec<String> = std::fs::read_dir(root().join("model/gen"))
        .expect("model/gen")
        .filter_map(|e| Some(e.ok()?.path().file_stem()?.to_string_lossy().into_owned()))
        .filter(|n| !TOO_LARGE.contains(&n.as_str()))
        .collect();
    names.sort();
    assert!(names.len() >= 20, "{names:?}");

    let next = AtomicUsize::new(0);
    let failed = Mutex::new(Vec::new());
    let compared = AtomicUsize::new(0);
    let jobs = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    // a model the CUDA dialect refuses has nothing to compare
                    if lower_model_skipping_pruned_checks(&model(name), name, Dialect::Cuda)
                        .is_err()
                    {
                        continue;
                    }
                    let res = match (cuda_search(name), msl_search(name)) {
                        (Ok(c), Ok(m)) if c == m => Ok(()),
                        (Ok(c), Ok(m)) => Err(format!("{name}: CUDA {c}, MSL {m}")),
                        (Err(e), _) | (_, Err(e)) => Err(e),
                    };
                    match res {
                        Ok(()) => {
                            compared.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(e) => failed.lock().unwrap().push(e),
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(compared.into_inner() >= 20);
}

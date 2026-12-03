//! `warpspec check` end to end: the generator, the cached runner build and the search on the
//! CPU, and on macOS the Metal backend, compared against TLC's counts and exit codes

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;
use std::time::Instant;

use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("cli/ sits in the repository root")
        .to_path_buf()
}

/// The workspace's target directory, where the tests keep their generator build and cache
fn target() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo().join("target"))
}

/// A release `tla-gpu-gen` built from this checkout, in a target directory of its own so the
/// nested cargo never waits on the one running the tests
fn generator() -> &'static Path {
    static GEN: OnceLock<PathBuf> = OnceLock::new();
    GEN.get_or_init(|| {
        let dir = target().join("cli-test-gen");
        let status = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
            .args([
                "build",
                "--release",
                "--quiet",
                "-p",
                "tla-gpu-gen",
                "--manifest-path",
            ])
            .arg(repo().join("Cargo.toml"))
            .env("CARGO_TARGET_DIR", &dir)
            .env("CARGO_BUILD_BUILD_DIR", &dir)
            .status()
            .expect("run cargo build for tla-gpu-gen");
        assert!(status.success(), "building tla-gpu-gen failed");
        dir.join("release/tla-gpu-gen")
    })
}

/// The cache every test shares, so the runner's dependencies compile once per checkout
fn cache_dir() -> PathBuf {
    target().join("cli-test-cache")
}

fn warpspec(args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_warpspec"));
    cmd.args(args)
        .arg("--cache-dir")
        .arg(cache_dir())
        .env("WARPSPEC_GEN", generator())
        .env_remove("WARPSPEC_CACHE_DIR")
        .current_dir(repo());
    cmd
}

fn run(args: &[&str]) -> Output {
    warpspec(args).output().expect("run warpspec")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn json(o: &Output) -> Value {
    serde_json::from_str(stdout(o).trim()).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON object ({e}): {}\nstderr: {}",
            stdout(o),
            String::from_utf8_lossy(&o.stderr)
        )
    })
}

/// distinct, generated and depth from a JSON report
fn counts(v: &Value) -> (u64, u64, u64) {
    let s = &v["stats"];
    (
        s["distinct"].as_u64().expect("distinct"),
        s["generated"].as_u64().expect("generated"),
        s["depth"].as_u64().expect("depth"),
    )
}

#[test]
fn ewd998_n3_matches_tlc_in_human_and_json_output() {
    // CommunityModules is bundled into tla-gpu-gen, so EWD998 checks with no --lib
    let args = [
        "check",
        "specs/ewd998/EWD998.tla",
        "specs/ewd998/EWD998_N3_safety.cfg",
        "--cpu",
        "--threads",
        "8",
    ];
    let human = run(&args);
    let text = stdout(&human);
    assert_eq!(human.status.code(), Some(0), "{text}");
    assert!(
        text.contains("Model checking completed. No error has been found."),
        "{text}"
    );
    assert!(
        text.contains(
            "11238019 states generated, 1520618 distinct states found, 0 states left on queue."
        ),
        "{text}"
    );
    assert!(
        text.contains("The depth of the complete state graph search is 59."),
        "{text}"
    );
    assert!(text.contains("on the CPU (8 threads)"), "{text}");

    let out = run(&[&args[..], &["--json"]].concat());
    assert_eq!(out.status.code(), Some(0));
    let v = json(&out);
    assert_eq!(v["result"], "ok");
    assert_eq!(v["exit_code"], 0);
    assert_eq!(v["backend"], "cpu");
    assert_eq!(v["threads"], 8);
    assert_eq!(counts(&v), (1_520_618, 11_238_019, 59));
    // the human run just compiled this model
    assert_eq!(v["cache"]["hit"], true);
    assert!(v["violation"].is_null() && v["error"].is_null());
}

#[test]
fn spill_to_files_keeps_tlc_counts() {
    // a compact set of 1,024 buckets holds about 8,000 states, so EWD998 N = 3 flushes it
    // into runs many times, and 64 KiB of host memory sends most runs and chunks to files
    let dir = target().join("spill-cli");
    std::fs::create_dir_all(&dir).expect("spill dir");
    let out = run(&[
        "check",
        "specs/ewd998/EWD998.tla",
        "specs/ewd998/EWD998_N3_safety.cfg",
        "--cpu",
        "--threads",
        "8",
        "--compact",
        "1024",
        "--slots",
        "2^16",
        "--spill",
        dir.to_str().expect("utf-8"),
        "--spill-ram",
        "64K",
        "--json",
    ]);
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(counts(&v), (1_520_618, 11_238_019, 59));
    let spill = &v["runner"]["extra"]["spill"];
    assert!(spill["flushes"].as_u64().expect("flushes") > 100, "{v}");
    assert!(spill["file_runs"].as_u64().expect("file runs") > 0, "{v}");
    assert_eq!(std::fs::read_dir(&dir).expect("spill dir").count(), 0);

    let usage = run(&[
        "check",
        "specs/ewd998/EWD998.tla",
        "--cpu",
        "--spill",
        dir.to_str().expect("utf-8"),
    ]);
    assert_eq!(usage.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&usage.stderr).contains("--compact"),
        "{usage:?}"
    );
}

#[test]
fn lamport_mutex_finds_its_cfg_and_matches_tlc() {
    let out = run(&[
        "check",
        "specs/lamport_mutex/MCLamportMutex.tla",
        "--cpu",
        "--json",
    ]);
    let v = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert!(
        v["cfg"]
            .as_str()
            .expect("cfg")
            .ends_with("specs/lamport_mutex/MCLamportMutex.cfg"),
        "{v}"
    );
    assert_eq!(counts(&v), (724_274, 2_729_079, 61));
}

#[test]
fn invariant_violation_exits_12_and_names_the_invariant() {
    let json_run = run(&["check", "cli/tests/specs/Jugs.tla", "--cpu", "--json"]);
    assert_eq!(json_run.status.code(), Some(12));
    let v = json(&json_run);
    assert_eq!(v["result"], "violation");
    assert_eq!(v["exit_code"], 12);
    assert_eq!(v["violation"]["property"], "NotSolved");
    assert!(v["stats"].is_null());

    let human = run(&["check", "cli/tests/specs/Jugs.tla", "--cpu"]);
    assert_eq!(human.status.code(), Some(12));
    assert!(
        stdout(&human).contains("Error: Invariant NotSolved is violated."),
        "{}",
        stdout(&human)
    );
}

#[test]
fn deadlock_exits_11() {
    let out = run(&["check", "cli/tests/specs/Countdown.tla", "--cpu", "--json"]);
    assert_eq!(out.status.code(), Some(11));
    assert_eq!(json(&out)["result"], "deadlock");

    let human = run(&["check", "cli/tests/specs/Countdown.tla", "--cpu"]);
    assert_eq!(human.status.code(), Some(11));
    assert!(stdout(&human).contains("Error: Deadlock reached."));
}

#[test]
fn false_assumption_exits_10() {
    let out = run(&[
        "check",
        "specs/regress/ParamAssume.tla",
        "specs/regress/ParamAssumeFalse.cfg",
        "--cpu",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(10));
    let v = json(&out);
    assert_eq!(v["result"], "error");
    assert_eq!(v["error"]["kind"], "assumption");
    assert_eq!(v["error"]["message"], "Error: ASSUME 1 is false.");
}

#[test]
fn unsupported_construct_exits_1_with_the_generators_reason() {
    let out = run(&[
        "check",
        "cli/tests/specs/Countdown.tla",
        "cli/tests/specs/CountdownView.cfg",
        "--cpu",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let v = json(&out);
    assert_eq!(v["result"], "stopped");
    assert_eq!(v["error"]["kind"], "generation");
    assert_eq!(v["error"]["message"], "VIEW is not supported");
}

#[test]
fn missing_gpu_gives_a_setup_hint() {
    let out = warpspec(&["check", "cli/tests/specs/Jugs.tla", "--gpu", "--json"])
        .env("WARPSPEC_NO_GPU", "1")
        .output()
        .expect("run warpspec");
    assert_eq!(out.status.code(), Some(1));
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "gpu_unavailable");
    // a Metal build's GPU needs nothing to install, so its hint is the CPU
    let hint = if cfg!(all(target_os = "macos", feature = "metal")) {
        "pass --cpu"
    } else {
        "cargo xtask build install-oxide"
    };
    assert!(
        v["error"]["hint"].as_str().expect("hint").contains(hint),
        "{v}"
    );
}

/// The Metal backend: the model lowered to MSL and searched in-process, with no runner build
#[cfg(all(target_os = "macos", feature = "metal"))]
mod metal {
    use super::*;

    #[test]
    fn ewd998_n3_matches_tlc_on_metal() {
        let out = run(&[
            "check",
            "specs/ewd998/EWD998.tla",
            "specs/ewd998/EWD998_N3_safety.cfg",
            "--gpu",
            "--json",
        ]);
        assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
        let v = json(&out);
        assert_eq!(v["backend"], "metal");
        assert!(
            v["device"].as_str().expect("device").ends_with("(Metal)"),
            "{v}"
        );
        assert_eq!(counts(&v), (1_520_618, 11_238_019, 59));
        // no runner was built or cached
        assert!(v["cache"].is_null(), "{v}");
    }

    #[test]
    fn symmetry_on_metal_keeps_the_orbit_member_init_lists_first() {
        // which member of an orbit is expanded sets the generated count, and parallel seeding
        // raced for it, so one run in a few could pass by luck
        for _ in 0..8 {
            let out = run(&["check", "specs/regress/SymSeedOrder.tla", "--gpu", "--json"]);
            assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
            let v = json(&out);
            assert_eq!(v["backend"], "metal");
            assert_eq!(counts(&v), (64, 192, 1), "{v}");
        }
    }

    #[test]
    fn violation_on_metal_names_the_invariant_with_the_cpu_trace() {
        let out = run(&["check", "cli/tests/specs/Jugs.tla", "--gpu", "--json"]);
        assert_eq!(out.status.code(), Some(12), "{}", stdout(&out));
        let v = json(&out);
        assert_eq!(v["backend"], "metal");
        assert_eq!(v["violation"]["property"], "NotSolved");
        let steps = v["trace"].as_array().expect("trace array");
        assert_eq!(steps.len(), 7, "{v}");
        assert_eq!(steps[6]["vars"]["big"], 4, "{v}");
        assert!(
            v["notes"].as_array().expect("notes").iter().any(|n| n
                .as_str()
                .is_some_and(|n| n.contains("reconstructed its trace"))),
            "{v}"
        );

        let bare = run(&[
            "check",
            "cli/tests/specs/Jugs.tla",
            "--gpu",
            "--json",
            "--no-trace",
        ]);
        assert_eq!(bare.status.code(), Some(12));
        let v = json(&bare);
        assert_eq!(v["violation"]["property"], "NotSolved");
        assert!(v["trace"].is_null(), "{v}");
    }

    #[test]
    fn deadlock_on_metal_exits_11() {
        let out = run(&[
            "check",
            "cli/tests/specs/Countdown.tla",
            "--gpu",
            "--json",
            "--no-trace",
        ]);
        assert_eq!(out.status.code(), Some(11), "{}", stdout(&out));
        let v = json(&out);
        assert_eq!(v["result"], "deadlock");
        assert_eq!(v["backend"], "metal");
    }

    #[test]
    fn liveness_goes_to_the_cpu_unless_gpu_is_required() {
        let auto = run(&[
            "check",
            "specs/regress/LiveCounter.tla",
            "specs/regress/LiveCounterUnfair.cfg",
            "--json",
        ]);
        assert_eq!(auto.status.code(), Some(13), "{}", stdout(&auto));
        assert_eq!(json(&auto)["backend"], "cpu");

        let gpu = run(&[
            "check",
            "specs/regress/LiveCounter.tla",
            "specs/regress/LiveCounterUnfair.cfg",
            "--gpu",
            "--json",
        ]);
        assert_eq!(gpu.status.code(), Some(1), "{}", stdout(&gpu));
        let v = json(&gpu);
        assert!(
            v["error"]["hint"]
                .as_str()
                .expect("hint")
                .contains("--skip-liveness"),
            "{v}"
        );
    }
}

#[test]
fn second_run_reuses_the_cached_runner() {
    // a constant no other run used, so the first check must compile; the search itself
    // stays four states long whatever the constant
    let dir = tempfile::tempdir().expect("temp dir");
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos()
        % 1_000_000_000
        + 10;
    let spec = "---- MODULE Countdown ----\nEXTENDS Integers\nCONSTANT N\nVARIABLE x\nTypeOK == x \\in N - 3..N\nInit == x = N\nNext == x > N - 3 /\\ x' = x - 1\n====\n";
    std::fs::write(dir.path().join("Countdown.tla"), spec).expect("write spec");
    std::fs::write(
        dir.path().join("Countdown.cfg"),
        format!("CONSTANT N = {nonce}\nINIT Init\nNEXT Next\nINVARIANT TypeOK\n"),
    )
    .expect("write cfg");
    let spec = dir.path().join("Countdown.tla");
    let args = [
        "check",
        spec.to_str().expect("utf-8 path"),
        "--cpu",
        "--json",
    ];

    let t = Instant::now();
    let cold = json(&run(&args));
    let cold_s = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let warm = json(&run(&args));
    let warm_s = t.elapsed().as_secs_f64();

    assert_eq!(cold["result"], "deadlock");
    assert_eq!(warm["result"], "deadlock");
    assert_eq!(cold["cache"]["hit"], false, "{cold}");
    assert!(cold["timings"]["build_s"].as_f64().expect("build_s") > 0.0);
    assert_eq!(warm["cache"]["hit"], true, "{warm}");
    assert_eq!(warm["timings"]["build_s"], 0.0);
    assert_eq!(warm["cache"]["key"], cold["cache"]["key"]);
    assert!(
        warm_s < 2.0 && warm_s < cold_s,
        "cached run took {warm_s:.2} s, cold {cold_s:.2} s"
    );
}

#[test]
fn gen_writes_the_model() {
    let dir = tempfile::tempdir().expect("temp dir");
    let out_rs = dir.path().join("jugs.rs");
    let out = warpspec(&[
        "gen",
        "cli/tests/specs/Jugs.tla",
        "cli/tests/specs/Jugs.cfg",
        out_rs.to_str().expect("utf-8 path"),
    ])
    .output()
    .expect("run warpspec gen");
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let src = std::fs::read_to_string(&out_rs).expect("generated model");
    assert!(
        src.contains("pub const INVARIANT_NAMES"),
        "no invariant table in the generated model"
    );
    assert!(src.contains("\"NotSolved\""));
}

#[test]
fn skill_example_passes_and_its_documented_bug_is_caught() {
    let out = run(&[
        "check",
        "skills/warpspec/examples/Lock.tla",
        "--cpu",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(counts(&json(&out)), (20, 49, 5));

    // SKILL.md: without the `~lock` guard, MutualExclusion fails
    let dir = tempfile::tempdir().expect("temp dir");
    let spec = std::fs::read_to_string(repo().join("skills/warpspec/examples/Lock.tla"))
        .expect("read Lock.tla");
    let buggy = spec.replace("              /\\ ~lock\n", "");
    assert_ne!(
        buggy, spec,
        "Lock.tla no longer has the guard SKILL.md tells readers to delete"
    );
    std::fs::write(dir.path().join("Lock.tla"), buggy).expect("write spec");
    std::fs::copy(
        repo().join("skills/warpspec/examples/Lock.cfg"),
        dir.path().join("Lock.cfg"),
    )
    .expect("copy cfg");
    let out = run(&[
        "check",
        dir.path().join("Lock.tla").to_str().expect("utf-8 path"),
        "--cpu",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(12));
    assert_eq!(json(&out)["violation"]["property"], "MutualExclusion");
}

#[test]
fn unchecked_assumption_is_reported_on_a_pass() {
    let out = run(&[
        "check",
        "cli/tests/specs/AssertAssume.tla",
        "--cpu",
        "--json",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let v = json(&out);
    assert_eq!(v["result"], "ok");
    assert_eq!(
        v["unchecked_assumptions"],
        serde_json::json!(["ASSUME 1 not checked: it raises runtime checks"])
    );

    let human = run(&["check", "cli/tests/specs/AssertAssume.tla", "--cpu"]);
    assert!(
        stdout(&human).contains(
            "Warning: ASSUME 1 not checked: it raises runtime checks. TLC evaluates every ASSUME first"
        ),
        "{}",
        stdout(&human)
    );
}

#[test]
fn usage_error_with_json_prints_one_object() {
    let out = run(&[
        "check",
        "cli/tests/specs/Jugs.tla",
        "--json",
        "--threads",
        "0",
    ]);
    assert_eq!(out.status.code(), Some(1));
    let v = json(&out);
    assert_eq!(v["result"], "stopped");
    assert_eq!(v["exit_code"], 1);
    assert_eq!(v["error"]["kind"], "usage");
    assert_eq!(v["spec"], Value::Null);
    let message = v["error"]["message"].as_str().expect("a message");
    assert!(message.contains("--threads"), "{message}");

    // the CPU driver has no frontier buffers to size
    let frontier = run(&[
        "check",
        "cli/tests/specs/Jugs.tla",
        "--json",
        "--cpu",
        "--frontier",
        "2^20",
    ]);
    assert_eq!(frontier.status.code(), Some(1));
    let v = json(&frontier);
    assert_eq!(v["error"]["kind"], "usage");
    let message = v["error"]["message"].as_str().expect("a message");
    assert!(message.contains("--frontier"), "{message}");
}

#[test]
fn relative_generator_path_survives_the_spec_directory() {
    let gen_path = generator();
    let out = warpspec(&["check", "--cpu", "--json"])
        .arg(repo().join("cli/tests/specs/Countdown.tla"))
        .env(
            "WARPSPEC_GEN",
            Path::new(".").join(gen_path.file_name().expect("a name")),
        )
        .current_dir(gen_path.parent().expect("a directory"))
        .output()
        .expect("run warpspec");
    assert_eq!(out.status.code(), Some(11), "{}", stdout(&out));
    assert_eq!(json(&out)["result"], "deadlock");
}

/// A cargo config's build.target moves the runner under target/<triple>/, which must not
/// leave warpspec copying a missing or stale binary
#[test]
fn cargo_build_target_config_still_runs_this_spec() {
    let host = Command::new("rustc")
        .arg("-vV")
        .output()
        .expect("run rustc -vV");
    let host = String::from_utf8_lossy(&host.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("host: ").map(str::to_string))
        .expect("rustc reports its host");
    let cache = target().join("cli-test-cache-build-target");
    std::fs::create_dir_all(cache.join(".cargo")).expect("create the cache's .cargo");
    std::fs::write(
        cache.join(".cargo/config.toml"),
        format!("[build]\ntarget = \"{host}\"\n"),
    )
    .expect("write the cargo config");

    let out = Command::new(env!("CARGO_BIN_EXE_warpspec"))
        .args([
            "check",
            "cli/tests/specs/Jugs.tla",
            "--cpu",
            "--json",
            "--no-cache",
        ])
        .arg("--cache-dir")
        .arg(&cache)
        .env("WARPSPEC_GEN", generator())
        .env_remove("WARPSPEC_CACHE_DIR")
        .current_dir(repo())
        .output()
        .expect("run warpspec");
    assert_eq!(out.status.code(), Some(12), "{}", stdout(&out));
    assert_eq!(json(&out)["violation"]["property"], "NotSolved");
    assert!(
        cache.join("target").join(&host).join("release").is_dir(),
        "the config moved the build under target/{host}"
    );
}

#[test]
fn violation_prints_counterexample_trace_and_no_trace_omits_it() {
    let human = run(&["check", "cli/tests/specs/Jugs.tla", "--cpu"]);
    let text = stdout(&human);
    assert_eq!(human.status.code(), Some(12), "{text}");
    assert!(
        text.contains("Error: Invariant NotSolved is violated."),
        "{text}"
    );
    assert!(text.contains("State 1: <Initial predicate>"), "{text}");
    assert!(text.contains("big = 4"), "{text}");

    let with_trace = run(&["check", "cli/tests/specs/Jugs.tla", "--cpu", "--json"]);
    assert_eq!(with_trace.status.code(), Some(12));
    let v = json(&with_trace);
    let steps = v["trace"].as_array().expect("trace array");
    assert_eq!(steps.len(), 7, "{v}");
    assert_eq!(steps[6]["vars"]["big"], 4, "{v}");

    let without_trace = run(&[
        "check",
        "cli/tests/specs/Jugs.tla",
        "--cpu",
        "--json",
        "--no-trace",
    ]);
    assert_eq!(without_trace.status.code(), Some(12));
    assert!(json(&without_trace)["trace"].is_null());
}

#[test]
fn liveness_and_action_properties_check_with_tlc_exit_codes() {
    let ok = run(&[
        "check",
        "specs/regress/LiveCounter.tla",
        "specs/regress/LiveCounter.cfg",
        "--cpu",
        "--json",
    ]);
    assert_eq!(ok.status.code(), Some(0), "{}", stdout(&ok));
    assert_eq!(json(&ok)["result"], "ok");

    let live_fail = run(&[
        "check",
        "specs/regress/LiveCounter.tla",
        "specs/regress/LiveCounterUnfair.cfg",
        "--cpu",
        "--json",
    ]);
    assert_eq!(live_fail.status.code(), Some(13), "{}", stdout(&live_fail));
    let v = json(&live_fail);
    assert_eq!(v["result"], "violation");
    assert_eq!(v["violation"]["kind"], "temporal");
    assert_eq!(v["violation"]["property"], "ReachesN");
    // x climbs to 2 and stutters there forever, the lasso TLC prints too
    assert_eq!(
        v["violation"]["lasso"],
        serde_json::json!({"stem": 2, "cycle": 1})
    );
    let lasso = &v["lasso_trace"];
    assert_eq!(lasso["stem"].as_array().map(Vec::len), Some(2), "{v}");
    assert_eq!(lasso["stem"][1]["action"], "Inc");
    assert_eq!(lasso["cycle"][0]["vars"]["x"], 2);
    assert_eq!(
        lasso["back_to"],
        serde_json::json!({"state": 3, "action": "Stuttering"})
    );
    assert!(v["trace"].is_null());

    let stays_low = run(&[
        "check",
        "specs/regress/LiveCounter.tla",
        "specs/regress/LiveCounterStaysLow.cfg",
        "--cpu",
    ]);
    assert_eq!(stays_low.status.code(), Some(13));
    let text = stdout(&stays_low);
    assert!(
        text.contains(concat!(
            "Error: Temporal property StaysLow was violated.\n\n",
            "Error: The following behavior constitutes a counter-example:\n\n",
            "State 1: <Initial predicate>\nx = 0\n\n",
        )),
        "{text}"
    );
    assert!(
        text.contains("State 4: <Inc>\nx = 3\n\nBack to state 1: <Reset>\n"),
        "{text}"
    );
    let quiet = run(&[
        "check",
        "specs/regress/LiveCounter.tla",
        "specs/regress/LiveCounterStaysLow.cfg",
        "--cpu",
        "--json",
        "--no-trace",
    ]);
    assert_eq!(quiet.status.code(), Some(13));
    let v = json(&quiet);
    assert!(v["lasso_trace"].is_null(), "{v}");
    assert_eq!(
        v["violation"]["lasso"],
        serde_json::json!({"stem": 0, "cycle": 4})
    );

    let act_fail = run(&[
        "check",
        "specs/regress/LiveCounter.tla",
        "specs/regress/LiveCounterAction.cfg",
        "--cpu",
        "--json",
    ]);
    assert_eq!(act_fail.status.code(), Some(12), "{}", stdout(&act_fail));
    let v = json(&act_fail);
    assert_eq!(v["result"], "violation");
    assert_eq!(v["violation"]["kind"], "action");
    assert_eq!(v["violation"]["property"], "OnlyInc");
}

#[test]
fn liveness_action_guard_and_temporal_if_preserve_eval_errors() {
    let dir = target().join(format!("cli-test-live-eval-err-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp spec dir");

    // a later false guard (x' = 1 on 0 -> 0) must not hide an earlier Assert(FALSE, ...)
    let act_tla = dir.join("ActAssert.tla");
    let act_cfg = dir.join("ActAssert.cfg");
    std::fs::write(
        &act_tla,
        "\
---- MODULE ActAssert ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' \\in 0..1
Prop == [][Assert(FALSE, \"boom\") /\\ x' = 1]_x
====
",
    )
    .expect("write ActAssert.tla");
    std::fs::write(&act_cfg, "INIT Init\nNEXT Next\nPROPERTY Prop\n").expect("write ActAssert.cfg");
    let act = run(&[
        "check",
        act_tla.to_str().unwrap(),
        act_cfg.to_str().unwrap(),
        "--cpu",
        "--json",
    ]);
    assert_eq!(act.status.code(), Some(76), "{}", stdout(&act));
    let act_v = json(&act);
    assert_eq!(act_v["result"], "error");
    assert_eq!(act_v["error"]["kind"], "evaluation");

    // folding IF Assert(FALSE, ...) THEN ... ELSE ... must not drop the failed Assert
    let if_tla = dir.join("IfAssert.tla");
    let if_cfg = dir.join("IfAssert.cfg");
    std::fs::write(
        &if_tla,
        "\
---- MODULE IfAssert ----
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = x
Prop == IF Assert(FALSE, \"boom\") THEN <>(x = 0) ELSE <>(x = 1)
====
",
    )
    .expect("write IfAssert.tla");
    std::fs::write(&if_cfg, "INIT Init\nNEXT Next\nPROPERTY Prop\n").expect("write IfAssert.cfg");
    let if_out = run(&[
        "check",
        if_tla.to_str().unwrap(),
        if_cfg.to_str().unwrap(),
        "--cpu",
        "--json",
    ]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(if_out.status.code(), Some(76), "{}", stdout(&if_out));
    let if_v = json(&if_out);
    assert_eq!(if_v["result"], "error");
    assert_eq!(if_v["error"]["kind"], "evaluation");
}

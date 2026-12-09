//! The plain CPU search's auto-sized table (`gen-cpu-bfs` without `--slots` or `--compact`):
//! a small model keeps the first table, a bigger one doubles it many times from a tiny start,
//! and a run whose table outgrows a tiny `--auto-ram` moves to the compact set and the spill
//! tier partway through the search. Past `--auto-compact-slots` the table's keys move into the
//! sharded compact set instead of doubling it, and under a budget that set makes the frontier
//! wait on disk before it spills. Counts, verdicts and traces must match TLC's and the
//! fixed-table search's, and the spill directory must be empty once the run ends

use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

/// A run's exit status, its JSON summary (null when it printed none) and its stdout and stderr
struct Run {
    ok: bool,
    json: Value,
    stdout: String,
    stderr: String,
}

fn host(args: &[&str]) -> Run {
    let out = Command::new(env!("CARGO_BIN_EXE_tla-gpu-host")).args(args).output().expect("run tla-gpu-host");
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let json = stdout.lines().last().and_then(|l| serde_json::from_str(l).ok()).unwrap_or(Value::Null);
    Run { ok: out.status.success(), json, stdout, stderr: String::from_utf8_lossy(&out.stderr).into_owned() }
}

fn gen_cpu(model: &str, extra: &[&str]) -> Run {
    let mut args = vec!["gen-cpu-bfs", "--model", model, "--threads", "4", "--skip-liveness"];
    args.extend_from_slice(extra);
    host(&args)
}

fn spill_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("auto-spill").join(name);
    // a run that failed before may have left its directory
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn counts(v: &Value) -> (u64, u64, u64) {
    (v["distinct"].as_u64().unwrap(), v["generated_all"].as_u64().unwrap(), v["depth"].as_u64().unwrap())
}

fn grows(stderr: &str) -> usize {
    stderr.lines().filter(|l| l.starts_with("fingerprint table grown to ")).count()
}

/// TLC v1.8.0: results/tlc/ewd998big-n2-w8.log, lm-c6-w24.log and kvs-safety-small-w8.log
const EWD: (u64, u64, u64) = (16_354, 83_308, 35);
const LM: (u64, u64, u64) = (724_274, 2_729_079, 61);
const KVS: (u64, u64, u64) = (3_409_605, 56_349_379, 23);

#[test]
fn small_models_keep_the_first_table() {
    let r = gen_cpu("ewd998big_n2", &[]);
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(counts(&r.json), EWD);
    let x = &r.json["extra"];
    assert_eq!(x["slots"].as_u64(), Some(1 << 20), "{x}");
    assert_eq!(x["auto"]["grows"].as_u64(), Some(0), "{x}");
    assert_eq!(x["auto"]["spilled"].as_bool(), Some(false), "{x}");
    assert_eq!(grows(&r.stderr), 0, "{}", r.stderr);
    // an 8 MiB table, not the 1 GiB a fixed default would touch a page of per state
    // peak RSS comes from /proc, so other systems report none
    if cfg!(target_os = "linux") {
        let rss = x["peak_rss"].as_u64().expect("peak_rss on Linux");
        assert!(rss < 64 << 20, "peak RSS {rss}");
    }
}

#[test]
fn the_table_doubles_from_a_tiny_start_and_keeps_tlc_counts() {
    // KeyValueStore's states have about 16 successors, so a chunk of 1,024 of them can add
    // more states than a small table has room for, and some wait for the next table
    for (model, want, min_grows) in [("lm_c6", LM, 10), ("kvs_small", KVS, 15)] {
        let r = gen_cpu(model, &["--auto-start", "16"]);
        assert!(r.ok, "{model}: {}", r.stderr);
        assert_eq!(counts(&r.json), want, "{model}");
        let x = &r.json["extra"];
        let n = x["auto"]["grows"].as_u64().unwrap();
        assert!(n >= min_grows, "{model}: {x}");
        assert_eq!(grows(&r.stderr) as u64, n, "{model}: {}", r.stderr);
        assert_eq!(x["slots"].as_u64(), Some(16 << n), "{model}: {x}");
        // grown at half load, so at least a quarter full
        assert!(want.0 * 4 >= 16 << n, "{model}: {x}");
        assert_eq!(x["auto"]["spilled"].as_bool(), Some(false), "{model}: {x}");
    }
}

#[test]
fn past_the_budget_the_search_spills_and_keeps_tlc_counts() {
    // budgets that leave the table a few doublings, so the search spills partway through
    for (model, ram, want) in [("ewd998big_n2", "64K", EWD), ("lm_c6", "2M", LM), ("lm_c6", "4M", LM), ("kvs_small", "8M", KVS)] {
        let dir = spill_dir(&format!("{model}-{ram}"));
        let r = gen_cpu(model, &["--auto-start", "1024", "--auto-ram", ram, "--auto-spill-dir", dir.to_str().unwrap()]);
        assert!(r.ok, "{model} {ram}: {}", r.stderr);
        assert_eq!(counts(&r.json), want, "{model} {ram}");
        let x = &r.json["extra"];
        assert_eq!(x["auto"]["spilled"].as_bool(), Some(true), "{model} {ram}: {x}");
        assert!(x["auto"]["spill_depth"].as_u64().unwrap() > 0, "{model} {ram}: {x}");
        assert!(x["auto"]["spill_states"].as_u64().unwrap() < want.0, "{model} {ram}: {x}");
        assert!(r.stderr.contains("moving to the compact set and spilling to"), "{model} {ram}: {}", r.stderr);
        let s = &x["spill"];
        assert!(s["flushes"].as_u64().unwrap() > 0, "{model} {ram}: {s}");
        assert!(s["found_in_runs"].as_u64().unwrap() > 0, "{model} {ram}: {s}");
        // the run's directory goes when it ends
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{model} {ram}: files left in {}", dir.display());
    }
}

#[test]
fn a_table_full_at_its_most_slots_keeps_its_keys_in_memory_and_tlc_counts() {
    // a table that may not grow past 2^12 slots fills with most of the budget free: its keys go
    // into a hot tier that may grow into that room, and with plenty of it nothing goes to files,
    // while a tight budget flushes the hot tier into runs as before
    for (model, ram, want, flushes) in [("lm_c6", "1G", LM, false), ("kvs_small", "1G", KVS, false), ("kvs_small", "24M", KVS, true)] {
        let dir = spill_dir(&format!("{model}-max-{ram}"));
        let r = gen_cpu(model, &["--auto-start", "1024", "--auto-max-slots", "4096", "--auto-ram", ram, "--auto-spill-dir", dir.to_str().unwrap()]);
        assert!(r.ok, "{model} {ram}: {}", r.stderr);
        assert_eq!(counts(&r.json), want, "{model} {ram}");
        let x = &r.json["extra"];
        assert_eq!(x["slots"].as_u64(), Some(4096), "{model} {ram}: {x}");
        assert_eq!(x["auto"]["spilled"].as_bool(), Some(true), "{model} {ram}: {x}");
        let held = x["auto"]["spill_states"].as_u64().unwrap();
        assert_eq!(x["auto"]["hot_keys"].as_u64(), Some(held), "{model} {ram}: every key the table held went into the hot tier: {x}");
        let s = &x["spill"];
        assert_eq!(s["flushes"].as_u64().unwrap() > 0, flushes, "{model} {ram}: {s}");
        if !flushes {
            assert_eq!(s["file_runs"].as_u64(), Some(0), "{model} {ram}: {s}");
            assert_eq!(s["file_chunks"].as_u64(), Some(0), "{model} {ram}: {s}");
            // the hot tier starts in step with the keys it takes and grows as the search adds
            // more, rather than taking the whole room at once
            assert!(x["auto"]["hot_grows"].as_u64().unwrap() > 0, "{model} {ram}: {x}");
            let hot = x["compact"]["bytes"].as_u64().unwrap();
            assert!(hot < x["auto"]["hot_room_bytes"].as_u64().unwrap() / 4, "{model} {ram}: {x}");
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{model} {ram}: files left in {}", dir.display());
    }

    let r = gen_cpu("lm_c6", &["--auto-max-slots", "1000"]);
    assert!(!r.ok && r.stderr.contains("--auto-max-slots takes a power of two"), "{}", r.stderr);
}

#[test]
fn past_compact_slots_the_keys_move_into_the_compact_set_and_keep_tlc_counts() {
    // a table held to 2^12 slots hands its keys to the sharded compact set each time it is half
    // full, on one worker and on several
    for (model, want) in [("lm_c6", LM), ("kvs_small", KVS)] {
        for threads in ["4", "1"] {
            let r = host(&["gen-cpu-bfs", "--model", model, "--threads", threads, "--skip-liveness", "--auto-start", "16", "--auto-compact-slots", "4096"]);
            assert!(r.ok, "{model} {threads}: {}", r.stderr);
            assert_eq!(counts(&r.json), want, "{model} {threads}");
            let x = &r.json["extra"];
            assert_eq!(x["slots"].as_u64(), Some(4096), "{model} {threads}: {x}");
            assert_eq!(x["auto"]["grows"].as_u64(), Some(8), "{model} {threads}: {x}");
            assert_eq!(x["auto"]["spilled"].as_bool(), Some(false), "{model} {threads}: {x}");
            let c = &x["auto"]["compact_set"];
            let keys = c["keys"].as_u64().unwrap();
            // the table holds the states since the last pass, under 2^11
            assert!(keys <= want.0 && keys + 2048 > want.0, "{model} {threads}: {c}");
            assert!(c["passes"].as_u64().unwrap() > 100, "{model} {threads}: {c}");
            // under 10 bytes a key even in the narrow layouts of shards this small, where a table
            // that doubles takes 16 to 32, or the set's least size, a page a shard in each tier
            // that holds keys
            assert!(c["bytes"].as_u64().unwrap() <= (10 * keys).max(2 * 2048 * 4096), "{model} {threads}: {c}");
            // a set this small folds every pass into its cold tier
            assert_eq!(c["folds"].as_u64(), c["passes"].as_u64(), "{model} {threads}: {c}");
            assert_eq!(r.stderr.lines().filter(|l| l.starts_with("fingerprint table moved to the compact set: ")).count(), 1, "{model} {threads}: {}", r.stderr);
        }
    }

    // 0 doubles up to the budget as before
    let r = gen_cpu("kvs_small", &["--auto-start", "16", "--auto-compact-slots", "0"]);
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(counts(&r.json), KVS);
    assert!(r.json["extra"]["auto"]["compact_set"].is_null(), "{}", r.json);
    assert!(grows(&r.stderr) >= 15, "{}", r.stderr);

    let r = gen_cpu("lm_c6", &["--auto-compact-slots", "1000"]);
    assert!(!r.ok && r.stderr.contains("--auto-compact-slots takes 0 or a power of two"), "{}", r.stderr);
}

#[test]
fn past_the_budget_the_compact_set_spools_the_frontier_then_spills_and_keeps_tlc_counts() {
    // budgets well under the compact set KeyValueStore ends with (26 MB): the frontier waits on
    // disk first, levels expand from it, and then the set's keys become runs and the search
    // spills. The sorted zstd frontier is small: past about 12M it is under the sixteenth of
    // the budget that the search spills rather than spools below
    for ram in ["9M", "10M"] {
        let dir = spill_dir(&format!("kvs-compact-{ram}"));
        // the frontier as it was packed, so that it goes to disk rather than packing denser
        let r = gen_cpu("kvs_small", &["--auto-start", "16", "--auto-compact-slots", "4096", "--auto-ram", ram, "--auto-spill-dir", dir.to_str().unwrap(), "--auto-frontier-level", "0"]);
        assert!(r.ok, "{ram}: {}", r.stderr);
        assert_eq!(counts(&r.json), KVS, "{ram}");
        let x = &r.json["extra"];
        assert_eq!(x["auto"]["spilled"].as_bool(), Some(true), "{ram}: {x}");
        let at = x["auto"]["spill_states"].as_u64().unwrap();
        assert!(at < KVS.0 && at > KVS.0 / 4, "{ram}: {x}");
        assert!(x["auto"]["compact_set"]["keys"].as_u64().unwrap() > 0, "{ram}: {x}");
        assert!(x["auto"]["frontier_spool"]["bytes_written"].as_u64().unwrap() > 0, "{ram}: {x}");
        assert!(r.stderr.contains("the frontier is waiting on disk in "), "{ram}: {}", r.stderr);
        assert!(r.stderr.contains("the compact set, the fingerprint table and the frontier reached the"), "{ram}: {}", r.stderr);
        assert!(x["spill"]["found_in_runs"].as_u64().unwrap() > 0, "{ram}: {}", x["spill"]);
        // the spool file is unlinked from the start, and the spill tier's files go as it ends
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{ram}: files left in {}", dir.display());
    }
}

#[test]
fn at_the_budget_the_compact_set_folds_its_warm_tier_before_it_spills_and_keeps_tlc_counts() {
    // a warm tier from the first pass on (`--auto-warm-from 0`), which takes a page in each of
    // the 2,048 shards, so at 16 MB the set is over with half of it warm after each pass of the
    // small table: the search folds it, clears the table, admits the states that found no room
    // and goes on, about 170 times, and spills at last (8 of 8 runs under load). Two threads, so
    // that its many folds take little from the tests beside it, whose budgets are timed
    let fold = |ram: &str, dir: &str| host(&["gen-cpu-bfs", "--model", "kvs_small", "--threads", "2", "--skip-liveness", "--auto-start", "16", "--auto-compact-slots", "4096", "--auto-warm-from", "0", "--auto-ram", ram, "--auto-spill-dir", dir]);
    let dir = spill_dir("kvs-fold-16M");
    let r = fold("16M", dir.to_str().unwrap());
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(counts(&r.json), KVS);
    let x = &r.json["extra"]["auto"];
    let folds = x["compact_set"]["budget_folds"].as_u64().unwrap();
    assert!(folds > 1 && folds <= x["compact_set"]["folds"].as_u64().unwrap(), "{x}");
    assert!(r.stderr.contains("the compact set folded its warm tier at the 16 MiB memory budget"), "{}", r.stderr);
    assert_eq!(x["spilled"].as_bool(), Some(true), "{x}");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "files left in {}", dir.display());
    // a budget the set fits in with room to spare, warm tier and all (it ends at 26 MB), never
    // folds at it
    let dir = spill_dir("kvs-fold-64M");
    let r = fold("64M", dir.to_str().unwrap());
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(counts(&r.json), KVS);
    assert_eq!(r.json["extra"]["auto"]["compact_set"]["budget_folds"].as_u64(), Some(0), "{}", r.json["extra"]);
    assert_eq!(r.json["extra"]["auto"]["spilled"].as_bool(), Some(false));
}

#[test]
fn a_frontier_the_disk_cannot_take_stops_the_run_and_says_so() {
    // a reserve no disk has: the first spool finds no room, and the run stops at the budget
    let dir = spill_dir("kvs-compact-reserve");
    let r = gen_cpu("kvs_small", &["--auto-start", "16", "--auto-compact-slots", "4096", "--auto-ram", "9M", "--auto-disk-reserve", "1000T", "--auto-spill-dir", dir.to_str().unwrap(), "--auto-frontier-level", "0"]);
    assert!(!r.ok, "{}", r.stdout);
    assert!(r.stderr.contains("and the frontier must put") && r.stderr.contains("raise --auto-ram, or set --auto-spill-dir"), "{}", r.stderr);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "files left in {}", dir.display());
}

#[test]
fn violations_past_the_spill_point_match_the_fixed_table() {
    // budgets from none at all (the search spills before Init) up to a few tables, so the
    // spill comes before, at or after the failing level
    for model in ["trace_diehard", "trace_deadlock", "trace_twoinv", "trace_hanoi"] {
        let fixed = gen_cpu(model, &["--slots", "1048576"]);
        assert!(!fixed.ok, "{model} should stop");
        let line = |s: &str| s.lines().find(|l| l.contains("checker error:")).map(str::to_string);
        assert!(line(&fixed.stderr).is_some(), "{model}: {}", fixed.stderr);
        let mut spilled = 0;
        for ram in ["0", "256", "1K", "4K"] {
            let dir = spill_dir(&format!("{model}-{ram}"));
            let r = gen_cpu(model, &["--auto-start", "16", "--auto-ram", ram, "--auto-spill-dir", dir.to_str().unwrap()]);
            assert!(!r.ok, "{model} {ram} should stop");
            assert_eq!(line(&r.stderr), line(&fixed.stderr), "{model} {ram}");
            // the counterexample's JSON is all stdout holds, and it is the fixed table's
            assert_eq!(r.stdout, fixed.stdout, "{model} {ram}");
            assert!(r.stdout.contains("\"trace\"") || r.stdout.contains("\"steps\""), "{model} {ram}: {}", r.stdout);
            spilled += usize::from(r.stderr.contains("moving to the compact set"));
            assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{model} {ram}: files left in {}", dir.display());
        }
        assert!(spilled > 0, "{model} never spilled");
    }
}

#[test]
fn an_explicit_table_still_stops_when_full() {
    let r = gen_cpu("lm_c6", &["--slots", "65536", "--no-trace"]);
    assert!(!r.ok);
    assert!(r.stderr.contains("checker error: table full"), "{}", r.stderr);
    assert_eq!(grows(&r.stderr), 0, "{}", r.stderr);
}

#[test]
fn auto_flags_need_an_auto_sized_table() {
    for extra in [&["--slots", "1024", "--auto-ram", "1M"][..], &["--compact", "1024", "--auto-start", "64"][..]] {
        let r = gen_cpu("lm_c6", extra);
        assert!(!r.ok, "{extra:?}");
        assert!(r.stderr.contains("cannot be used with"), "{extra:?}: {}", r.stderr);
    }
}

#[test]
fn a_checkpointed_run_keeps_a_fixed_table() {
    // a checkpoint restores its visited set into a table of the size the run starts with
    let dir = spill_dir("checkpoint").join("ck");
    let r = gen_cpu("lm_c6", &["--checkpoint", dir.to_str().unwrap()]);
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(counts(&r.json), LM);
    let x = &r.json["extra"];
    assert_eq!(x["slots"].as_u64(), Some(1 << 27), "{x}");
    assert!(x["auto"].is_null(), "{x}");
    assert_eq!(grows(&r.stderr), 0, "{}", r.stderr);

    let bad = gen_cpu("lm_c6", &["--checkpoint", dir.to_str().unwrap(), "--auto-ram", "1M"]);
    assert!(!bad.ok);
    assert!(bad.stderr.contains("keep a fixed table"), "{}", bad.stderr);
}

#[test]
fn zero_threads_run_one_and_keep_every_key_through_the_doublings() {
    // the doublings rehash on as many workers as the run has, and none would drop every key
    let r = host(&["gen-cpu-bfs", "--model", "ewd998big_n2", "--threads", "0", "--skip-liveness", "--auto-start", "16"]);
    assert!(r.ok, "{}", r.stderr);
    assert_eq!(counts(&r.json), EWD);
    assert!(grows(&r.stderr) >= 10, "{}", r.stderr);
    assert_eq!(r.json["extra"]["threads"], 1, "{}", r.stdout);
}

#[test]
fn under_a_symmetry_the_compact_search_keeps_its_frontiers_order() {
    // which state of an orbit the search keeps follows the order a level's states are expanded
    // in, so the frontier's blocks keep it; lm_c6 has no SYMMETRY, and sorts them
    for (model, want, sorted) in [("german_cmp", (1107, 3281, 19), false), ("lm_c6", LM, true)] {
        let r = gen_cpu(model, &["--auto-start", "16", "--auto-compact-slots", "256"]);
        assert!(r.ok, "{model}: {}", r.stderr);
        assert_eq!(counts(&r.json), want, "{model}");
        assert!(r.json["extra"]["auto"]["compact_set"]["keys"].as_u64().unwrap() > 0, "{model}: {}", r.json);
        assert_eq!(r.json["extra"]["auto"]["frontier_codec"]["sorted"].as_bool(), Some(sorted), "{model}: {}", r.json);
    }
}

#[test]
fn at_the_budget_the_frontier_packs_denser_before_it_waits_on_disk_and_keeps_tlc_counts() {
    // under a budget the compact set reaches, the frontier is packed again at a dense zstd level
    // with a dictionary learnt from its blocks, and new blocks are packed so from then on; it
    // waits on disk only for what that does not free
    for (ram, level) in [("9M", "19"), ("10M", "9")] {
        let dir = spill_dir(&format!("kvs-dense-{ram}"));
        let r = gen_cpu("kvs_small", &["--auto-start", "16", "--auto-compact-slots", "4096", "--auto-ram", ram, "--auto-spill-dir", dir.to_str().unwrap(), "--auto-frontier-level", level]);
        assert!(r.ok, "{ram}: {}", r.stderr);
        assert_eq!(counts(&r.json), KVS, "{ram}");
        let f = &r.json["extra"]["auto"]["frontier_codec"];
        assert_eq!(f["dense_level"].as_i64(), Some(level.parse().unwrap()), "{ram}: {f}");
        assert_eq!(f["sorted"].as_bool(), Some(true), "{ram}: {f}");
        assert!(f["dense_saved_bytes"].as_u64().unwrap() > 0, "{ram}: {f}");
        assert!(r.stderr.contains(&format!("the frontier packs at zstd level {level} from here")), "{ram}: {}", r.stderr);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "{ram}: files left in {}", dir.display());
    }

    let r = gen_cpu("lm_c6", &["--auto-frontier-level", "23"]);
    assert!(!r.ok && r.stderr.contains("--auto-frontier-level takes 0, or a zstd level from 1 to 22"), "{}", r.stderr);
}

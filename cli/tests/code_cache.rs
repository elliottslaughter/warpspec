//! The code cache, `code/`: a CPU check files the code Cranelift compiled as one `.wscode`
//! file, a later check of the model maps that file and touches nothing else in the directory,
//! and only a write removes other builds' files and dead writers' partial files and evicts the
//! least recently used files past the budget

#[path = "support/harness.rs"]
mod harness;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use harness::{counts, generator, json};
use serde_json::Value;

/// A counter modulo `n`, which reaches `n` states
fn spec(dir: &Path, name: &str, n: u32) -> PathBuf {
    let tla = dir.join(format!("{name}.tla"));
    std::fs::write(
        &tla,
        format!(
            "---- MODULE {name} ----\nEXTENDS Naturals\nVARIABLE x\nInit == x = 0\nNext == x' = (x + 1) % {n}\nInRange == x < {n}\n====\n"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join(format!("{name}.cfg")),
        "INIT Init\nNEXT Next\nINVARIANT InRange\n",
    )
    .unwrap();
    tla
}

/// `warpspec check` of `tla` on the CPU's Cranelift backend into the cache at `cache`
fn check(tla: &Path, cache: &Path, budget: Option<&str>) -> Value {
    let o: Output = check_cmd(tla, cache, budget)
        .output()
        .expect("run warpspec check");
    assert_eq!(
        o.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    json(&o)
}

fn check_cmd(tla: &Path, cache: &Path, budget: Option<&str>) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_warpspec"));
    cmd.args([
        "check",
        "--cpu",
        "--cpu-backend",
        "jit",
        "--json",
        "--cache-dir",
    ])
    .arg(cache)
    .arg(tla)
    .env("WARPSPEC_GEN", generator())
    .env_remove("WARPSPEC_CACHE_DIR")
    .env_remove("WARPSPEC_ISOLATE_RUNNER")
    .env_remove("WARPSPEC_CPU_BACKEND");
    match budget {
        Some(b) => cmd.env("WARPSPEC_CODE_CACHE_MAX", b),
        None => cmd.env_remove("WARPSPEC_CODE_CACHE_MAX"),
    };
    cmd
}

/// The names in `code/` but its write lock, sorted
fn names(cache: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(cache.join("code")) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != "write.lock")
        .collect();
    out.sort();
    out
}

/// The one compiled model in `code/`
fn only(cache: &Path) -> String {
    let n = names(cache);
    assert_eq!(n.len(), 1, "{n:?}");
    n.into_iter().next().unwrap()
}

/// A copy of `from` at `code/name`, last modified `ago` before now
fn planted(cache: &Path, from: &str, name: &str, ago: Duration) -> PathBuf {
    let path = cache.join("code").join(name);
    std::fs::copy(cache.join("code").join(from), &path).unwrap();
    aged(&path, ago);
    path
}

fn aged(path: &Path, ago: Duration) {
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::now() - ago)
        .unwrap();
}

fn modified(path: &Path) -> SystemTime {
    std::fs::metadata(path).unwrap().modified().unwrap()
}

const HOUR: Duration = Duration::from_secs(3600);
const DAY: Duration = Duration::from_secs(86_400);

#[test]
fn a_warm_check_maps_its_file_and_leaves_the_rest_of_the_directory() {
    let t = tempfile::tempdir().unwrap();
    let cache = t.path().join("cache");
    let tla = spec(t.path(), "Ring", 5);

    let cold = check(&tla, &cache, None);
    assert_eq!(cold["cpu_backend"], "jit", "{cold}");
    assert_eq!(cold["cache"]["hit"], false, "{cold}");
    assert_eq!(counts(&cold).0, 5);
    let file = only(&cache);
    let (build, _) = file.split_once('-').unwrap();
    assert_eq!(build.len(), 16, "{file}");

    // what only a write tidies: another build's file and a dead writer's partial file
    let stale = planted(
        &cache,
        &file,
        &format!("0000000000000000-{}.wscode", "a".repeat(40)),
        DAY,
    );
    let partial = planted(&cache, &file, &format!("{file}.partial-1"), 2 * HOUR);
    let fresh = cache.join("code").join(&file);
    let before = modified(&fresh);

    let warm = check(&tla, &cache, None);
    assert_eq!(warm["cache"]["hit"], true, "{warm}");
    assert_eq!(counts(&warm), counts(&cold));
    assert!(stale.exists() && partial.exists(), "{:?}", names(&cache));
    // a file used within the hour is not touched again
    assert_eq!(modified(&fresh), before);

    // a file unused for a day is touched by its hit, so it is no longer least recently used
    aged(&fresh, DAY);
    let warm = check(&tla, &cache, None);
    assert_eq!(warm["cache"]["hit"], true, "{warm}");
    assert!(modified(&fresh) > SystemTime::now() - HOUR);
}

#[test]
fn a_write_removes_other_builds_and_evicts_the_least_recently_used_past_the_budget() {
    let t = tempfile::tempdir().unwrap();
    let cache = t.path().join("cache");
    let first = check(&spec(t.path(), "First", 5), &cache, None);
    assert_eq!(first["cache"]["hit"], false, "{first}");
    let a = only(&cache);
    let size = std::fs::metadata(cache.join("code").join(&a))
        .unwrap()
        .len();
    let (build, _) = a.split_once('-').unwrap();

    // two more of this build's files, used 30 and 10 days ago, another build's file, a dead
    // writer's partial file, a live writer's one, and a file this cache never writes
    let oldest = planted(
        &cache,
        &a,
        &format!("{build}-{}.wscode", "1".repeat(40)),
        30 * DAY,
    );
    let older = planted(
        &cache,
        &a,
        &format!("{build}-{}.wscode", "2".repeat(40)),
        10 * DAY,
    );
    let stale = planted(
        &cache,
        &a,
        &format!("ffffffffffffffff-{}.wscode", "3".repeat(40)),
        DAY,
    );
    let dead = planted(&cache, &a, &format!("{a}.partial-7"), 2 * HOUR);
    let live = planted(&cache, &a, &format!("{a}.partial-8"), Duration::ZERO);
    let foreign = cache.join("code").join("notes.txt");
    std::fs::write(&foreign, "mine").unwrap();

    // room for three and a half files the size of the first: the second model's makes four
    // of this build's, so the least recently used goes
    let budget = (3 * size + size / 2).to_string();
    let second = check(&spec(t.path(), "Second", 7), &cache, Some(&budget));
    assert_eq!(second["cache"]["hit"], false, "{second}");
    assert_eq!(counts(&second).0, 7);
    assert!(!stale.exists() && !dead.exists(), "{:?}", names(&cache));
    assert!(!oldest.exists(), "{:?}", names(&cache));
    assert!(older.exists() && live.exists() && foreign.exists());
    let ours: Vec<String> = names(&cache)
        .into_iter()
        .filter(|n| n.starts_with(build) && n.ends_with(".wscode"))
        .collect();
    assert_eq!(ours.len(), 3, "{ours:?}");
    assert!(ours.contains(&a));

    // a budget smaller than one file keeps nothing new, and the check still runs
    let third = check(&spec(t.path(), "Third", 3), &cache, Some("1"));
    assert_eq!(counts(&third).0, 3);
    let after: Vec<String> = names(&cache)
        .into_iter()
        .filter(|n| n.starts_with(build) && n.ends_with(".wscode"))
        .collect();
    assert_eq!(after, ours);
}

#[test]
fn a_model_with_an_interned_value_arena_maps_its_file_against_a_fresh_arena() {
    let t = tempfile::tempdir().unwrap();
    let cache = t.path().join("cache");
    // its states hold handles into the arena its code reaches through the import table
    let tla = harness::repo().join("specs/regress/InternShapes.tla");

    let cold = check(&tla, &cache, None);
    assert_eq!(cold["cpu_backend"], "jit", "{cold}");
    assert_eq!(cold["cache"]["hit"], false, "{cold}");
    let file = cache.join("code").join(only(&cache));
    let written = modified(&file);

    let warm = check(&tla, &cache, None);
    assert_eq!(warm["cpu_backend"], "jit", "{warm}");
    assert_eq!(warm["cache"]["hit"], true, "{warm}");
    assert_eq!(counts(&warm), counts(&cold));
    assert_eq!(counts(&warm).0, 107);
    assert_eq!(
        modified(&file),
        written,
        "the warm check rewrote {}",
        file.display()
    );
}

#[test]
fn a_zero_budget_turns_the_code_cache_off_and_clean_empties_it() {
    let t = tempfile::tempdir().unwrap();
    let cache = t.path().join("cache");
    let tla = spec(t.path(), "Off", 4);
    for _ in 0..2 {
        let v = check(&tla, &cache, Some("0"));
        assert_eq!(v["cache"]["hit"], false, "{v}");
        assert_eq!(counts(&v).0, 4);
    }
    assert!(names(&cache).is_empty(), "{:?}", names(&cache));

    check(&tla, &cache, None);
    only(&cache);
    let status = Command::new(env!("CARGO_BIN_EXE_warpspec"))
        .args(["cache", "status", "--json", "--cache-dir"])
        .arg(&cache)
        .output()
        .unwrap();
    let status = json(&status);
    let code = status["areas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "code")
        .unwrap_or_else(|| panic!("no code area in {status}"));
    assert_eq!(code["entries"], 1, "{status}");
    let o = Command::new(env!("CARGO_BIN_EXE_warpspec"))
        .args(["cache", "clean", "--code", "--cache-dir"])
        .arg(&cache)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(names(&cache).is_empty(), "{:?}", names(&cache));
    // the model's other entries stay
    assert!(cache.join("models").read_dir().unwrap().next().is_some());
}

#[test]
fn a_file_larger_than_any_the_cache_writes_is_a_miss_and_is_replaced() {
    let t = tempfile::tempdir().unwrap();
    let cache = t.path().join("cache");
    let tla = spec(t.path(), "Huge", 5);
    check(&tla, &cache, None);
    let file = cache.join("code").join(only(&cache));
    let size = std::fs::metadata(&file).unwrap().len();

    // a sparse terabyte under the model's own name: a hit that allocated for it would abort
    File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_len(1 << 40)
        .unwrap();
    let v = check(&tla, &cache, None);
    assert_eq!(v["cache"]["hit"], false, "{v}");
    assert_eq!(counts(&v).0, 5);
    assert_eq!(std::fs::metadata(&file).unwrap().len(), size);
    assert_eq!(check(&tla, &cache, None)["cache"]["hit"], true);
}

#[test]
fn concurrent_writes_keep_the_newest_files_within_the_budget() {
    let t = tempfile::tempdir().unwrap();
    // one model's file size, from a cache of its own
    let probe = t.path().join("probe");
    check(&spec(t.path(), "Probe", 5), &probe, None);
    let size = std::fs::metadata(probe.join("code").join(only(&probe)))
        .unwrap()
        .len();

    // room for one file and a half: each write evicts every other model's file, and none of
    // them may evict the one another wrote after it, so exactly one survives
    let budget = (size + size / 2).to_string();
    let cache = t.path().join("cache");
    let specs: Vec<PathBuf> = (0..6)
        .map(|k| spec(t.path(), &format!("Race{k}"), 5 + k))
        .collect();
    let children: Vec<_> = specs
        .iter()
        .map(|tla| {
            check_cmd(tla, &cache, Some(&budget))
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .expect("spawn warpspec check")
        })
        .collect();
    for mut c in children {
        assert!(c.wait().unwrap().success());
    }
    let left = names(&cache);
    assert_eq!(left.len(), 1, "{left:?}");
    let len = std::fs::metadata(cache.join("code").join(&left[0]))
        .unwrap()
        .len();
    assert!(len <= size + size / 2, "{len} of {budget}");
}

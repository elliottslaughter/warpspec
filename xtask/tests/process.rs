//! Child processes run under a time limit

use std::os::unix::process::ExitStatusExt;
use std::process::Command;
use std::time::{Duration, Instant};

use xtask::util::{Waited, capture, capture_merged};

#[test]
fn a_limited_run_returns_its_output() {
    let mut cmd = Command::new("sh");
    cmd.args(["-c", "echo out; echo err >&2"]);
    let Waited::Done(c) = capture(&mut cmd, Some(Duration::from_secs(10))).unwrap() else {
        panic!("timed out")
    };
    assert!(c.status.success());
    assert_eq!((c.stdout.as_str(), c.stderr.as_str()), ("out\n", "err\n"));
}

#[test]
fn the_limit_covers_what_the_child_left_holding_its_pipes() {
    // the child exits at once, but the sleep it started keeps stdout open
    for merged in [false, true] {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 30 & echo started"]);
        let start = Instant::now();
        let timed_out = if merged {
            matches!(
                capture_merged(&mut cmd, Some(Duration::from_millis(500))).unwrap(),
                Waited::TimedOut
            )
        } else {
            matches!(
                capture(&mut cmd, Some(Duration::from_millis(500))).unwrap(),
                Waited::TimedOut
            )
        };
        assert!(timed_out, "merged {merged}");
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "merged {merged}: {:?}",
            start.elapsed()
        );
    }
}

#[test]
fn a_signal_to_xtask_kills_its_limited_children() {
    // a limited child runs in its own process group, which the terminal's Ctrl-C misses
    const INNER: &str = "XTASK_SIGNALED_PIDFILE";
    if let Some(pidfile) = std::env::var_os(INNER) {
        // the run of this test the outer one signals: a limited child holding a sleep
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 60 & echo $! > \"$1\"; wait", "sh"])
            .arg(pidfile);
        let _ = capture(&mut cmd, Some(Duration::from_secs(60)));
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let pidfile = dir.path().join("sleep.pid");
    let mut inner = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "a_signal_to_xtask_kills_its_limited_children"])
        .env(INNER, &pidfile)
        .spawn()
        .unwrap();
    let start = Instant::now();
    let sleeper: libc::pid_t = loop {
        if let Some(pid) = std::fs::read_to_string(&pidfile)
            .ok()
            .and_then(|t| t.trim().parse().ok())
        {
            break pid;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "no sleep started"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    // SAFETY: a signal to the child this test started
    unsafe { libc::kill(inner.id() as libc::pid_t, libc::SIGINT) };
    let status = inner.wait().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGINT), "{status:?}");
    // the sleep was killed with its group rather than left running; init reaps it
    let start = Instant::now();
    // SAFETY: kill(2) with signal 0 only asks whether the process exists
    while unsafe { libc::kill(sleeper, 0) } == 0 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "sleep {sleeper} outlived the signal"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_timed_out_child_gets_sigterm_before_sigkill() {
    // warpspec kills the compiler and runner groups it started on SIGTERM, which an
    // immediate SIGKILL would leave running
    let dir = tempfile::tempdir().unwrap();
    let marker = dir.path().join("cleaned");
    let mut cmd = Command::new("sh");
    cmd.args([
        "-c",
        "trap 'echo cleaned > \"$1\"; exit 0' TERM; sleep 60 & wait",
        "sh",
    ])
    .arg(&marker);
    let start = Instant::now();
    let waited = capture(&mut cmd, Some(Duration::from_millis(300))).unwrap();
    assert!(matches!(waited, Waited::TimedOut));
    assert!(marker.exists(), "the child's TERM trap never ran");
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
}

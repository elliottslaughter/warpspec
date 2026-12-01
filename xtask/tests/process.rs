//! Child processes run under a time limit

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

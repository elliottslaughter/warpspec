//! `warpspec check --remote` against a mock gateway on a loopback port: the request it sends,
//! and the report and exit code for each answer the service can give

#![cfg(feature = "remote")]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::mpsc;
use std::thread;

use serde_json::{Value, json};

const SPEC: &str = "---- MODULE Spec ----\nEXTENDS Naturals, Helper\nVARIABLE x\nInit == x = 0\nNext == x' = (x + 1) % 3\n====\n";
const HELPER: &str = "---- MODULE Helper ----\nK == 1\n====\n";
const CFG: &str = "INIT Init\nNEXT Next\n";

/// A gateway answer: status, extra headers and body
type Reply = (u16, Vec<(&'static str, &'static str)>, String);

/// One request as the mock gateway saw it
#[derive(Debug)]
struct Seen {
    method: String,
    path: String,
    auth: Option<String>,
    body: String,
}

/// A gateway answering each connection with the next `(status, extra headers, body)`
fn mock(replies: Vec<Reply>) -> (String, mpsc::Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for (reply, conn) in replies.into_iter().zip(listener.incoming()) {
            let Ok(conn) = conn else { return };
            serve(conn, reply, &tx);
        }
    });
    (url, rx)
}

fn serve(mut conn: TcpStream, (status, headers, body): Reply, tx: &mpsc::Sender<Seen>) {
    let mut reader = BufReader::new(conn.try_clone().unwrap());
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut parts = line.split_whitespace();
    let (method, path) = (
        parts.next().unwrap().to_owned(),
        parts.next().unwrap().to_owned(),
    );
    let (mut len, mut auth) = (0usize, None);
    loop {
        let mut h = String::new();
        reader.read_line(&mut h).unwrap();
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        let (k, v) = h.split_once(':').unwrap();
        match k.to_ascii_lowercase().as_str() {
            "content-length" => len = v.trim().parse().unwrap(),
            "authorization" => auth = Some(v.trim().to_owned()),
            _ => {}
        }
    }
    let mut buf = vec![0; len];
    reader.read_exact(&mut buf).unwrap();
    let _ = tx.send(Seen {
        method,
        path,
        auth,
        body: String::from_utf8(buf).unwrap(),
    });
    let mut out = format!(
        "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n",
        body.len()
    );
    for (k, v) in headers {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str("\r\n");
    out.push_str(&body);
    let _ = conn.write_all(out.as_bytes());
}

fn ok(body: Value) -> Reply {
    (200, vec![], body.to_string())
}

/// A finished check's body with `status` and the fields that go with it
fn done(status: &str, extra: Value) -> Value {
    let mut v = json!({
        "status": status, "job_id": "fc-1", "distinct": null, "generated": null, "depth": null,
        "elapsed_ms": 4210, "compile_ms": 0, "gpu_ms": 1830, "cached": true, "gpu_model": "NVIDIA L40S",
    });
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

fn spec_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("Spec.tla", SPEC),
        ("Helper.tla", HELPER),
        ("Spec.cfg", CFG),
    ] {
        fs::write(d.path().join(name), text).unwrap();
    }
    d
}

/// `warpspec check --remote` on `dir/Spec.tla` with no service address or key in the environment
fn warpspec(dir: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_warpspec"));
    cmd.arg("check")
        .arg(dir.join("Spec.tla"))
        .args(args)
        .env_remove("WARPSPEC_REMOTE_URL")
        .env_remove("WARPSPEC_API_KEY")
        // a local check would need these; a remote one must not touch them
        .env("WARPSPEC_GEN", "/nonexistent/tla-gpu-gen")
        .env("WARPSPEC_CACHE_DIR", "/nonexistent/cache");
    cmd
}

fn json_of(o: &Output) -> Value {
    let out = String::from_utf8_lossy(&o.stdout);
    serde_json::from_str(out.trim()).unwrap_or_else(|e| {
        panic!(
            "stdout is not one JSON object ({e}): {out}\nstderr: {}",
            String::from_utf8_lossy(&o.stderr)
        )
    })
}

/// Runs a JSON remote check against a gateway giving `reply`, returning the report and exit code
fn check_against(reply: Reply) -> (Value, i32) {
    let (url, _rx) = mock(vec![reply]);
    let d = spec_dir();
    let o = warpspec(d.path(), &["--remote", "--remote-url", &url, "--json"])
        .output()
        .unwrap();
    (json_of(&o), o.status.code().unwrap())
}

#[test]
fn sends_the_bundle_options_and_key_then_reports_the_counts() {
    let skipped = "SAFETY ONLY: PROPERTY Live not checked (--skip-liveness)";
    let assume = "ASSUME Assert(FALSE, \"x\") at Spec.tla not checked";
    let (url, rx) = mock(vec![ok(done(
        "ok",
        json!({"distinct": 3, "generated": 4, "depth": 3, "notes": [assume, skipped]}),
    ))]);
    let d = spec_dir();
    let o = warpspec(
        d.path(),
        &[
            "--remote",
            "--gpu-tier",
            "h100",
            "--skip-liveness",
            "--int-bits",
            "8",
            "--slots",
            "2^20",
            "--json",
        ],
    )
    .env("WARPSPEC_REMOTE_URL", &url)
    .env("WARPSPEC_API_KEY", "sk-test")
    .output()
    .unwrap();
    assert_eq!(o.status.code(), Some(0));

    let seen = rx.recv().unwrap();
    assert_eq!(
        (seen.method.as_str(), seen.path.as_str()),
        ("POST", "/v1/check")
    );
    assert_eq!(seen.auth.as_deref(), Some("Bearer sk-test"));
    let body: Value = serde_json::from_str(&seen.body).unwrap();
    assert_eq!(
        body,
        json!({
            "root_module": "Spec",
            "cfg_name": "Spec.cfg",
            "files": {"Helper.tla": HELPER, "Spec.cfg": CFG, "Spec.tla": SPEC},
            "options": {"skip_liveness": true, "compact_buckets": null, "slots": 1 << 20, "int_bits": 8, "gpu_tier": "h100"},
        })
    );

    let r = json_of(&o);
    assert_eq!(r["result"], "ok");
    assert_eq!(r["exit_code"], 0);
    assert_eq!(r["backend"], "remote");
    assert_eq!(r["device"], "NVIDIA L40S (remote)");
    assert_eq!(
        r["stats"],
        json!({"distinct": 3, "generated": 4, "depth": 3})
    );
    assert_eq!(r["runner"]["job_id"], "fc-1");
    // the generator's notes, sorted as a local check sorts them
    assert_eq!(r["unchecked_assumptions"], json!([assume]));
    let notes = r["notes"].as_array().unwrap();
    assert_eq!(notes[0], skipped, "{notes:?}");
    assert!(
        notes
            .iter()
            .any(|n| n.as_str().unwrap().contains("remote job fc-1")),
        "{notes:?}"
    );
}

#[test]
fn prints_a_tlc_style_summary_without_json() {
    let (url, _rx) = mock(vec![ok(done(
        "ok",
        json!({"distinct": 3, "generated": 4, "depth": 3}),
    ))]);
    let d = spec_dir();
    let o = warpspec(d.path(), &["--remote", "--remote-url", &url])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("checking Spec.tla with Spec.cfg on NVIDIA L40S (remote)"),
        "{out}"
    );
    assert!(
        out.contains("4 states generated, 3 distinct states found"),
        "{out}"
    );
    assert!(
        out.contains("depth of the complete state graph search is 3"),
        "{out}"
    );
    assert!(!out.contains("Search took"), "{out}");
}

#[test]
fn maps_every_verdict_to_the_local_exit_code() {
    let (r, code) = check_against(ok(done("invariant", json!({"invariant_name": "TypeOK"}))));
    assert_eq!(
        (code, &r["result"], &r["violation"]["property"]),
        (12, &json!("violation"), &json!("TypeOK"))
    );

    let (r, code) = check_against(ok(done("deadlock", json!({}))));
    assert_eq!((code, &r["result"]), (11, &json!("deadlock")));

    // a failed search sends the runner's checker errors, which rank as a local run's do
    let (r, code) = check_against(ok(done("error", json!({"error": "encoding overflow"}))));
    assert_eq!(
        (code, &r["error"]["kind"]),
        (75, &json!("encoding_overflow"))
    );
    let (r, code) = check_against(ok(done(
        "error",
        json!({"error": "error evaluating invariant Inv"}),
    )));
    assert_eq!((code, &r["error"]["invariant"]), (76, &json!("Inv")));
    let (r, code) = check_against(ok(done("error", json!({"error": "table full"}))));
    assert_eq!((code, &r["error"]["kind"]), (1, &json!("capacity")));
    let (r, code) = check_against(ok(done(
        "error",
        json!({"error": "the GPU search ran past 60 s"}),
    )));
    assert_eq!(
        (code, &r["error"]["kind"], &r["error"]["message"]),
        (1, &json!("runner"), &json!("the GPU search ran past 60 s"))
    );

    // an unsupported spec carries the generator's own report
    let gen_assume = "Error: \n   0: ASSUME 1 is false\n\nLocation:\n   gen/src/main.rs:294\n";
    let (r, code) = check_against(ok(done("unsupported", json!({"error": gen_assume}))));
    assert_eq!((code, &r["error"]["kind"]), (10, &json!("assumption")));
    let live = "the config lists PROPERTY entries, which the remote GPU does not check; rerun with --skip-liveness to check safety only, or check locally with --cpu";
    let (r, code) = check_against(ok(done("unsupported", json!({"error": live}))));
    assert_eq!((code, &r["error"]["kind"]), (1, &json!("generation")));
    assert!(
        r["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("--skip-liveness"),
        "{r}"
    );
}

#[test]
fn polls_a_slow_check_until_it_finishes() {
    let (url, rx) = mock(vec![
        (
            202,
            vec![],
            json!({"job_id": "fc-9", "state": "pending", "poll_after_ms": 10}).to_string(),
        ),
        (
            202,
            vec![],
            json!({"job_id": "fc-9", "state": "pending", "poll_after_ms": 10}).to_string(),
        ),
        ok(done(
            "ok",
            json!({"job_id": "fc-9", "distinct": 7, "generated": 9, "depth": 2}),
        )),
    ]);
    let d = spec_dir();
    let o = warpspec(d.path(), &["--remote", "--remote-url", &url, "--json"])
        .env("WARPSPEC_API_KEY", "sk-test")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(json_of(&o)["stats"]["distinct"], 7);
    let seen: Vec<Seen> = rx.try_iter().collect();
    let paths: Vec<_> = seen
        .iter()
        .map(|s| (s.method.as_str(), s.path.as_str()))
        .collect();
    assert_eq!(
        paths,
        [
            ("POST", "/v1/check"),
            ("GET", "/v1/jobs/fc-9"),
            ("GET", "/v1/jobs/fc-9")
        ]
    );
    assert!(
        seen.iter()
            .all(|s| s.auth.as_deref() == Some("Bearer sk-test"))
    );
}

#[test]
fn a_refusal_stops_the_check_with_a_hint() {
    let (r, code) = check_against((
        401,
        vec![],
        json!({"error": {"code": "unauthorized", "message": "unknown API key"}}).to_string(),
    ));
    assert_eq!(
        (code, &r["result"], &r["error"]["kind"]),
        (1, &json!("stopped"), &json!("remote"))
    );
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap()
            .contains("unknown API key"),
        "{r}"
    );
    assert!(
        r["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("WARPSPEC_API_KEY"),
        "{r}"
    );

    let (r, code) = check_against((
        429,
        vec![("retry-after", "12")],
        json!({"error": {"code": "budget_exhausted", "message": "daily GPU budget spent"}})
            .to_string(),
    ));
    assert_eq!(
        (code, &r["error"]["kind"], &r["error"]["hint"]),
        (1, &json!("remote"), &json!("retry in 12 s"))
    );
}

#[test]
fn refuses_bad_addresses_options_and_local_only_flags_before_sending() {
    let d = spec_dir();
    let run = |args: &[&str]| {
        let o = warpspec(d.path(), args).output().unwrap();
        (json_of(&o), o.status.code().unwrap())
    };

    let (r, code) = run(&["--remote", "--json"]);
    assert_eq!((code, &r["error"]["kind"]), (1, &json!("usage")));
    assert!(
        r["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("WARPSPEC_REMOTE_URL"),
        "{r}"
    );

    // a key never goes over plain HTTP off loopback
    let (r, code) = run(&["--remote", "--remote-url", "http://example.com", "--json"]);
    assert_eq!((code, &r["error"]["kind"]), (1, &json!("usage")));

    // the protocol's bounds, not the local ones
    let (r, code) = run(&[
        "--remote",
        "--remote-url",
        "http://127.0.0.1:9",
        "--int-bits",
        "20",
        "--json",
    ]);
    assert_eq!((code, &r["error"]["kind"]), (1, &json!("usage")));
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with("--int-bits"),
        "{r}"
    );

    for flag in [
        &["--cpu"][..],
        &["--threads", "4"],
        // protocol version 1 sends no frontier size
        &["--frontier", "2^20"],
        &["--build-only"],
        &["--lib", "."],
    ] {
        let mut args = vec!["--remote", "--remote-url", "http://127.0.0.1:9", "--json"];
        args.extend_from_slice(flag);
        let (r, code) = run(&args);
        assert_eq!(
            (code, &r["error"]["kind"]),
            (1, &json!("usage")),
            "{flag:?}"
        );
    }
    let (r, code) = run(&["--remote-url", "http://127.0.0.1:9", "--json"]);
    assert_eq!((code, &r["error"]["kind"]), (1, &json!("usage")));
}

#[cfg(unix)]
#[test]
fn never_uploads_a_default_config_that_links_out_of_the_spec_directory() {
    let (url, rx) = mock(vec![ok(done(
        "ok",
        json!({"distinct": 3, "generated": 4, "depth": 3}),
    ))]);
    let d = spec_dir();
    let private = tempfile::tempdir().unwrap();
    fs::write(private.path().join("secret.cfg"), "INIT Secret\n").unwrap();
    fs::remove_file(d.path().join("Spec.cfg")).unwrap();
    std::os::unix::fs::symlink(private.path().join("secret.cfg"), d.path().join("Spec.cfg"))
        .unwrap();
    let o = warpspec(d.path(), &["--remote", "--remote-url", &url, "--json"])
        .output()
        .unwrap();
    let r = json_of(&o);
    assert_eq!(
        (o.status.code(), &r["error"]["kind"]),
        (Some(1), &json!("usage"))
    );
    assert!(
        r["error"]["message"]
            .as_str()
            .unwrap()
            .contains("outside the spec directory"),
        "{r}"
    );
    assert!(rx.try_recv().is_err(), "a request reached the gateway");
}

#[test]
fn an_unreachable_service_stops_the_check() {
    // bound and closed, so nothing listens on the port
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let (r, code) = {
        let d = spec_dir();
        let url = format!("http://127.0.0.1:{port}");
        let o = warpspec(d.path(), &["--remote", "--remote-url", &url, "--json"])
            .output()
            .unwrap();
        (json_of(&o), o.status.code().unwrap())
    };
    assert_eq!((code, &r["error"]["kind"]), (1, &json!("remote")));
    assert!(
        r["error"]["hint"]
            .as_str()
            .unwrap()
            .contains("without --remote"),
        "{r}"
    );
}

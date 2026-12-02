//! Bundling on a real directory and the client against a local mock gateway

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use warpspec_remote_client::protocol::{CheckRequest, ErrorCode, IntBits, Slots};
use warpspec_remote_client::{
    ApiKey, BaseUrl, BundleError, BundleLimits, CheckOptions, Counts, GpuTier, Outcome,
    RemoteClient, RemoteConfig, RemoteError, bundle, bundle_with_limits,
};

const SPEC: &str = "---- MODULE Spec ----\nEXTENDS Naturals, Helper\nVARIABLE x\nInit == x = 0\nNext == x' = (x + 1) % 3\n====\n";
const HELPER: &str =
    "---- MODULE Helper ----\n(* EXTENDS Commented *)\nI == INSTANCE Inner\n====\n";
const INNER: &str = "---- MODULE Inner ----\nEXTENDS TLC\nK == 1\n====\n";
const CFG: &str = "INIT Init\nNEXT Next\n";

fn spec_dir() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, text) in [
        ("Spec.tla", SPEC),
        ("Helper.tla", HELPER),
        ("Inner.tla", INNER),
        ("Unused.tla", INNER),
        ("Spec.cfg", CFG),
    ] {
        fs::write(d.path().join(name), text).unwrap();
    }
    d
}

fn names(req: &CheckRequest) -> BTreeSet<String> {
    req.files().keys().map(|f| f.to_string()).collect()
}

#[test]
fn bundle_follows_extends_and_instance() {
    let d = spec_dir();
    let opts = CheckOptions {
        skip_liveness: true,
        int_bits: Some(IntBits::try_from(8).unwrap()),
        ..CheckOptions::default()
    };
    let req = bundle(&d.path().join("Spec.tla"), None, opts.clone()).unwrap();
    assert_eq!(
        names(&req),
        BTreeSet::from(["Helper.tla", "Inner.tla", "Spec.cfg", "Spec.tla"].map(String::from))
    );
    assert_eq!(req.root_module().as_str(), "Spec");
    assert_eq!(req.cfg_name().to_string(), "Spec.cfg");
    assert_eq!(req.options(), &opts);
    assert_eq!(
        req.files()
            .iter()
            .find(|(k, _)| k.to_string() == "Inner.tla")
            .unwrap()
            .1,
        INNER
    );
}

#[test]
fn bundle_takes_an_explicit_cfg_from_elsewhere() {
    let d = spec_dir();
    let other = tempfile::tempdir().unwrap();
    fs::write(other.path().join("MCSpec.cfg"), CFG).unwrap();
    let req = bundle(
        &d.path().join("Spec.tla"),
        Some(&other.path().join("MCSpec.cfg")),
        CheckOptions::default(),
    )
    .unwrap();
    assert_eq!(req.cfg_name().to_string(), "MCSpec.cfg");
    assert!(names(&req).contains("MCSpec.cfg"));
}

#[cfg(unix)]
#[test]
fn bundle_refuses_a_symlink_out_of_the_spec_dir() {
    let d = spec_dir();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.tla"), "id_rsa contents").unwrap();
    fs::remove_file(d.path().join("Helper.tla")).unwrap();
    std::os::unix::fs::symlink(
        outside.path().join("secret.tla"),
        d.path().join("Helper.tla"),
    )
    .unwrap();
    let err = bundle(&d.path().join("Spec.tla"), None, CheckOptions::default()).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<BundleError>(),
            Some(BundleError::OutsideRoot { .. })
        ),
        "{err:?}"
    );
}

#[cfg(unix)]
#[test]
fn bundle_refuses_a_default_cfg_symlinked_outside() {
    let d = spec_dir();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("x.cfg"), CFG).unwrap();
    fs::remove_file(d.path().join("Spec.cfg")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("x.cfg"), d.path().join("Spec.cfg")).unwrap();
    let err = bundle(&d.path().join("Spec.tla"), None, CheckOptions::default()).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<BundleError>(),
            Some(BundleError::OutsideRoot { .. })
        ),
        "{err:?}"
    );
}

#[test]
fn bundle_enforces_size_limits_and_needs_a_cfg() {
    let d = spec_dir();
    let spec = d.path().join("Spec.tla");
    let small = BundleLimits {
        max_file_bytes: 64,
        max_total_bytes: 1 << 20,
    };
    let err = bundle_with_limits(&spec, None, CheckOptions::default(), small).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<BundleError>(),
            Some(BundleError::FileTooLarge { max: 64, .. })
        ),
        "{err:?}"
    );
    let tight = BundleLimits {
        max_file_bytes: 1 << 10,
        max_total_bytes: 120,
    };
    let err = bundle_with_limits(&spec, None, CheckOptions::default(), tight).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<BundleError>(),
            Some(BundleError::BundleTooLarge { max: 120, .. })
        ),
        "{err:?}"
    );
    fs::remove_file(d.path().join("Spec.cfg")).unwrap();
    let err = bundle(&spec, None, CheckOptions::default()).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<BundleError>(),
            Some(BundleError::NoCfg(_))
        ),
        "{err:?}"
    );
}

#[test]
fn request_json_is_parsed_strictly() {
    let ok =
        r#"{"root_module":"Spec","cfg_name":"Spec.cfg","files":{"Spec.tla":"x","Spec.cfg":"y"}}"#;
    let req: CheckRequest = serde_json::from_str(ok).unwrap();
    assert_eq!(req.options(), &CheckOptions::default());
    for bad in [
        r#"{"root_module":"Spec","cfg_name":"Spec.cfg","files":{"../Spec.tla":"x","Spec.cfg":"y"}}"#,
        r#"{"root_module":"Spec","cfg_name":"Spec.cfg","files":{"Spec.tla":"x"}}"#,
        r#"{"root_module":"Spec","cfg_name":"Spec.cfg","files":{"Spec.tla":"x","Spec.cfg":"y"},"extra":1}"#,
        r#"{"root_module":"Spec","cfg_name":"Spec.cfg","files":{"Spec.tla":"x","Spec.cfg":"y"},"options":{"slots":1}}"#,
        r#"{"root_module":"Spec","cfg_name":"Spec.cfg","files":{"Spec.tla":"x","Spec.cfg":"y"},"options":{"gpu_tier":"a100"}}"#,
        r#"{"root_module":"Spec","cfg_name":"Spec.tla","files":{"Spec.tla":"x","Spec.cfg":"y"}}"#,
        r#"{"root_module":"123","cfg_name":"Spec.cfg","files":{"123.tla":"x","Spec.cfg":"y"}}"#,
    ] {
        assert!(serde_json::from_str::<CheckRequest>(bad).is_err(), "{bad}");
    }
}

/// One request as the mock gateway saw it
#[derive(Debug)]
struct Seen {
    method: String,
    path: String,
    auth: Option<String>,
    body: String,
}

/// What the mock answers: status, extra headers, body, and a delay before answering
type Reply = (u16, Vec<(&'static str, String)>, String, Duration);

/// A gateway on a loopback port answering each connection with the next of `replies`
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

fn serve(mut conn: TcpStream, (status, headers, body, delay): Reply, tx: &mpsc::Sender<Seen>) {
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
    thread::sleep(delay);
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

fn reply(status: u16, body: &str) -> Reply {
    (status, vec![], body.to_owned(), Duration::ZERO)
}

fn client(url: &str, timeout: Duration) -> RemoteClient {
    let mut cfg = RemoteConfig::new(
        BaseUrl::parse(url).unwrap(),
        Some(ApiKey::parse("test-key").unwrap()),
    );
    cfg.request_timeout = timeout;
    cfg.max_wait = Duration::from_secs(5);
    RemoteClient::new(cfg)
}

fn request() -> CheckRequest {
    let d = spec_dir();
    let opts = CheckOptions {
        slots: Some(Slots::try_from(1 << 20).unwrap()),
        gpu_tier: GpuTier::H100,
        ..CheckOptions::default()
    };
    bundle(&d.path().join("Spec.tla"), None, opts).unwrap()
}

const OK: &str = r#"{"status":"ok","job_id":"fc-abc","distinct":3,"generated":4,"depth":3,"elapsed_ms":1200,"compile_ms":0,"gpu_ms":800,"cached":true,"gpu_model":"NVIDIA H100","notes":["ASSUME A not checked"],"future_field":1}"#;

#[test]
fn check_round_trips_the_request_and_response() {
    let (url, seen) = mock(vec![reply(200, OK)]);
    let req = request();
    let resp = client(&url, Duration::from_secs(5)).check(&req).unwrap();
    let s = seen.recv().unwrap();
    assert_eq!(
        (s.method.as_str(), s.path.as_str(), s.auth.as_deref()),
        ("POST", "/v1/check", Some("Bearer test-key"))
    );
    // the server side parses exactly what the client sent
    assert_eq!(serde_json::from_str::<CheckRequest>(&s.body).unwrap(), req);
    assert_eq!(
        resp.outcome,
        Outcome::Ok(Counts {
            distinct: 3,
            generated: 4,
            depth: 3
        })
    );
    assert_eq!(resp.job_id.as_str(), "fc-abc");
    assert_eq!(resp.timing.gpu, Duration::from_millis(800));
    assert!(resp.cached);
    assert_eq!(resp.notes, ["ASSUME A not checked"]);
    // and the response survives its own serialization
    let back: warpspec_remote_client::CheckResponse =
        serde_json::from_str(&serde_json::to_string(&resp).unwrap()).unwrap();
    assert_eq!(back, resp);
}

#[test]
fn check_polls_a_pending_job() {
    let pending = r#"{"job_id":"fc-slow_1","state":"pending","poll_after_ms":10}"#;
    let done = r#"{"status":"invariant","job_id":"fc-slow_1","distinct":null,"generated":null,"depth":null,"elapsed_ms":120000,"compile_ms":80000,"gpu_ms":30000,"cached":false,"gpu_model":"NVIDIA L40S","invariant_name":"TypeOK"}"#;
    let throttled = r#"{"error":{"code":"rate_limited","message":"poll at most once a second"}}"#;
    let (url, seen) = mock(vec![
        reply(202, pending),
        (
            429,
            vec![("retry-after", "1".into())],
            throttled.into(),
            Duration::ZERO,
        ),
        reply(202, pending),
        reply(200, done),
    ]);
    let start = std::time::Instant::now();
    let resp = client(&url, Duration::from_secs(5))
        .check(&request())
        .unwrap();
    assert_eq!(
        resp.outcome,
        Outcome::Invariant {
            name: "TypeOK".into()
        }
    );
    // a throttled poll waits out its retry-after and polls again
    assert!(start.elapsed() >= Duration::from_secs(1));
    let paths: Vec<_> = seen
        .try_iter()
        .map(|s| (s.method, s.path, s.auth))
        .collect();
    let poll = (
        "GET".to_owned(),
        "/v1/jobs/fc-slow_1".to_owned(),
        Some("Bearer test-key".to_owned()),
    );
    assert_eq!(
        paths,
        [
            (
                "POST".to_owned(),
                "/v1/check".to_owned(),
                Some("Bearer test-key".to_owned())
            ),
            poll.clone(),
            poll.clone(),
            poll
        ]
    );
}

#[test]
fn gateway_refusals_keep_code_and_retry_after() {
    let body = r#"{"error":{"code":"rate_limited","message":"10 checks per 60 s; retry in 12 s"}}"#;
    let (url, _seen) = mock(vec![(
        429,
        vec![("retry-after", "12".into())],
        body.into(),
        Duration::ZERO,
    )]);
    let err = client(&url, Duration::from_secs(5))
        .check(&request())
        .unwrap_err();
    match err.downcast_ref::<RemoteError>() {
        Some(RemoteError::Gateway {
            status: 429,
            code: ErrorCode::RateLimited,
            retry_after: Some(r),
            message,
        }) => {
            assert_eq!(*r, Duration::from_secs(12));
            assert!(message.contains("retry in 12 s"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_slow_gateway_times_out() {
    let (url, _seen) = mock(vec![(200, vec![], OK.into(), Duration::from_secs(3))]);
    let err = client(&url, Duration::from_millis(300))
        .check(&request())
        .unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<RemoteError>(),
            Some(RemoteError::Timeout(_))
        ),
        "{err:?}"
    );
}

#[test]
fn responses_outside_the_protocol_are_refused() {
    let no_counts = r#"{"status":"ok","job_id":"fc-1","distinct":null,"generated":null,"depth":null,"elapsed_ms":1,"compile_ms":0,"gpu_ms":0,"cached":false,"gpu_model":null}"#;
    let bad_job = r#"{"job_id":"../../admin","state":"pending","poll_after_ms":10}"#;
    let html_502 = "<html>bad gateway</html>";
    let long_note = OK.replace("ASSUME A not checked", &"n".repeat(1001));
    for (status, body) in [
        (200, no_counts),
        (202, bad_job),
        (502, html_502),
        (200, long_note.as_str()),
    ] {
        let (url, _seen) = mock(vec![reply(status, body)]);
        let err = client(&url, Duration::from_secs(5))
            .check(&request())
            .unwrap_err();
        assert!(
            matches!(
                err.downcast_ref::<RemoteError>(),
                Some(RemoteError::InvalidResponse { .. })
            ),
            "{status}: {err:?}"
        );
    }
}

#[test]
fn health_needs_no_key() {
    let (url, seen) = mock(vec![reply(
        200,
        r#"{"status":"ok","protocol":1,"component":"gateway"}"#,
    )]);
    let cfg = RemoteConfig::new(BaseUrl::parse(&url).unwrap(), None);
    let h = RemoteClient::new(cfg).health().unwrap();
    assert_eq!((h.protocol, h.component.as_str()), (1, "gateway"));
    assert_eq!(seen.recv().unwrap().auth, None);
}

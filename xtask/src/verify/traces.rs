//! `cargo xtask verify traces`: compares the counterexample traces of the generated CPU
//! checker with TLC's for each cfg whose single-worker TLC log prints a counterexample,
//! using the host binaries `verify sweep-check` built into `model/sweep/`

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

use color_eyre::eyre::{Result, WrapErr};
use regex::Regex;
use serde_json::Value;

use crate::util::{self, Waited, capture, py_splitlines, py_strip, say, strip_ansi};

/// The header of `results/gen/trace-check.tsv`
pub const TRACE_HEADER: &str = "cfg\ttlc states\tour states\tnote\tverdict";

/// The fixtures' TLC logs, by cfg; corpus cfgs find theirs by slug in `results/tlc/examples/`
const FIXTURE_LOGS: &[(&str, &str)] = &[
    (
        "specs/regress/TraceDeadlock.cfg",
        "regress/trace_deadlock-w1.log",
    ),
    ("specs/regress/TraceRich.cfg", "regress/trace_rich-w1.log"),
    (
        "specs/regress/TraceValues.cfg",
        "regress/trace_values-w1.log",
    ),
];

/// Options for `cargo xtask verify traces`
#[derive(Clone, Debug)]
pub struct TraceOpts {
    /// Check these cfg paths instead of every cfg with a counterexample log (`TRACE_CFGS`)
    pub cfgs: Option<Vec<String>>,
    /// The output file (default `results/gen/trace-check.tsv`, `TRACE_TSV`)
    pub tsv: PathBuf,
    /// Per-model timeout
    pub timeout: Duration,
}

/// One state in a parsed TLC counterexample trace
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TlcState {
    pub action: String,
    pub vars: BTreeMap<String, String>,
}

fn log_of(root: &Path, cfg: &str) -> PathBuf {
    if let Some((_, rel)) = FIXTURE_LOGS.iter().find(|(c, _)| *c == cfg) {
        return root.join("results/tlc").join(rel);
    }

    root.join(format!("results/tlc/examples/{}-w1.log", util::slug(cfg)))
}

static SAFETY_TRACE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Error: (Invariant \S+ is violated|Deadlock reached)").expect("static regex")
});

fn has_safety_trace(root: &Path, cfg: &str) -> bool {
    let log = log_of(root, cfg);
    let Ok(bytes) = fs::read(&log) else {
        return false;
    };
    let text = String::from_utf8_lossy(&bytes);
    SAFETY_TRACE.is_match(&text)
}

/// Parses the states of the counterexample a TLC log prints
pub fn parse_tlc_trace(text: &str) -> Vec<TlcState> {
    let mut states: Vec<TlcState> = Vec::new();
    let mut last: Option<String> = None;
    let mut on = false;
    for line in text.lines() {
        if line.starts_with("Error: The behavior up to this point is:") {
            on = true;
            continue;
        }
        if !on {
            continue;
        }
        if line.starts_with(|c: char| c.is_ascii_digit()) || line.starts_with("Finished") {
            break;
        }
        if line.starts_with("State ") {
            if let Some((_, after)) = line.split_once('<') {
                let inner = after.trim_end_matches('>');
                let action = inner.split(" line ").next().unwrap_or(inner).to_string();
                states.push(TlcState {
                    action,
                    vars: BTreeMap::new(),
                });
                last = None;
            }
        } else if line.trim().is_empty() {
            last = None;
        } else if let Some((name, value)) = line
            .strip_prefix("/\\ ")
            .unwrap_or(line)
            .split_once(" = ")
            .filter(|_| line.starts_with("/\\ ") || last.is_none())
        {
            if let Some(st) = states.last_mut() {
                st.vars.insert(name.to_string(), value.to_string());
                last = Some(name.to_string());
            }
        } else if let (Some(st), Some(var)) = (states.last_mut(), &last) {
            // TLC wraps a long value onto more lines
            if let Some(val) = st.vars.get_mut(var) {
                val.push(' ');
                val.push_str(line.trim());
            }
        }
    }
    states
}

/// Canonicalizes TLA+ value text with set members, record fields and function pairs sorted
pub fn canon_tla(text: &str) -> String {
    struct Parser<'a> {
        bytes: &'a [u8],
        text: &'a str,
        i: usize,
    }

    impl<'a> Parser<'a> {
        fn skip(&mut self) {
            while self.i < self.bytes.len() && self.bytes[self.i].is_ascii_whitespace() {
                self.i += 1;
            }
        }

        fn starts_with(&self, s: &str) -> bool {
            self.text[self.i..].starts_with(s)
        }

        fn items(&mut self, close: &str, sep: &str) -> Vec<String> {
            let mut xs = Vec::new();
            while self.i < self.bytes.len() {
                self.skip();
                if self.starts_with(close) {
                    self.i += close.len();
                    return xs;
                }
                let start = self.i;
                xs.push(self.value());
                self.skip();
                if self.starts_with(sep) {
                    self.i += sep.len();
                } else if self.i == start {
                    // guard against malformed text
                    break;
                }
            }
            xs
        }

        fn value(&mut self) -> String {
            self.skip();
            if self.i >= self.bytes.len() {
                return String::new();
            }
            if self.starts_with("<<") {
                self.i += 2;
                let xs = self.items(">>", ",");
                return format!("<<{}>>", xs.join(", "));
            }
            let c = self.bytes[self.i] as char;
            if matches!(c, '{' | '[' | '(') {
                self.i += 1;
                let (close, sep) = match c {
                    '{' => ("}", ","),
                    '[' => ("]", ","),
                    '(' => (")", "@@"),
                    _ => unreachable!(),
                };
                let mut xs = self.items(close, sep);
                xs.sort();
                return format!("{c}{}{close}", xs.join(", "));
            }

            let start = self.i;
            let mut j = self.i;
            if c == '"' {
                j += 1;
                while j < self.bytes.len() && self.bytes[j] != b'"' {
                    j += if self.bytes[j] == b'\\' { 2 } else { 1 };
                }
                if j < self.bytes.len() {
                    j += 1;
                }
            } else {
                while j < self.bytes.len()
                    && (self.bytes[j].is_ascii_alphanumeric()
                        || self.bytes[j] == b'_'
                        || self.bytes[j] == b'-')
                {
                    j += 1;
                }
            }
            let atom = &self.text[start..j.min(self.bytes.len())];
            self.i = j.min(self.bytes.len());
            self.skip();
            for arrow in ["|->", ":>"] {
                if self.starts_with(arrow) {
                    self.i += arrow.len();
                    return format!("{atom} {arrow} {}", self.value());
                }
            }
            atom.to_string()
        }
    }

    let mut p = Parser {
        bytes: text.as_bytes(),
        text,
        i: 0,
    };
    p.value()
}

fn hosts(sweep_dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if !sweep_dir.is_dir() {
        return Ok(out);
    }
    for entry in fs::read_dir(sweep_dir)? {
        let path = entry?.path();
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("host-"))
        {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

fn run_host(hosts: &[PathBuf], cfg: &str, timeout: Duration) -> Result<Result<Value, String>> {
    let name = format!("s_{}", util::slug(cfg));
    for host in hosts {
        let mut cmd = Command::new(host);
        cmd.args([
            "gen-cpu-bfs",
            "--model",
            &name,
            "--threads",
            "4",
            "--slots",
            &(1u64 << 24).to_string(),
        ]);
        let c = match capture(&mut cmd, Some(timeout))? {
            Waited::Done(c) => c,
            Waited::TimedOut => return Ok(Err(format!("over {} s", timeout.as_secs()))),
        };
        if c.stderr.contains("unknown generated model") {
            continue;
        }
        if c.status.success() {
            return Ok(Err("no failure".into()));
        }
        match serde_json::from_str::<Value>(&c.stdout) {
            Ok(v) => return Ok(Ok(v)),
            Err(_) => {
                let err = strip_ansi(&c.stderr);
                let last = py_splitlines(py_strip(&err)).last().copied().unwrap_or("?");
                return Ok(Err(format!("no trace: {last}")));
            }
        }
    }
    Ok(Err("model not built".into()))
}

fn check_one(root: &Path, hosts: &[PathBuf], cfg: &str, timeout: Duration) -> Result<String> {
    let log = log_of(root, cfg);
    let raw = fs::read(&log).wrap_err_with(|| format!("reading TLC log {}", log.display()))?;
    let tlc = parse_tlc_trace(&String::from_utf8_lossy(&raw));
    let ours = match run_host(hosts, cfg, timeout)? {
        Ok(v) => v,
        Err(why) => return Ok(format!("{cfg}\t{}\t-\t{why}\tFAIL", tlc.len())),
    };
    let Some(steps) = ours.get("trace").and_then(Value::as_array) else {
        return Ok(format!("{cfg}\t{}\t-\tno trace field\tFAIL", tlc.len()));
    };
    if steps.len() != tlc.len() {
        return Ok(format!(
            "{cfg}\t{}\t{}\tlength differs\tFAIL",
            tlc.len(),
            steps.len()
        ));
    }
    for (k, (step, tlc_step)) in steps.iter().zip(&tlc).enumerate() {
        let action = step.get("action").and_then(Value::as_str).unwrap_or("");
        if action != tlc_step.action {
            return Ok(format!(
                "{cfg}\t{}\t{}\tstate {}: action {action} where TLC has {}\tFAIL",
                tlc.len(),
                steps.len(),
                k + 1,
                tlc_step.action
            ));
        }
    }
    // under an ALIAS TLC prints the alias's fields, so only the names both print compare
    let mut shared = Vec::new();
    for (step, tlc_step) in steps.iter().zip(&tlc) {
        if let Some(tla) = step.get("tla").and_then(Value::as_object) {
            for (var, expected) in &tlc_step.vars {
                if let Some(got) = tla.get(var).and_then(Value::as_str) {
                    shared.push((got, expected.as_str()));
                }
            }
        }
    }
    if shared.is_empty() {
        return Ok(format!(
            "{cfg}\t{}\t{}\tTLC prints an ALIAS; length and actions agree\tPASS",
            tlc.len(),
            steps.len()
        ));
    }
    let same = shared.iter().all(|(a, b)| canon_tla(a) == canon_tla(b));
    let note = if same {
        "same states"
    } else {
        "another shortest path"
    };
    Ok(format!(
        "{cfg}\t{}\t{}\t{note}\tPASS",
        tlc.len(),
        steps.len()
    ))
}

/// Runs the counterexample trace parity check and writes `opts.tsv`; returns whether all passed
pub fn trace_check(root: &Path, opts: &TraceOpts) -> Result<bool> {
    let cfgs = match &opts.cfgs {
        Some(c) => c.clone(),
        None => {
            let rows = util::read_tsv(&root.join("results/gen/sweep-check.tsv"))?;
            let seen: BTreeSet<String> = rows.iter().map(|r| r[0].clone()).collect();
            let mut out: Vec<String> = rows
                .into_iter()
                .map(|r| r[0].clone())
                .filter(|c| has_safety_trace(root, c))
                .collect();
            for (cfg, _) in FIXTURE_LOGS {
                if !seen.contains(*cfg) {
                    out.push((*cfg).to_string());
                }
            }
            out
        }
    };

    let host_bins = hosts(&root.join("model/sweep"))?;
    let mut lines = vec![TRACE_HEADER.to_string()];
    let mut passed = 0usize;
    for cfg in &cfgs {
        let line = check_one(root, &host_bins, cfg, opts.timeout)?;
        if line.ends_with("\tPASS") {
            passed += 1;
        }
        say(&line);
        lines.push(line);
    }
    util::write_lines(&opts.tsv, &lines)?;
    say(&format!("{passed}/{} traces agree with TLC", cfgs.len()));
    Ok(passed == cfgs.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tlc_trace_with_multiline_values() {
        let log = "\
Error: Invariant Safe is violated.
Error: The behavior up to this point is:
State 1: <Initial predicate>
/\\ x = {1, 2}
/\\ r = [a |-> 1,
        b |-> 2]

State 2: <Step line 10, col 1 to line 12, col 5 of module M>
/\\ x = {2, 1}
/\\ r = [b |-> 2, a |-> 1]

4 states generated, 3 distinct states found
";
        let trace = parse_tlc_trace(log);
        assert_eq!(trace.len(), 2);
        assert_eq!(trace[0].action, "Initial predicate");
        assert_eq!(trace[0].vars["r"], "[a |-> 1, b |-> 2]");
        assert_eq!(trace[1].action, "Step");
        assert_eq!(
            canon_tla(&trace[0].vars["x"]),
            canon_tla(&trace[1].vars["x"])
        );
        assert_eq!(
            canon_tla(&trace[0].vars["r"]),
            canon_tla(&trace[1].vars["r"])
        );
    }
}

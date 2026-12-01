//! How a check ended, parsed once from the generator's and the runner's output into types
//! that the report and the exit code read

use serde::Serialize;
use serde_json::Value;

/// The search's totals, as TLC reports them
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Stats {
    pub init: u64,
    pub distinct: u64,
    /// Every state Next generated, TLC's "states generated"
    pub generated: u64,
    pub depth: u64,
    pub widest_level: u64,
    /// Search time, without setup or compilation
    pub seconds: f64,
    pub distinct_per_s: f64,
    pub generated_per_s: f64,
}

/// The result of a check
#[derive(Clone, Debug)]
pub enum Verdict {
    /// Every reachable state satisfies every invariant and property
    Passed(Stats),
    /// A reachable state violates the named invariant or `[]P` property
    Violated { property: String },
    /// A reachable state has no successor and the cfg checks deadlock
    Deadlock,
    /// TLC would stop with an error here too
    Error(EvalError),
    /// The check could not run to an answer
    Stopped(Stop),
    /// `--build-only`: the runner is compiled and cached, and no search ran
    Built,
}

#[derive(Clone, Debug)]
pub enum EvalError {
    /// An ASSUME is false, or cannot be evaluated where TLC requires it
    Assumption(String),
    /// Evaluating the named invariant raised an error, such as a failed Assert
    Invariant(String),
    /// A value fell outside the state encoding, or an action's evaluation failed before its
    /// guards were checked; `Some` names the invariant being evaluated
    EncodingOverflow(Option<String>),
}

/// Why a check stopped without a verdict
#[derive(Clone, Debug)]
pub struct Stop {
    pub kind: StopKind,
    pub message: String,
    pub hint: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StopKind {
    /// Bad arguments or missing input files
    Usage,
    /// The generator refused the spec, usually naming an unsupported construct
    Generation,
    /// Compiling the runner or the GPU kernels failed
    Build,
    /// `--gpu` without a usable GPU or cuda-oxide toolchain
    GpuUnavailable,
    /// The fingerprint table, frontier or compact set filled up
    Capacity,
    /// The runner failed in a way the CLI does not recognise
    Runner,
}

impl Stop {
    pub fn new(kind: StopKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        if let Some(h) = &self.hint {
            write!(f, " ({h})")?;
        }
        Ok(())
    }
}

impl Verdict {
    /// TLC 1.8.0's exit code for this result (`EC.ExitStatus`), and 1 when the check never
    /// reached one
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Passed(_) | Self::Built => 0,
            Self::Error(EvalError::Assumption(_)) => 10,
            Self::Deadlock => 11,
            Self::Violated { .. } => 12,
            // TLC's "Evaluating invariant X failed"
            Self::Error(EvalError::Invariant(_) | EvalError::EncodingOverflow(Some(_))) => 76,
            // TLC's exit for an error raised while computing a successor
            Self::Error(EvalError::EncodingOverflow(None)) => 75,
            Self::Stopped(_) => 1,
        }
    }

    /// The `result` field of the JSON report
    pub fn label(&self) -> &'static str {
        match self {
            Self::Passed(_) => "ok",
            Self::Violated { .. } => "violation",
            Self::Deadlock => "deadlock",
            Self::Error(_) => "error",
            Self::Stopped(_) => "stopped",
            Self::Built => "built",
        }
    }
}

impl From<Stop> for Verdict {
    fn from(s: Stop) -> Self {
        Self::Stopped(s)
    }
}

/// Removes ANSI escape sequences, which color-eyre writes even into a pipe
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            // parameters and intermediates, then one final byte in @..~
            for d in chars.by_ref() {
                if ('@'..='~').contains(&d) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// A color-eyre report on stderr split into what the program printed before it and the
/// error's message chain, outermost first
#[derive(Debug, Default)]
pub struct EyreReport {
    pub before: Vec<String>,
    pub chain: Vec<String>,
}

impl EyreReport {
    pub fn parse(stderr: &str) -> Self {
        let text = strip_ansi(stderr);
        let lines: Vec<&str> = text.lines().collect();
        let Some(at) = lines.iter().position(|l| l.starts_with("Error:")) else {
            // a panic or a crash: keep the tail as the message
            let tail: Vec<String> = lines
                .iter()
                .rev()
                .filter(|l| !l.trim().is_empty())
                .take(3)
                .map(|l| l.trim().to_string())
                .collect();
            return Self {
                before: Vec::new(),
                chain: tail.into_iter().rev().collect(),
            };
        };

        let before = lines[..at].iter().map(|l| l.to_string()).collect();
        let mut chain = Vec::new();
        let inline = lines[at]["Error:".len()..].trim();
        if !inline.is_empty() {
            chain.push(inline.to_string());
        }
        for l in &lines[at + 1..] {
            let t = l.trim();
            if t.is_empty() || t == "Location:" {
                if chain.is_empty() {
                    continue;
                }
                break;
            }
            // `   0: message`; a message continued over lines has no number
            match t
                .split_once(": ")
                .filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
            {
                Some((_, msg)) => chain.push(msg.to_string()),
                None => match chain.last_mut() {
                    Some(last) => {
                        last.push(' ');
                        last.push_str(t);
                    }
                    None => chain.push(t.to_string()),
                },
            }
        }
        Self { before, chain }
    }

    pub fn message(&self) -> String {
        if self.chain.is_empty() {
            "no error message".to_string()
        } else {
            self.chain.join(": ")
        }
    }
}

/// The verdict of a failed generator run
pub fn parse_generator_failure(stderr: &str) -> Verdict {
    let report = EyreReport::parse(stderr);
    let msg = report.message();
    // check_assumes in gen/src/main.rs: `ASSUME n is false` or `ASSUME n: why` when TLC
    // requires every ASSUME to evaluate
    if msg.starts_with("ASSUME ") {
        return Verdict::Error(EvalError::Assumption(msg));
    }

    let hint = if msg.contains("not found") && msg.contains("module") {
        Some("pass the directory holding it with --lib, such as CommunityModules/modules")
    } else if msg.contains("liveness") || msg.contains("fairness") || msg.contains("PROPERTY") {
        Some("rerun with --skip-liveness to check safety only")
    } else {
        None
    };
    let stop = Stop::new(StopKind::Generation, msg);
    Verdict::Stopped(match hint {
        Some(h) => stop.with_hint(h),
        None => stop,
    })
}

/// What the runner printed: its verdict, the raw JSON summary when it finished, and the
/// lines it wrote to stderr before any error, such as level progress
#[derive(Debug)]
pub struct RunnerOutcome {
    pub verdict: Verdict,
    pub raw: Option<Value>,
    pub log: Vec<String>,
}

/// Parses the host driver's output: one JSON object on stdout on success, and on failure a
/// color-eyre report whose message is `checker error: <errors>` (host/src/main.rs `check_err_inv`)
pub fn parse_runner(success: bool, stdout: &str, stderr: &str) -> RunnerOutcome {
    if success {
        let raw = stdout
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .and_then(|l| serde_json::from_str::<Value>(l).ok());
        let log = strip_ansi(stderr).lines().map(str::to_string).collect();
        return match raw.as_ref().and_then(stats_of) {
            Some(stats) => RunnerOutcome {
                verdict: Verdict::Passed(stats),
                raw,
                log,
            },
            None => RunnerOutcome {
                verdict: Stop::new(
                    StopKind::Runner,
                    format!("the runner printed no summary: {}", stdout.trim()),
                )
                .into(),
                raw,
                log,
            },
        };
    }

    let report = EyreReport::parse(stderr);
    let msg = report.message();
    let verdict = match msg.split_once("checker error: ") {
        Some((_, errs)) => checker_errors(errs),
        None => Stop::new(StopKind::Runner, msg).into(),
    };
    RunnerOutcome {
        verdict,
        raw: None,
        log: report.before,
    }
}

fn stats_of(v: &Value) -> Option<Stats> {
    let u = |k: &str| v.get(k).and_then(Value::as_u64);
    let f = |k: &str| v.get(k).and_then(Value::as_f64);
    Some(Stats {
        init: u("init")?,
        distinct: u("distinct")?,
        generated: u("generated_all")?,
        depth: u("depth")?,
        widest_level: u("widest_level").unwrap_or(0),
        seconds: f("seconds")?,
        distinct_per_s: f("distinct_per_s").unwrap_or(0.0),
        generated_per_s: f("generated_per_s").unwrap_or(0.0),
    })
}

/// One error the drivers report in a `checker error:` list
#[derive(Debug, PartialEq)]
enum CheckerError {
    Violated(String),
    EvalError(String),
    Overflow(Option<String>),
    Deadlock,
    Capacity(String),
    Other(String),
}

/// The verdict for the comma-separated errors a level raised. A violation outranks the
/// other errors of its level, as TLC stops at the first state it checks
fn checker_errors(errs: &str) -> Verdict {
    // the compact set's message carries commas of its own and comes alone
    if errs.starts_with("compact set full") {
        return Stop::new(StopKind::Capacity, errs.trim())
            .with_hint("raise --compact")
            .into();
    }

    let mut parsed: Vec<CheckerError> = Vec::new();
    for part in errs.split(", ") {
        let part = part.trim();
        let e = if let Some(n) = part.strip_prefix("invariant violated: ") {
            CheckerError::Violated(n.to_string())
        } else if let Some(n) = part.strip_prefix("error evaluating invariant ") {
            CheckerError::EvalError(n.to_string())
        } else if let Some(n) = part.strip_prefix("encoding overflow in invariant ") {
            CheckerError::Overflow(Some(n.to_string()))
        } else if part == "encoding overflow" {
            CheckerError::Overflow(None)
        } else if part == "deadlock" {
            CheckerError::Deadlock
        } else if matches!(part, "table full" | "frontier full" | "compact set full") {
            CheckerError::Capacity(part.to_string())
        } else {
            CheckerError::Other(part.to_string())
        };
        parsed.push(e);
    }

    let find = |f: fn(&CheckerError) -> bool| parsed.iter().find(|e| f(e));
    if let Some(CheckerError::Violated(n)) = find(|e| matches!(e, CheckerError::Violated(_))) {
        return Verdict::Violated {
            property: n.clone(),
        };
    }
    if let Some(CheckerError::EvalError(n)) = find(|e| matches!(e, CheckerError::EvalError(_))) {
        return Verdict::Error(EvalError::Invariant(n.clone()));
    }
    if let Some(CheckerError::Overflow(n)) = find(|e| matches!(e, CheckerError::Overflow(_))) {
        return Verdict::Error(EvalError::EncodingOverflow(n.clone()));
    }
    if find(|e| matches!(e, CheckerError::Deadlock)).is_some() {
        return Verdict::Deadlock;
    }
    if let Some(CheckerError::Capacity(what)) = find(|e| matches!(e, CheckerError::Capacity(_))) {
        let hint = if what == "frontier full" {
            "the GPU frontier filled; check with --cpu or a smaller model"
        } else {
            "raise --slots or use --compact"
        };
        return Stop::new(StopKind::Capacity, what.clone())
            .with_hint(hint)
            .into();
    }
    Stop::new(StopKind::Runner, format!("checker error: {errs}")).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_color_eyre_reports() {
        let stderr = "level 1\nError: \n   0: \u{1b}[91mchecker error: invariant violated: NotSolved, deadlock\u{1b}[0m\n\nLocation:\n   host/src/main.rs:239\n";
        let out = parse_runner(false, "", stderr);
        assert!(
            matches!(out.verdict, Verdict::Violated { ref property } if property == "NotSolved")
        );
        assert_eq!(out.log, vec!["level 1".to_string()]);

        let stderr_gen = "Error: \n   0: \u{1b}[91mASSUME 1 is false\u{1b}[0m\n\nLocation:\n   gen/src/main.rs:294\n";
        assert!(
            matches!(parse_generator_failure(stderr_gen), Verdict::Error(EvalError::Assumption(ref m)) if m == "ASSUME 1 is false")
        );
    }

    #[test]
    fn ranks_errors_of_one_level() {
        assert!(matches!(
            checker_errors("deadlock, encoding overflow"),
            Verdict::Error(EvalError::EncodingOverflow(None))
        ));
        assert!(
            matches!(checker_errors("error evaluating invariant Inv"), Verdict::Error(EvalError::Invariant(ref n)) if n == "Inv")
        );
        assert!(matches!(checker_errors("deadlock"), Verdict::Deadlock));
        let full = checker_errors(
            "compact set full at depth 3: 5 states found no entry with 10 of 12 held (load 0.8333, 1 buckets of 12)",
        );
        assert!(matches!(
            full,
            Verdict::Stopped(Stop {
                kind: StopKind::Capacity,
                ..
            })
        ));
        assert_eq!(full.exit_code(), 1);
    }
}

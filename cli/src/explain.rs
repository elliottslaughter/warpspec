//! `--tlc-ints`: a counterexample that ends in TLC's integer overflow, reported as TLC
//! reports it
//!
//! Every backend raises one flag for a successor it cannot build, whether a value fell
//! outside the state encoding or evaluating the action raised an error, and one for an error
//! evaluating an invariant, without saying which error. After the check, the generator
//! stages Next, or the invariant, over the counterexample's last state as constants
//! (`tla-gpu-gen --explain-error`, see gen/src/explain.rs), where each of TLC's errors is
//! raised with TLC's text. When that is TLC's integer overflow, the verdict becomes it, with
//! TLC's message and exit code, so a trace that any backend found is reported the same way.
//! Anything else, or a state the generator cannot decide, keeps the verdict the run gave

use std::path::PathBuf;

use serde_json::{Value, json};

use crate::cache::Cache;
use crate::generator::{self, GenFlags};
use crate::outcome::{EvalError, IntError, OverflowAt, OverflowSite, Verdict};
use crate::report::{Draft, describe};

/// Everything explaining a failed check needs, from the check that failed
pub struct ExplainRun {
    pub gen_bin: PathBuf,
    pub spec: PathBuf,
    pub cfg: PathBuf,
    pub flags: GenFlags,
    pub bundled: PathBuf,
    pub cache: Cache,
}

/// Where the check failed, for the generator's request
enum Site {
    Next { action: Option<String> },
    Invariant(String),
}

/// Rewrites `verdict`, and the trace's heading in `draft`, as TLC's integer overflow when that
/// is the error TLC raises at the trace's last state
pub fn apply(run: &ExplainRun, draft: &mut Draft, verdict: &mut Verdict) {
    let site = match &*verdict {
        Verdict::Error(EvalError::EncodingOverflow(OverflowSite::Next { action })) => Site::Next {
            action: action.clone(),
        },
        Verdict::Error(EvalError::Invariant(n)) => Site::Invariant(n.clone()),
        _ => return,
    };
    let Some(steps) = draft.trace.as_ref().and_then(Value::as_array) else {
        return;
    };
    let (Some(last), initial) = (steps.last(), steps.len() == 1) else {
        return;
    };
    // the trace starts at the initial state, TLC's level 1
    let level = steps.len();
    let request = match &site {
        Site::Next { .. } => json!({ "state": last["tla"], "level": level, "site": "next" }),
        Site::Invariant(n) => {
            json!({ "state": last["tla"], "level": level, "site": "invariant", "invariant": n })
        }
    };
    let found = match evaluate(run, &request) {
        Ok(v) => v,
        Err(e) => {
            draft.notes.push(format!(
                "--tlc-ints could not tell whether the trace ends in TLC's integer overflow: {e}"
            ));
            return;
        }
    };
    let Some(error) = found["error"].as_str().and_then(IntError::parse) else {
        if let Some(r) = found["refused"].as_str() {
            draft.notes.push(format!(
                "--tlc-ints could not tell whether the trace ends in TLC's integer overflow: {r}"
            ));
        }
        return;
    };
    let at = match site {
        Site::Next { action } => OverflowAt::Next { action },
        Site::Invariant(name) => OverflowAt::Invariant { name, initial },
    };
    *verdict = Verdict::Error(EvalError::Int { at, error });
    // the runner's heading names the flag it raised; TLC's names the overflow
    if let Some(t) = &mut draft.trace_text {
        let rest = t.split_once('\n').map(|(_, r)| r).unwrap_or_default();
        *t = format!("{}\n{rest}", describe(verdict));
    }
}

/// The generator's answer to `request`
fn evaluate(run: &ExplainRun, request: &Value) -> Result<Value, String> {
    let scratch = run.cache.scratch("explain").map_err(|e| format!("{e:#}"))?;
    let input = scratch.path().join("state.json");
    let out = scratch.path().join("explained.json");
    std::fs::write(&input, request.to_string())
        .map_err(|e| format!("write {}: {e}", input.display()))?;
    generator::explain_error(
        &run.gen_bin,
        &run.spec,
        &run.cfg,
        &run.flags,
        &run.bundled,
        &input,
        &out,
    )?;
    let text = std::fs::read_to_string(&out).map_err(|e| format!("read {}: {e}", out.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("the generator's answer: {e}"))
}

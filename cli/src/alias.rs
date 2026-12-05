//! The cfg's `ALIAS`: every counterexample a check printed, rewritten through it
//!
//! Every backend's trace ends up in the report as JSON steps, each with its variables as TLA+
//! text, and as TLC's text. The generator folds the ALIAS over those states
//! (`tla-gpu-gen --eval-alias`, see gen/src/alias.rs) in one run after the check, so a trace
//! the CPU runner, the Cranelift JIT, Metal or CUDA found is aliased the same way. Each step's
//! `tla` and `vars` then hold the ALIAS's fields, its `unaliased` the state's variables, and
//! each state's lines in the text are the ALIAS's
//!
//! Each state steps to the next one in its trace for the ALIAS's primed variables, as TLC
//! evaluates it: the last state of a safety trace or of a stuttering lasso steps to itself,
//! and the last state of a lasso's cycle steps back to the state the cycle returns to

use std::path::Path;

use serde_json::{Value, json};

use crate::generator::{After, AfterCheck, EvalFailure};
use crate::outcome::{Stop, Verdict};
use crate::report::Draft;

/// What the report says about the ALIAS
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AliasReport {
    /// The operator the cfg names
    pub name: String,
    /// Why the traces, or some of their states, could not be printed through it, which
    /// leaves those unaliased
    pub error: Option<String>,
    /// States TLC prints unaliased too: an error evaluating the ALIAS, or a value that is no
    /// record
    pub warnings: Vec<String>,
}

impl AliasReport {
    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "error": self.error, "warnings": self.warnings })
    }
}

/// Everything rewriting the traces needs, from the check that printed them
pub struct AliasRun {
    pub name: String,
    pub check: AfterCheck,
}

/// The ALIAS the cfg at `path` names, if any; a cfg that does not parse names none here, and
/// the generator reports why
pub fn configured(path: &Path) -> Option<String> {
    warpspec_syntax::cfg::parse_file(path)
        .ok()?
        .alias
        .map(|n| n.as_str().to_string())
}

/// The states and steps the generator aliases: `{"states": [tla], "steps": [[i, next,
/// first]]}`, `first` the first state of `i`'s trace, where TLCExt's `Trace` starts
#[derive(Default)]
struct Request {
    states: Vec<Value>,
    steps: Vec<[usize; 3]>,
}

impl Request {
    /// The steps of one trace, its last state stepping to the state `last_next` indexes in
    /// it, or to itself
    fn behavior(&mut self, steps: &[&Value], last_next: Option<usize>) {
        let base = self.states.len();
        for s in steps {
            self.states
                .push(s.get("tla").cloned().unwrap_or(Value::Null));
        }
        let n = steps.len();
        for i in 0..n {
            let next = if i + 1 < n {
                i + 1
            } else {
                last_next.filter(|&j| j < n).unwrap_or(i)
            };
            self.steps.push([base + i, base + next, base]);
        }
    }
}

/// A safety trace's steps
fn trace_steps(t: &Value) -> Vec<&Value> {
    t.as_array().map(|a| a.iter().collect()).unwrap_or_default()
}

/// A lasso's steps, stem then cycle, and the index the last one steps back to
fn lasso_steps(l: &Value) -> (Vec<&Value>, Option<usize>) {
    let part = |k: &str| l.get(k).and_then(Value::as_array).into_iter().flatten();
    let steps: Vec<&Value> = part("stem").chain(part("cycle")).collect();
    let back = &l["back_to"];
    let next = (back["action"] != "Stuttering")
        .then(|| back["state"].as_u64())
        .flatten()
        .and_then(|k| usize::try_from(k).ok()?.checked_sub(1));
    (steps, next)
}

/// Why a state prints its variables instead of the ALIAS's fields
#[derive(PartialEq)]
enum Why {
    /// Evaluating the ALIAS failed with this message, as TLC reports
    Failed(String),
    /// The ALIAS is no record, which TLC prints unaliased too
    NotRecord,
    /// The generator cannot fold the ALIAS on the state, for this reason, where TLC would
    Refused(String),
}

/// States TLC prints unaliased for one reason, by number
struct Unaliased {
    why: Why,
    states: Vec<u64>,
}

/// The warnings for the states TLC prints unaliased too, one per reason, and the error for
/// those the generator could not alias, if any
fn findings(name: &str, found: Vec<Unaliased>) -> (Vec<String>, Option<String>) {
    let mut warnings = Vec::new();
    let mut errors = Vec::new();
    for u in found {
        let one = u.states.len() == 1;
        let states = u
            .states
            .iter()
            .map(u64::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let (on, print) = if one {
            ("state", "that state prints its")
        } else {
            ("states", "those states print their")
        };
        match u.why {
            Why::Failed(m) => warnings.push(format!(
                "ALIAS {name} failed to evaluate on {on} {states} ({m}); as TLC does, {print} variables and _ALIASEvalError"
            )),
            Why::NotRecord => warnings.push(format!(
                "ALIAS {name} is no record on {on} {states}; as TLC does, {print} variables"
            )),
            Why::Refused(m) => errors.push(format!("{m}; on {on} {states}, {print} variables")),
        }
    }
    (warnings, (!errors.is_empty()).then(|| errors.join(". ")))
}

/// Rewrites every trace in `draft` and `verdict` through the ALIAS; stops when the check's
/// generator can no longer evaluate it
pub fn apply(run: &AliasRun, draft: &mut Draft, verdict: &mut Verdict) -> Result<(), Stop> {
    let mut report = AliasReport {
        name: run.name.clone(),
        ..AliasReport::default()
    };
    let mut req = Request::default();
    if let Some(t) = &draft.trace {
        req.behavior(&trace_steps(t), None);
    }
    if let Some(l) = &draft.lasso_trace {
        let (steps, next) = lasso_steps(l);
        req.behavior(&steps, next);
    }
    if let Verdict::Violations { found, .. } = &*verdict {
        for f in found.all() {
            if let Some(t) = &f.trace {
                req.behavior(&trace_steps(t), None);
            }
        }
    }
    if !req.steps.is_empty() {
        match evaluate(run, &req) {
            Ok(results) => {
                // a trace is aliased whole or not at all
                let saved = (
                    draft.trace.clone(),
                    draft.lasso_trace.clone(),
                    draft.trace_text.clone(),
                    verdict.clone(),
                );
                let mut found = Vec::new();
                match rewrite_all(draft, verdict, &results, &mut found) {
                    Ok(()) => (report.warnings, report.error) = findings(&run.name, found),
                    Err(e) => {
                        (draft.trace, draft.lasso_trace, draft.trace_text, *verdict) = saved;
                        report.error = Some(format!(
                            "ALIAS {} could not be applied to the trace: {e}; the trace prints the states' variables",
                            run.name
                        ));
                    }
                }
            }
            Err(EvalFailure::Generator(stop)) => return Err(stop),
            Err(EvalFailure::Failed(e)) => {
                report.error = Some(format!("{e}; the trace prints the states' variables"));
            }
        }
    }
    draft.alias = Some(report);
    Ok(())
}

/// The generator's aliased steps, one per step of `req`
fn evaluate(run: &AliasRun, req: &Request) -> Result<Vec<Value>, EvalFailure> {
    let scratch = run
        .check
        .cache
        .scratch("alias")
        .map_err(|e| format!("ALIAS {}: {e:#}", run.name))?;
    let input = scratch.path().join("states.json");
    let out = scratch.path().join("aliased.json");
    let body = json!({ "states": req.states, "steps": req.steps });
    std::fs::write(&input, body.to_string())
        .map_err(|e| format!("ALIAS {}: write {}: {e}", run.name, input.display()))?;
    run.check.eval(After::Alias, &input, &out)?;
    let text = std::fs::read_to_string(&out)
        .map_err(|e| format!("ALIAS {}: read {}: {e}", run.name, out.display()))?;
    let v: Value = serde_json::from_str(&text)
        .map_err(|e| format!("ALIAS {}: the generator's output: {e}", run.name))?;
    let steps = v["steps"].as_array().cloned().unwrap_or_default();
    if steps.len() != req.steps.len() {
        return Err(format!(
            "ALIAS {}: the generator aliased {} states of {}",
            run.name,
            steps.len(),
            req.steps.len()
        )
        .into());
    }
    Ok(steps)
}

/// Puts `results` into every trace, in the order `apply` asked for them
fn rewrite_all(
    draft: &mut Draft,
    verdict: &mut Verdict,
    results: &[Value],
    found: &mut Vec<Unaliased>,
) -> Result<(), String> {
    let mut at = 0;
    let lasso = draft.lasso_trace.is_some();
    if let Some(t) = draft.trace.as_mut() {
        let blocks = rewrite_steps(
            t.as_array_mut().into_iter().flatten(),
            results,
            &mut at,
            found,
        );
        if !lasso {
            rewrite_text(&mut draft.trace_text, &blocks)?;
        }
    }
    if let Some(Value::Object(l)) = draft.lasso_trace.as_mut() {
        let mut blocks = Vec::new();
        for k in ["stem", "cycle"] {
            let steps = l
                .get_mut(k)
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten();
            blocks.extend(rewrite_steps(steps, results, &mut at, found));
        }
        rewrite_text(&mut draft.trace_text, &blocks)?;
    }
    if let Verdict::Violations { found: v, .. } = verdict {
        for f in v.all_mut() {
            if let Some(t) = f.trace.as_mut() {
                let blocks = rewrite_steps(
                    t.as_array_mut().into_iter().flatten(),
                    results,
                    &mut at,
                    found,
                );
                rewrite_text(&mut f.trace_text, &blocks)?;
            }
        }
    }
    Ok(())
}

/// Each step's JSON through its result, returning each state's text
fn rewrite_steps<'v>(
    steps: impl Iterator<Item = &'v mut Value>,
    results: &[Value],
    at: &mut usize,
    found: &mut Vec<Unaliased>,
) -> Vec<String> {
    let mut blocks = Vec::new();
    for step in steps {
        let r = &results[*at];
        *at += 1;
        let number = step["state"].as_u64().unwrap_or(0);
        let unaliased = json!({ "tla": step["tla"].take(), "vars": step["vars"].take() });
        step["tla"] = r["tla"].clone();
        step["vars"] = r["vars"].clone();
        step["unaliased"] = unaliased;
        let why = match r["kind"].as_str() {
            Some("eval_error") => Some(Why::Failed(
                r["message"].as_str().unwrap_or_default().to_string(),
            )),
            Some("not_record") => Some(Why::NotRecord),
            Some("refused") => Some(Why::Refused(
                r["message"].as_str().unwrap_or_default().to_string(),
            )),
            _ => None,
        };
        if let Some(why) = why {
            match found.iter_mut().find(|u| u.why == why) {
                Some(u) => u.states.push(number),
                None => found.push(Unaliased {
                    why,
                    states: vec![number],
                }),
            }
        }
        blocks.push(r["text"].as_str().unwrap_or_default().to_string());
    }
    blocks
}

/// Replaces the variable lines of each state in TLC's text with `blocks`, in order: the lines
/// after `State n: <...>`, or after the line ending `by the initial state:`, up to and with
/// the blank line that ends them. TLC prints a state as its text and a newline, so the lines
/// of the default form end in a blank line and a `_format` without `%n` in none. The text
/// ends where it did: after its last state's last line, without the newline the report
/// prints after it, so a `_format` that ends in more than one `%n` keeps the rest
fn rewrite_text(text: &mut Option<String>, blocks: &[String]) -> Result<(), String> {
    let Some(t) = text.as_ref() else {
        return Ok(());
    };
    let mut out = String::new();
    let mut lines = t.lines().peekable();
    let mut next = blocks.iter();
    let mut last_block = None;
    while let Some(line) = lines.next() {
        out.push_str(line);
        out.push('\n');
        last_block = None;
        let header = (line.starts_with("State ") && line.contains(": <"))
            || line.ends_with(" by the initial state:");
        if !header {
            continue;
        }
        let block = next
            .next()
            .ok_or("the text prints more states than the trace holds")?;
        while lines.next_if(|l| !l.is_empty()).is_some() {}
        lines.next_if(|l| l.is_empty());
        out.push_str(block);
        out.push('\n');
        last_block = Some(block);
    }
    if next.next().is_some() {
        return Err("the text prints fewer states than the trace holds".to_string());
    }
    // the newline after the last line or state, then the one ending that state's last line
    out.pop();
    if last_block.is_some_and(|b| b.ends_with('\n')) {
        out.pop();
    }
    if t.ends_with('\n') {
        out.push('\n');
    }
    *text = Some(out);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lasso_last_state_steps_back_to_the_cycle() {
        let l = json!({
            "stem": [{"state": 1, "tla": {"x": "0"}}],
            "cycle": [{"state": 2, "tla": {"x": "1"}}, {"state": 3, "tla": {"x": "2"}}],
            "back_to": {"state": 2, "action": "Next", "slot": 0},
        });
        let (steps, next) = lasso_steps(&l);
        let mut req = Request::default();
        req.behavior(&steps, next);
        assert_eq!(req.steps, vec![[0, 1, 0], [1, 2, 0], [2, 1, 0]]);

        let stutter = json!({
            "stem": [],
            "cycle": [{"state": 1, "tla": {"x": "0"}}],
            "back_to": {"state": 1, "action": "Stuttering"},
        });
        let (steps, next) = lasso_steps(&stutter);
        req.behavior(&steps, next);
        // the safety trace and the stuttering state step to themselves at the end
        assert_eq!(req.steps[3], [3, 3, 3]);
        req.behavior(&trace_steps(&json!([{"tla": {}}, {"tla": {}}])), None);
        assert_eq!(req.steps[4..], [[4, 5, 4], [5, 5, 4]]);
    }

    #[test]
    fn text_blocks_are_replaced_in_order() {
        let mut text = Some(
            "Error: Invariant Inv is violated.\nError: The behavior up to this point is:\nState 1: <Initial predicate>\n/\\ x = 0\n/\\ y = 0\n\nState 2: <Inc>\n/\\ x = 1\n/\\ y = 0".to_string(),
        );
        rewrite_text(
            &mut text,
            &["s = 0\n".to_string(), "/\\ s = 1\n/\\ n = 2\n".to_string()],
        )
        .unwrap();
        assert_eq!(
            text.as_deref(),
            Some(
                "Error: Invariant Inv is violated.\nError: The behavior up to this point is:\nState 1: <Initial predicate>\ns = 0\n\nState 2: <Inc>\n/\\ s = 1\n/\\ n = 2"
            )
        );

        let mut init =
            Some("Error: Invariant Inv is violated by the initial state:\nx = 0".to_string());
        rewrite_text(&mut init, &["a = 1\n".to_string()]).unwrap();
        assert_eq!(
            init.as_deref(),
            Some("Error: Invariant Inv is violated by the initial state:\na = 1")
        );

        let mut lasso = Some(
            "Error: Temporal property Live was violated.\n\nError: The following behavior constitutes a counter-example:\n\nState 1: <Initial predicate>\nx = 0\n\nState 2: Stuttering".to_string(),
        );
        rewrite_text(&mut lasso, &["/\\ x = 0\n/\\ nx = 0\n".to_string()]).unwrap();
        assert!(
            lasso
                .unwrap()
                .ends_with("/\\ x = 0\n/\\ nx = 0\n\nState 2: Stuttering")
        );

        // a _format without %n runs into the next state's header, as in TLC
        let mut line = Some(
            "State 1: <Initial predicate>\n/\\ x = 0\n/\\ y = 0\n\nState 2: <Inc>\n/\\ x = 1\n/\\ y = 0"
                .to_string(),
        );
        rewrite_text(&mut line, &["x=0y=0".into(), "x=1y=0".into()]).unwrap();
        assert_eq!(
            line.as_deref(),
            Some("State 1: <Initial predicate>\nx=0y=0\nState 2: <Inc>\nx=1y=0")
        );

        // a _format's last %n of the last state is the newline the report prints after it,
        // and any before it stay
        let mut twice = Some("State 1: <Initial predicate>\nx = 0".to_string());
        rewrite_text(&mut twice, &["x=0\n\n".into()]).unwrap();
        assert_eq!(
            twice.as_deref(),
            Some("State 1: <Initial predicate>\nx=0\n")
        );

        let mut short = Some("State 1: <Initial predicate>\nx = 0".to_string());
        assert!(rewrite_text(&mut short, &[]).is_err());
        assert!(rewrite_text(&mut short, &["a\n".into(), "b\n".into()]).is_err());
    }
}

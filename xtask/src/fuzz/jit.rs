//! The `jit` check: the model warpspec generated for a spec, lowered through `warpspec-lir`
//! and compiled in-process by `warpspec-cranelift`, searched by its single-threaded
//! breadth-first search, against warpspec's rustc-built runner on the same `model.rs`
//!
//! Built only with xtask's `jit` feature, which brings in Cranelift

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use color_eyre::eyre::{Context, Result};
use warpspec_cranelift::CompiledModel;
use warpspec_cranelift::bfs::{self, Stop};

use super::adapter::one_line;
use super::oracle::{Outcome, Run, Stats, Unanswered};
use crate::util::{self, Waited};

/// Runs [`search`] in a child `xtask fuzz jit-check`: a stack overflow aborts the process
/// that hits it, which in-process would end the whole campaign rather than fault one spec
pub fn check(xtask: &Path, model_dir: &Path, timeout: Duration) -> Result<Run> {
    let mut cmd = Command::new(xtask);
    cmd.args(["fuzz", "jit-check"]).arg(model_dir);
    Ok(match util::capture(&mut cmd, Some(timeout))? {
        Waited::TimedOut => Run::new(
            Outcome::Unanswered(Unanswered::Timeout),
            "the JIT search timed out",
        ),
        Waited::Done(c) if c.status.success() => serde_json::from_str(&c.stdout)
            .wrap_err_with(|| format!("read jit-check's answer {:?}", c.stdout))?,
        Waited::Done(c) => Run::new(
            Outcome::Fault,
            format!(
                "the JIT check crashed ({}): {}",
                c.status,
                one_line(&util::tail_lines(&c.stderr, 5))
            ),
        ),
    })
}

/// Searches `<model_dir>/model.rs` with the Cranelift build of its entry points
pub fn search(model_dir: &Path) -> Run {
    let unanswered = |detail: String| Run {
        outcome: Outcome::Unanswered(Unanswered::Jit),
        stats: None,
        trace: None,
        violations: None,
        detail,
        model_dir: None,
    };
    let src = match std::fs::read_to_string(model_dir.join("model.rs")) {
        Ok(s) => s,
        Err(e) => return unanswered(format!("read model.rs: {e}")),
    };
    let model = match CompiledModel::from_source(&src) {
        Ok(m) => m,
        // the lowering covers a subset of what the generator emits
        Err(e) => return unanswered(e.to_string()),
    };
    let counts = match catch_unwind(AssertUnwindSafe(|| bfs::search(&model))) {
        Ok(c) => c,
        Err(_) => {
            return Run {
                outcome: Outcome::Fault,
                stats: None,
                trace: None,
                violations: None,
                detail: "the JIT search panicked".into(),
                model_dir: None,
            };
        }
    };
    let meta = model.meta();
    let outcome = match counts.stop {
        None => Outcome::Pass,
        Some(Stop::Deadlock) => Outcome::Deadlock,
        Some(Stop::Encoding) => Outcome::Unanswered(Unanswered::Encoding),
        Some(Stop::Invariant(code)) if code == meta.inv_eval_error => Outcome::EvalError,
        Some(Stop::Invariant(code)) if code == meta.inv_overflow => {
            Outcome::Unanswered(Unanswered::Encoding)
        }
        Some(Stop::Invariant(code)) => Outcome::Invariant(
            meta.invariant_names
                .get(code as usize - 1)
                .cloned()
                .unwrap_or_else(|| format!("#{code}")),
        ),
    };
    Run {
        outcome,
        stats: Some(Stats {
            distinct: counts.distinct,
            generated: counts.generated,
            depth: Some(counts.depth),
        }),
        trace: None,
        violations: None,
        detail: String::new(),
        model_dir: None,
    }
}

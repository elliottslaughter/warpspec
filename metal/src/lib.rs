//! The Metal backend of warpspec: breadth-first model checking on Apple silicon GPUs
//!
//! A model is MSL source (the generator's `--emit-msl` output, or a hand-written one) plus
//! [`ModelMeta`], the facts the host needs: words per state, Init's states, the invariants'
//! names and whether deadlock is checked. The host compiles the model together with
//! msl/prelude.metal and msl/bfs.metal in-process with `newLibraryWithSource`, so a check
//! needs neither rustc nor the Metal toolchain. When a search stops on a failure,
//! `trace::Tracer` runs msl/trace.metal over the same model to reconstruct the shortest
//! counterexample (`warpspec_trace::reconstruct`). The search and the tracer exist only on
//! macOS; elsewhere this crate is just the platform-independent metadata

use serde::{Deserialize, Serialize};

#[cfg(target_os = "macos")]
pub mod bfs;
#[cfg(target_os = "macos")]
pub mod compact;
#[cfg(target_os = "macos")]
pub mod runtime;
#[cfg(target_os = "macos")]
mod spill;
#[cfg(target_os = "macos")]
pub mod trace;

// model/cset.rs asks cuda-oxide to unroll its scan; nothing to do on the host
#[cfg(target_os = "macos")]
macro_rules! unroll_full {
    () => {};
}

/// The compact set's geometry, shared with the CPU and CUDA drivers; the host decodes a
/// flushed bucket with it, and msl/compact.metal hashes and packs as it does
#[cfg(target_os = "macos")]
#[path = "../../model/cset.rs"]
#[allow(dead_code)]
#[rustfmt::skip]
pub mod cset;

/// The physical memory available, shared with the CPU runner, which sizes `--spill-ram` by
/// default
#[cfg(target_os = "macos")]
#[path = "../../host/src/memory.rs"]
#[rustfmt::skip]
pub mod memory;

/// Types and helpers every model sees, after `#define WS_W <words>`
pub const PRELUDE: &str = include_str!("../msl/prelude.metal");
/// The BFS kernels, compiled after the model
pub const KERNELS: &str = include_str!("../msl/bfs.metal");
/// The counterexample kernels, compiled after a lowered model when a search stops on a failure
pub const TRACE_KERNELS: &str = include_str!("../msl/trace.metal");
/// The compact visited set's kernels, compiled after `KERNELS` for a `--compact` search only
pub const COMPACT_KERNELS: &str = include_str!("../msl/compact.metal");
/// The hand-ported EWD998 the runtime is checked against, with `EWD_N` defined
pub const GOLDEN_EWD998: &str = include_str!("../msl/golden_ewd998.metal");

/// What the host needs to know about a model besides its MSL
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelMeta {
    /// The model's name, for reports
    pub name: String,
    /// u64 words per state
    pub words: usize,
    /// Init's states that satisfy the CONSTRAINT, `words` words each
    pub init: Vec<u64>,
    /// Init's states as TLC counts them generated, before the CONSTRAINT
    pub init_generated: u64,
    pub check_deadlock: bool,
    /// The cfg's invariants, in the order `invariants_hold` numbers them from 1
    pub invariant_names: Vec<String>,
    /// Flags on an invariant code for an evaluation error, or a value outside the encoding
    pub inv_eval_error: u32,
    pub inv_overflow: u32,
    /// Whether the cfg's PROPERTIES need the liveness pass, which runs only on the CPU
    pub live: bool,
    /// Whether the cfg has a SYMMETRY, under which Init's states are seeded in order
    pub symmetry: bool,
}

/// A model ready to compile: its metadata, its MSL, and `#define`s placed before the prelude
#[derive(Clone, Debug)]
pub struct Model {
    pub meta: ModelMeta,
    pub msl: String,
    pub defines: Vec<(String, String)>,
}

impl Model {
    pub fn init_states(&self) -> usize {
        self.meta.init.len() / self.meta.words.max(1)
    }

    /// The whole MSL program: defines, prelude, model, kernels
    pub fn source(&self) -> String {
        self.program(KERNELS)
    }

    /// The program of the counterexample kernels, which need the generator's
    /// `traced_successors`
    pub fn trace_source(&self) -> String {
        self.program(TRACE_KERNELS)
    }

    fn program(&self, kernels: &str) -> String {
        let mut s = format!("#define WS_W {}\n", self.meta.words);
        for (k, v) in &self.defines {
            s.push_str(&format!("#define {k} {v}\n"));
        }
        s.push_str(PRELUDE);
        s.push('\n');
        s.push_str(&self.msl);
        s.push('\n');
        s.push_str(kernels);
        s
    }

    /// `source`, with the compact set's kernels after the BFS kernels
    pub fn compact_source(&self) -> String {
        let mut s = self.source();
        s.push('\n');
        s.push_str(COMPACT_KERNELS);
        s
    }
}

/// Why a search stopped before exhausting the state space: the kernels' error bits, and the
/// code of the first invariant that failed when one did
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub err: u64,
    pub inv: u32,
}

/// Why a state failed the invariants, from a nonzero `invariants_hold` code
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvFailure {
    Violated(String),
    EvalError(String),
    Overflow(String),
}

impl std::fmt::Display for InvFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Violated(n) => write!(f, "invariant violated: {n}"),
            Self::EvalError(n) => write!(f, "error evaluating invariant {n}"),
            Self::Overflow(n) => write!(f, "encoding overflow in invariant {n}"),
        }
    }
}

impl ModelMeta {
    /// The failure an `invariants_hold` code names, as host/src/generated.rs `InvFailure::parse`
    pub fn inv_failure(&self, code: u32) -> Option<InvFailure> {
        let i = code & !(self.inv_eval_error | self.inv_overflow);
        let name = (i as usize)
            .checked_sub(1)
            .and_then(|i| self.invariant_names.get(i))?
            .clone();
        Some(if code & self.inv_overflow != 0 {
            InvFailure::Overflow(name)
        } else if code & self.inv_eval_error != 0 {
            InvFailure::EvalError(name)
        } else {
            InvFailure::Violated(name)
        })
    }

    /// The runner's `checker error: ...` message for a stopped search, worded as the CPU and
    /// CUDA drivers word it (host/src/main.rs `err_message`), so the CLI ranks it the same way
    pub fn stop_message(&self, stop: &Stop) -> String {
        let inv = self
            .inv_failure(stop.inv)
            .map_or_else(|| "invariant violated".to_string(), |f| f.to_string());
        let names: [(u64, &str); 6] = [
            (1, &inv),
            (2, "frontier full"),
            (4, "encoding overflow"),
            (8, "table full"),
            (16, "deadlock"),
            (32, "compact set full"),
        ];
        let hit: Vec<&str> = names
            .iter()
            .filter(|(b, _)| stop.err & b != 0)
            .map(|(_, s)| *s)
            .collect();
        format!("checker error: {}", hit.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta() -> ModelMeta {
        ModelMeta {
            name: "m".into(),
            words: 1,
            init: vec![0],
            init_generated: 1,
            check_deadlock: true,
            invariant_names: vec!["TypeOK".into(), "Safe".into()],
            inv_eval_error: 1 << 30,
            inv_overflow: 1 << 29,
            live: false,
            symmetry: false,
        }
    }

    #[test]
    fn stop_messages_match_the_runner() {
        let m = meta();
        assert_eq!(
            m.stop_message(&Stop { err: 1, inv: 2 }),
            "checker error: invariant violated: Safe"
        );
        assert_eq!(
            m.stop_message(&Stop {
                err: 1 | 16,
                inv: 1 | (1 << 30)
            }),
            "checker error: error evaluating invariant TypeOK, deadlock"
        );
        assert_eq!(
            m.stop_message(&Stop { err: 4, inv: 0 }),
            "checker error: encoding overflow"
        );
        assert_eq!(
            m.stop_message(&Stop {
                err: 1,
                inv: 2 | (1 << 29)
            }),
            "checker error: encoding overflow in invariant Safe"
        );
    }
}

//! What a GPU backend's host needs to know about a lowered model besides its code: words
//! per state, Init's states, the invariants' names and how a stopped search reads. The
//! generator writes it as JSON beside the MSL or CUDA C++ it lowers, and the Metal and CUDA
//! hosts read it back

use serde::{Deserialize, Serialize};

/// What the host needs to know about a model besides its code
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
    /// The metadata of a lowered module, named `name` in reports
    pub fn new(name: &str, m: &crate::ir::Meta) -> Self {
        Self {
            name: name.to_string(),
            words: m.words as usize,
            init: m.init.clone(),
            init_generated: m.init_generated,
            check_deadlock: m.check_deadlock,
            invariant_names: m.invariant_names.clone(),
            inv_eval_error: m.inv_eval_error,
            inv_overflow: m.inv_overflow,
            live: m.live,
            symmetry: m.symmetry,
        }
    }

    pub fn init_states(&self) -> usize {
        self.init.len() / self.words.max(1)
    }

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

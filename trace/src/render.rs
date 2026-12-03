//! A counterexample as TLC prints it, and as the runner's JSON (host/src/trace.rs `render`)

use serde_json::{Value, json};

use crate::layout::Layout;
use crate::search::{Path, Target};
use crate::value::object;

/// How a state failed an invariant
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvKind {
    /// The invariant is false
    Violated,
    /// Evaluating it raised an error TLC raises too, such as a failed Assert
    EvalError,
    /// Evaluating it gave a value outside the state encoding
    Overflow,
}

/// What a trace leads to, as the run reported it
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The invariant `name` failed with invariant code `code`
    Invariant {
        code: u32,
        kind: InvKind,
        name: String,
    },
    Deadlock,
    /// Building a successor of the last state overflowed the encoding, in the slot that first
    /// did, when the model names one
    Overflow {
        slot: Option<u32>,
    },
}

impl Failure {
    /// The state the breadth-first trace search looks for, which has no target for a
    /// successor that overflowed
    pub fn target(&self) -> Option<Target> {
        match self {
            Failure::Invariant { code, .. } => Some(Target::Invariant(*code)),
            Failure::Deadlock => Some(Target::Deadlock),
            Failure::Overflow { .. } => None,
        }
    }

    /// The invariant code of the successor past a walk's last state that the trace ends on,
    /// for `label`
    pub fn end(&self) -> Option<u32> {
        match self {
            Failure::Invariant { code, .. } => Some(*code),
            Failure::Deadlock | Failure::Overflow { .. } => None,
        }
    }
}

/// A trace ready to print: TLC's text and the runner's JSON
/// (`{"violation": {"kind", "name"}, "trace": [step]}`)
#[derive(Clone, Debug, PartialEq)]
pub struct Rendered {
    pub text: String,
    pub json: Value,
}

/// `path`, decoded with `layout`, as TLC prints a counterexample and as JSON
pub fn render(layout: &Layout, path: &Path, failure: &Failure) -> Rendered {
    let n = path.states.len();
    let (kind, name, head) = match failure {
        Failure::Deadlock => ("deadlock", None, "Error: Deadlock reached.".to_string()),
        Failure::Overflow { slot: Some(k) } => {
            let a = layout.slot_name(*k);
            (
                "encoding overflow",
                Some(a),
                format!(
                    "Error: Encoding overflow computing a successor of state {n} with action {a}"
                ),
            )
        }
        Failure::Overflow { slot: None } => (
            "encoding overflow",
            None,
            format!("Error: Encoding overflow computing a successor of state {n}"),
        ),
        Failure::Invariant {
            kind: InvKind::Violated,
            name,
            ..
        } => (
            "invariant",
            Some(name.as_str()),
            format!("Error: Invariant {name} is violated"),
        ),
        Failure::Invariant {
            kind: InvKind::EvalError,
            name,
            ..
        } => (
            "invariant evaluation error",
            Some(name.as_str()),
            format!("Error: Evaluating invariant {name} failed"),
        ),
        Failure::Invariant {
            kind: InvKind::Overflow,
            name,
            ..
        } => (
            "invariant encoding overflow",
            Some(name.as_str()),
            format!("Error: Encoding overflow evaluating invariant {name}"),
        ),
    };
    let violated = matches!(
        failure,
        Failure::Invariant {
            kind: InvKind::Violated,
            ..
        }
    );
    let mut text = head;
    let mut steps = Vec::new();
    for (i, s) in path.states.iter().enumerate() {
        let slot = i.checked_sub(1).map(|j| path.slots[j]);
        let action = slot.map_or("Initial predicate", |k| layout.slot_name(k));
        // TLC words a false invariant on an initial state apart
        if violated && path.states.len() == 1 {
            text.push_str(" by the initial state:\n");
        } else {
            if i == 0 {
                text.push_str(if matches!(failure, Failure::Deadlock) {
                    "\n"
                } else {
                    ".\n"
                });
                text.push_str("Error: The behavior up to this point is:\n");
            }
            text.push_str(&format!("State {}: <{}>\n", i + 1, op_name(action)));
        }
        text.push_str(&layout.fmt_state(s));
        text.push_str("\n\n");
        steps.push(step_json(layout, s, i + 1, action, slot));
    }
    Rendered {
        text,
        json: json!({
            "trace": steps,
            "violation": {"kind": kind, "name": name},
        }),
    }
}

/// The operator an action names, as TLC 1.7 prints a step: `Send` for the call
/// `Send(p1,0)` a slot of TLC's split Next is named by
pub fn op_name(action: &str) -> &str {
    action.split_once('(').map_or(action, |(op, _)| op)
}

/// A step's `action`, its operator, and where the action is a call with constant arguments,
/// its `call`
pub(crate) fn action_fields(action: &str) -> Vec<(String, Value)> {
    let mut out = vec![("action".to_string(), json!(op_name(action)))];
    if action.contains('(') {
        out.push(("call".to_string(), json!(action)));
    }
    out
}

/// One decoded state as JSON, `number` counting from 1 as TLC does, with its keys sorted
pub(crate) fn step_json(
    layout: &Layout,
    s: &[u64],
    number: usize,
    action: &str,
    slot: Option<u32>,
) -> Value {
    let vars = layout.decode(s);
    let mut step = action_fields(action);
    step.extend([
        ("state".to_string(), json!(number)),
        (
            "tla".to_string(),
            object(vars.iter().map(|(n, v)| (n.to_string(), json!(v.to_tla())))),
        ),
        (
            "vars".to_string(),
            object(vars.iter().map(|(n, v)| (n.to_string(), v.to_json()))),
        ),
    ]);
    if let Some(k) = slot {
        step.push(("slot".to_string(), json!(k)));
    }
    object(step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Lay, Pos, Ty, Var};

    fn jugs() -> Layout {
        jugs_named(&["FillSmallJug", "FillBigJug"])
    }

    /// `jugs` with these slot names
    fn jugs_named(slots: &[&str]) -> Layout {
        let leaf = |off| Lay::Leaf {
            at: Pos {
                word: 0,
                off,
                width: 3,
            },
            ty: Ty::Int { lo: 0 },
        };
        Layout::new(
            1,
            vec![
                Var {
                    name: "big".into(),
                    lay: leaf(0),
                },
                Var {
                    name: "small".into(),
                    lay: leaf(3),
                },
            ],
            slots.iter().map(|s| s.to_string()).collect(),
            vec![],
        )
        .unwrap()
    }

    #[test]
    fn renders_as_the_cpu_runner() {
        let path = Path {
            states: vec![vec![0], vec![5]],
            slots: vec![1],
        };
        let f = Failure::Invariant {
            code: 1,
            kind: InvKind::Violated,
            name: "NotSolved".into(),
        };
        let r = render(&jugs(), &path, &f);
        assert_eq!(
            r.text,
            "Error: Invariant NotSolved is violated.\nError: The behavior up to this point is:\nState 1: <Initial predicate>\n/\\ big = 0\n/\\ small = 0\n\nState 2: <FillBigJug>\n/\\ big = 5\n/\\ small = 0\n\n"
        );
        assert_eq!(
            r.json.to_string(),
            r#"{"trace":[{"action":"Initial predicate","state":1,"tla":{"big":"0","small":"0"},"vars":{"big":0,"small":0}},{"action":"FillBigJug","slot":1,"state":2,"tla":{"big":"5","small":"0"},"vars":{"big":5,"small":0}}],"violation":{"kind":"invariant","name":"NotSolved"}}"#
        );

        let init = Path {
            states: vec![vec![0]],
            slots: vec![],
        };
        assert_eq!(
            render(&jugs(), &init, &f).text,
            "Error: Invariant NotSolved is violated by the initial state:\n/\\ big = 0\n/\\ small = 0\n\n"
        );
        let over = render(&jugs(), &path, &Failure::Overflow { slot: Some(0) });
        assert!(
            over.text.starts_with(
                "Error: Encoding overflow computing a successor of state 2 with action FillSmallJug.\nError: The behavior up to this point is:\nState 1: <Initial predicate>\n"
            ),
            "{}",
            over.text
        );
        assert_eq!(
            over.json["violation"].to_string(),
            r#"{"kind":"encoding overflow","name":"FillSmallJug"}"#
        );
        let dead = render(&jugs(), &init, &Failure::Deadlock);
        assert!(
            dead.text
                .starts_with("Error: Deadlock reached.\nError: The behavior up to this point is:\nState 1: <Initial predicate>\n")
        );
        assert_eq!(
            dead.json["violation"],
            json!({"kind": "deadlock", "name": null})
        );
        let eval = Failure::Invariant {
            code: 1 | (1 << 30),
            kind: InvKind::EvalError,
            name: "Inv".into(),
        };
        assert!(render(&jugs(), &init, &eval).text.starts_with(
            "Error: Evaluating invariant Inv failed.\nError: The behavior up to this point is:\n"
        ));
    }

    /// A slot named by a call with constant arguments prints as its operator, as TLC 1.7
    /// prints it, and keeps the call in its JSON `call`
    #[test]
    fn names_a_call_by_its_operator() {
        let path = Path {
            states: vec![vec![0], vec![5]],
            slots: vec![1],
        };
        let f = Failure::Invariant {
            code: 1,
            kind: InvKind::Violated,
            name: "NotSolved".into(),
        };
        let r = render(&jugs_named(&["Fill(small)", "Fill(big)"]), &path, &f);
        assert!(r.text.contains("State 2: <Fill>\n"));
        assert_eq!(r.json["trace"][1]["action"], "Fill");
        assert_eq!(r.json["trace"][1]["call"], "Fill(big)");
        assert!(r.json["trace"][0].get("call").is_none());
    }
}

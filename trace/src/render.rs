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
}

impl Failure {
    /// The state the trace search looks for
    pub fn target(&self) -> Target {
        match self {
            Failure::Invariant { code, .. } => Target::Invariant(*code),
            Failure::Deadlock => Target::Deadlock,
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
    let (kind, name, head) = match failure {
        Failure::Deadlock => ("deadlock", None, "Error: Deadlock reached.".to_string()),
        Failure::Invariant {
            kind: InvKind::Violated,
            name,
            ..
        } => (
            "invariant",
            Some(name),
            format!("Error: Invariant {name} is violated"),
        ),
        Failure::Invariant {
            kind: InvKind::EvalError,
            name,
            ..
        } => (
            "invariant evaluation error",
            Some(name),
            format!("Error: Evaluating invariant {name} failed"),
        ),
        Failure::Invariant {
            kind: InvKind::Overflow,
            name,
            ..
        } => (
            "invariant encoding overflow",
            Some(name),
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
            text.push_str(&format!("State {}: <{action}>\n", i + 1));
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

/// One decoded state as JSON, `number` counting from 1 as TLC does, with its keys sorted
pub(crate) fn step_json(
    layout: &Layout,
    s: &[u64],
    number: usize,
    action: &str,
    slot: Option<u32>,
) -> Value {
    let vars = layout.decode(s);
    let mut step = vec![
        ("action".to_string(), json!(action)),
        ("state".to_string(), json!(number)),
        (
            "tla".to_string(),
            object(vars.iter().map(|(n, v)| (n.to_string(), json!(v.to_tla())))),
        ),
        (
            "vars".to_string(),
            object(vars.iter().map(|(n, v)| (n.to_string(), v.to_json()))),
        ),
    ];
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
            vec!["FillSmallJug".into(), "FillBigJug".into()],
            vec![],
        )
        .unwrap()
    }

    #[test]
    fn renders_as_the_cpu_runner() {
        let path = Path {
            target: Target::Invariant(1),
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
            target: Target::Invariant(1),
            states: vec![vec![0]],
            slots: vec![],
        };
        assert_eq!(
            render(&jugs(), &init, &f).text,
            "Error: Invariant NotSolved is violated by the initial state:\n/\\ big = 0\n/\\ small = 0\n\n"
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
}

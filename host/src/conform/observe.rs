//! The observation log `warpspec conform` reads: one JSON object per line, each a full or
//! partial assignment of the spec's variables with an optional action name
//!
//! Parsing is in two steps. [`RawLog::parse`] reads the JSON alone, so a malformed log stops
//! before any model is built. [`RawLog::resolve`] then reads each line against the spec's
//! variable and action names into a [`Log`], whose observations name variables by index and
//! actions by the slots that build them, so matching never looks at a name again
//!
//! A line is either flat, `{"x": 1, "msgs": [...], "action": "Send"}`, or an envelope,
//! `{"state": {"x": 1}, "action": "Send"}`. It is an envelope when its keys are `state` and
//! at most `action`, `state` holds an object, and the spec has no variable named `state`. In
//! a flat line, `action` names the action unless the spec has a variable of that name

use std::fmt;

use serde_json::Value;

use crate::trace::Val;

/// A line of the log that did not parse, or names what the spec lacks
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogError {
    /// The 1-based line of the log file, or `None` for the log as a whole
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(n) => write!(f, "log line {n}: {}", self.message),
            None => write!(f, "log: {}", self.message),
        }
    }
}

impl std::error::Error for LogError {}

fn at(line: usize, message: impl Into<String>) -> LogError {
    LogError { line: Some(line), message: message.into() }
}

/// One non-blank line of the log as JSON gave it, before the spec's names resolve it
#[derive(Debug, Clone)]
pub struct RawLine {
    /// The 1-based line of the log file
    pub line: usize,
    pub fields: serde_json::Map<String, Value>,
}

/// The log's lines as JSON objects; blank lines are skipped but keep the numbering
#[derive(Debug, Clone)]
pub struct RawLog {
    pub lines: Vec<RawLine>,
}

impl RawLog {
    /// Reads `text` as JSON Lines: each non-blank line one JSON object
    pub fn parse(text: &str) -> Result<Self, LogError> {
        let mut lines = Vec::new();
        for (i, l) in text.lines().enumerate() {
            let line = i + 1;
            if l.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Value>(l) {
                Ok(Value::Object(fields)) => lines.push(RawLine { line, fields }),
                Ok(other) => return Err(at(line, format!("expected a JSON object, found {}", kind_of(&other)))),
                Err(e) => return Err(at(line, format!("malformed JSON: {e}"))),
            }
        }
        if lines.is_empty() {
            return Err(LogError { line: None, message: "the log holds no observations".to_string() });
        }
        Ok(Self { lines })
    }

    /// Reads each line against the spec's variables (`vars`, in `decode_var` order) and the
    /// action of each slot (`slots`)
    pub fn resolve(&self, vars: &[&str], slots: &[&str]) -> Result<Log, LogError> {
        let steps = self.lines.iter().map(|l| Observation::resolve(l, vars, slots)).collect::<Result<_, _>>()?;
        Ok(Log { steps })
    }
}

/// The log, resolved against the spec
#[derive(Debug, Clone)]
pub struct Log {
    /// One observation per non-blank line, in order; never empty
    pub steps: Vec<Observation>,
}

/// What one line of the log saw
#[derive(Debug, Clone)]
pub struct Observation {
    /// The 1-based line of the log file
    pub line: usize,
    /// The variables it gives, ascending by variable index; the others match any value
    pub vars: Vec<VarObs>,
    /// The action that took the step to this state, when the line names one
    pub action: Option<ActionFilter>,
}

/// One observed variable
#[derive(Debug, Clone)]
pub struct VarObs {
    /// The variable's index, as `decode_var` numbers it
    pub var: usize,
    pub value: Observed,
    /// The value as the log wrote it, for reports
    pub raw: Value,
}

/// An action a line names, with the slots whose action it is
#[derive(Debug, Clone)]
pub struct ActionFilter {
    pub name: String,
    /// Never empty: a name no slot has is refused when the log is resolved
    pub slots: Vec<u32>,
}

impl ActionFilter {
    pub fn allows(&self, slot: u32) -> bool {
        self.slots.contains(&slot)
    }
}

/// The operator an action names: `Send` for the call `Send(p1,0)`
fn op_name(action: &str) -> &str {
    action.split_once('(').map_or(action, |(op, _)| op)
}

impl Observation {
    fn resolve(raw: &RawLine, vars: &[&str], slots: &[&str]) -> Result<Self, LogError> {
        let line = raw.line;
        let has_var = |n: &str| vars.contains(&n);
        let envelope = !has_var("state")
            && matches!(raw.fields.get("state"), Some(Value::Object(_)))
            && raw.fields.keys().all(|k| k == "state" || k == "action");
        let (assigned, action) = if envelope {
            let Some(Value::Object(state)) = raw.fields.get("state") else { unreachable!("checked above") };
            (state.iter().collect::<Vec<_>>(), raw.fields.get("action"))
        } else {
            let action = if has_var("action") { None } else { raw.fields.get("action") };
            (raw.fields.iter().filter(|(k, _)| has_var(k) || *k != "action").collect(), action)
        };

        let mut obs = Vec::with_capacity(assigned.len());
        for (name, v) in assigned {
            let Some(var) = vars.iter().position(|n| n == name) else {
                return Err(at(line, format!("unknown variable {name}; the spec's variables are {}", vars.join(", "))));
            };
            let value = Observed::parse(v).map_err(|e| at(line, format!("variable {name}: {e}")))?;
            obs.push(VarObs { var, value, raw: v.clone() });
        }
        obs.sort_by_key(|o| o.var);

        let action = match action {
            None => None,
            Some(Value::String(name)) => {
                let matching: Vec<u32> = slots.iter().enumerate().filter(|(_, s)| **s == name || op_name(s) == name).map(|(k, _)| k as u32).collect();
                if matching.is_empty() {
                    let mut known: Vec<&str> = slots.iter().map(|s| op_name(s)).collect();
                    known.dedup();
                    return Err(at(line, format!("unknown action {name}; the spec's actions are {}", known.join(", "))));
                }
                Some(ActionFilter { name: name.clone(), slots: matching })
            }
            Some(other) => return Err(at(line, format!("the action must be a string, found {}", kind_of(other)))),
        };
        Ok(Self { line, vars: obs, action })
    }
}

fn kind_of(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a Boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// A value the log gives, which matches TLA+ values as their JSON forms do. The `#set`,
/// `#tup`, `#map` and `#bigint` objects are the Informal Trace Format's, for a log that must
/// say which kind of value it means
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observed {
    Int(i64),
    Bool(bool),
    /// A string: a TLA+ string or a model value of that name
    Text(String),
    /// An array: a sequence or a function on `1..n` in order, or a set in any order
    List(Vec<Observed>),
    /// `{"#tup": [...]}`: a sequence, or a function on `1..n`, in order
    Tuple(Vec<Observed>),
    /// `{"#set": [...]}`: a set, duplicates dropped
    Set(Vec<Observed>),
    /// An object: a record, or a function whose keys print as the object's keys (integers in
    /// decimal, Booleans as `TRUE` and `FALSE`, strings and model values as themselves)
    Object(Vec<(String, Observed)>),
    /// `{"#map": [[k, v], ...]}`: a function, record or sequence of these pairs
    Map(Vec<(Observed, Observed)>),
}

impl Observed {
    /// The value JSON `v` stands for
    pub fn parse(v: &Value) -> Result<Self, String> {
        Ok(match v {
            Value::Null => return Err("null is no TLA+ value".to_string()),
            Value::Bool(b) => Self::Bool(*b),
            Value::Number(n) => Self::Int(n.as_i64().ok_or_else(|| format!("{n} is not a 64-bit integer; TLA+ values here are integers"))?),
            Value::String(s) => Self::Text(s.clone()),
            Value::Array(xs) => Self::List(xs.iter().map(Self::parse).collect::<Result<_, _>>()?),
            Value::Object(m) => match m.iter().next() {
                Some((tag, inner)) if m.len() == 1 && tag.starts_with('#') => Self::tagged(tag, inner)?,
                _ => Self::Object(m.iter().map(|(k, v)| Ok((k.clone(), Self::parse(v)?))).collect::<Result<_, String>>()?),
            },
        })
    }

    fn tagged(tag: &str, inner: &Value) -> Result<Self, String> {
        let items = |what: &str| match inner {
            Value::Array(xs) => xs.iter().map(Self::parse).collect::<Result<Vec<_>, _>>(),
            _ => Err(format!("{what} takes an array")),
        };
        Ok(match tag {
            "#set" => {
                let mut xs: Vec<Observed> = Vec::new();
                for x in items("#set")? {
                    if !xs.contains(&x) {
                        xs.push(x);
                    }
                }
                Self::Set(xs)
            }
            "#tup" => Self::Tuple(items("#tup")?),
            "#map" => {
                let Value::Array(pairs) = inner else { return Err("#map takes an array of [key, value] pairs".to_string()) };
                let pairs = pairs
                    .iter()
                    .map(|p| match p {
                        Value::Array(kv) if kv.len() == 2 => Ok((Self::parse(&kv[0])?, Self::parse(&kv[1])?)),
                        _ => Err("#map takes an array of [key, value] pairs".to_string()),
                    })
                    .collect::<Result<_, String>>()?;
                Self::Map(pairs)
            }
            "#bigint" => match inner {
                Value::String(s) => Self::Int(s.parse().map_err(|_| format!("#bigint {s} is not a 64-bit integer"))?),
                _ => return Err("#bigint takes a string of digits".to_string()),
            },
            other => return Err(format!("unknown tag {other}; the tags are #set, #tup, #map and #bigint")),
        })
    }

    /// Whether the spec's value `v` is this value
    pub fn matches(&self, v: &Val) -> bool {
        match (self, v) {
            (Self::Int(a), Val::Int(b)) => a == b,
            (Self::Bool(a), Val::Bool(b)) => a == b,
            (Self::Text(a), Val::Str(b) | Val::Model(b)) => a == b,
            (Self::List(xs) | Self::Tuple(xs), Val::Seq(ys)) => xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| x.matches(y)),
            (Self::List(xs) | Self::Tuple(xs), Val::Fun(kv)) => on_one_to_n(xs.len(), kv, |i, v| xs[i].matches(v)),
            (Self::List(xs) | Self::Set(xs), Val::Set(ys)) => same_set(xs, ys),
            (Self::Object(fs), Val::Rec(gs)) => fs.len() == gs.len() && gs.iter().all(|(n, v)| fs.iter().any(|(m, x)| m == n && x.matches(v))),
            (Self::Object(fs), Val::Fun(kv)) => fs.len() == kv.len() && kv.iter().all(|(k, v)| key_text(k).is_some_and(|k| fs.iter().any(|(m, x)| *m == k && x.matches(v)))),
            (Self::Object(fs), Val::Seq(ys)) => fs.len() == ys.len() && ys.iter().enumerate().all(|(i, y)| fs.iter().any(|(m, x)| *m == (i + 1).to_string() && x.matches(y))),
            (Self::Map(ps), Val::Fun(kv)) => ps.len() == kv.len() && kv.iter().all(|(k, v)| ps.iter().any(|(pk, pv)| pk.matches(k) && pv.matches(v))),
            (Self::Map(ps), Val::Rec(gs)) => ps.len() == gs.len() && gs.iter().all(|(n, v)| ps.iter().any(|(pk, pv)| matches!(pk, Self::Text(t) if t == n) && pv.matches(v))),
            (Self::Map(ps), Val::Seq(ys)) => ps.len() == ys.len() && ys.iter().enumerate().all(|(i, y)| ps.iter().any(|(pk, pv)| *pk == Self::Int(i as i64 + 1) && pv.matches(y))),
            _ => false,
        }
    }
}

/// Whether `kv` is a function on exactly `1..n` whose value at `i + 1` satisfies `f(i, _)`
fn on_one_to_n(n: usize, kv: &[(Val, Val)], f: impl Fn(usize, &Val) -> bool) -> bool {
    kv.len() == n
        && kv.iter().all(|(k, v)| match k {
            Val::Int(i) if (1..=n as i64).contains(i) => f(*i as usize - 1, v),
            _ => false,
        })
}

/// Whether the observed elements `xs`, which hold no duplicates, are the set `ys`
fn same_set(xs: &[Observed], ys: &[Val]) -> bool {
    // a plain array may repeat an element, which a set holds once
    let mut distinct: Vec<&Observed> = Vec::with_capacity(xs.len());
    for x in xs {
        if !distinct.contains(&x) {
            distinct.push(x);
        }
    }
    distinct.len() == ys.len() && ys.iter().all(|y| distinct.iter().any(|x| x.matches(y))) && distinct.iter().all(|x| ys.iter().any(|y| x.matches(y)))
}

/// A function key as an object key prints it, as `Val::to_json` writes one
fn key_text(k: &Val) -> Option<String> {
    match k {
        Val::Int(i) => Some(i.to_string()),
        Val::Bool(b) => Some(if *b { "TRUE" } else { "FALSE" }.to_string()),
        Val::Str(s) | Val::Model(s) => Some(s.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const VARS: &[&str] = &["x", "msgs", "state"];
    const SLOTS: &[&str] = &["Send(p1,0)", "Send(p2,0)", "Recv"];

    fn obs(v: Value) -> Observed {
        Observed::parse(&v).expect("the value parses")
    }

    #[test]
    fn values_match_their_json_forms() {
        let fun = Val::Fun(vec![(Val::Model("k1"), Val::Int(1)), (Val::Model("k2"), Val::Model("NoVal"))]);
        // every decoded value matches the JSON the trace writes for it
        let all = [
            Val::Int(-3),
            Val::Bool(true),
            Val::Str("a"),
            Val::Model("m"),
            Val::Seq(vec![Val::Int(1), Val::Int(2)]),
            Val::Set(vec![Val::Int(2), Val::Int(1)]),
            Val::Rec(vec![("a", Val::Int(1)), ("b", Val::Bool(false))]),
            fun.clone(),
            Val::Fun(vec![(Val::Int(1), Val::Str("x"))]),
        ];
        for v in &all {
            assert!(obs(v.to_json()).matches(v), "{v:?}");
        }
        assert!(obs(json!({"k1": 1, "k2": "NoVal"})).matches(&fun));
        assert!(!obs(json!({"k1": 1, "k2": "v1"})).matches(&fun));
        assert!(!obs(json!({"k1": 1})).matches(&fun));
        // a set is any order and ignores duplicates; a sequence keeps its order
        let set = Val::Set(vec![Val::Int(1), Val::Int(2)]);
        assert!(obs(json!([2, 1, 2])).matches(&set));
        assert!(!obs(json!([1])).matches(&set));
        let seq = Val::Seq(vec![Val::Int(1), Val::Int(2)]);
        assert!(!obs(json!([2, 1])).matches(&seq));
        // the ITF tags pin the kind
        assert!(!obs(json!({"#set": [1, 2]})).matches(&seq));
        assert!(obs(json!({"#set": [2, 1]})).matches(&set));
        assert!(!obs(json!({"#tup": [1, 2]})).matches(&set));
        assert!(obs(json!({"#map": [[{"#tup": [1, 2]}, true]]})).matches(&Val::Fun(vec![(seq.clone(), Val::Bool(true))])));
        assert!(obs(json!({"#bigint": "-7"})).matches(&Val::Int(-7)));
        assert!(Observed::parse(&json!(1.5)).is_err());
        assert!(Observed::parse(&json!({"#nope": 1})).is_err());
    }

    #[test]
    fn lines_resolve_against_the_spec_names() {
        let raw = RawLog::parse("{\"x\": 1, \"action\": \"Send\"}\n\n{\"state\": {\"x\": 2}}\n{\"msgs\": [], \"action\": \"Recv\"}\n").expect("parses");
        // with a variable named `state`, an envelope is a flat line
        let flat = raw.resolve(VARS, SLOTS).expect("resolves");
        assert_eq!(flat.steps[1].vars[0].var, 2);
        let vars = &["x", "msgs"];
        let log = raw.resolve(vars, SLOTS).expect("resolves");
        assert_eq!(log.steps.len(), 3);
        assert_eq!(log.steps[0].line, 1);
        assert_eq!(log.steps[0].action.as_ref().map(|a| a.slots.clone()), Some(vec![0, 1]));
        assert_eq!(log.steps[1].line, 3);
        assert_eq!(log.steps[1].vars[0].var, 0);
        assert_eq!(log.steps[2].action.as_ref().map(|a| a.slots.clone()), Some(vec![2]));

        let bad = RawLog::parse("{\"x\": 1}\n{\"y\": 2}\n").expect("parses").resolve(vars, SLOTS).expect_err("y is unknown");
        assert_eq!(bad.line, Some(2));
        assert!(bad.message.contains("unknown variable y"), "{bad}");
        let bad = RawLog::parse("{\"x\": 1, \"action\": \"Nope\"}").expect("parses").resolve(vars, SLOTS).expect_err("Nope is unknown");
        assert!(bad.message.contains("Send, Recv"), "{bad}");
        let call = RawLog::parse("{\"action\": \"Send(p2,0)\"}").expect("parses").resolve(vars, SLOTS).expect("a call names its slot");
        assert_eq!(call.steps[0].action.as_ref().map(|a| a.slots.clone()), Some(vec![1]));

        assert_eq!(RawLog::parse("{\"x\": 1}\n[1]\n").expect_err("not an object").line, Some(2));
        assert_eq!(RawLog::parse("{\"x\": 1}\n\n{\"x\": \n").expect_err("malformed").line, Some(3));
        assert_eq!(RawLog::parse("\n\n").expect_err("empty").line, None);
    }
}

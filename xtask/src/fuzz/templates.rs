//! Adversarial spec families for `cargo xtask fuzz diff --template`, each aimed at a bug
//! class AGENTS.md names. They render straight to text, since they reach syntax the typed
//! generator ([`super::spec`]) never draws: model values under `SYMMETRY`, Rust keywords as
//! names, hostile strings and comments, primeless forks
//!
//! - `override`: `@@` and `:>` building functions over integer, string or (rarely) mixed key
//!   classes, compared with tuples, records and each other, read through `DOMAIN`
//! - `symmetry`: `SYMMETRY` over model values with asymmetric invariants and an optional
//!   `CONSTRAINT`, whose names are half the time listed out of their text order, so the orbit
//!   member TLC keeps depends on TLC's own order of them
//! - `hostile-text`: identifiers that are Rust, CUDA or MSL keywords or generated helper
//!   names, strings and comments holding quotes, backslashes, comment and raw-string syntax and
//!   non-ASCII text, all reaching the generated code through `gen/src/text.rs`
//! - `multiplicity`: primeless `\E`, `\/`, `\A`, `IF` and `CASE` forks that make TLC generate
//!   one successor many times (often past 16), beside nested and multi-path `EXCEPT`s
//!
//! Each case is one module named [`MODULE`] and its cfg; a seed names one case on every platform

use std::collections::BTreeSet;
use std::fmt::Write as _;

use clap::ValueEnum;
use serde::Serialize;

use super::diff::Check;
use super::spec::{MODULE, Rng};

/// Which generator `fuzz diff` draws its specs from
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Template {
    /// The typed random generator ([`super::spec::generate`])
    #[default]
    Random,
    Override,
    Symmetry,
    HostileText,
    Multiplicity,
}

/// Why a template skips a check before running it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkipReason {
    pub why: &'static str,
    pub detail: &'static str,
}

impl Template {
    /// The adversarial families, without the random generator
    pub const ADVERSARIAL: [Template; 4] = [
        Template::Override,
        Template::Symmetry,
        Template::HostileText,
        Template::Multiplicity,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Template::Random => "random",
            Template::Override => "override",
            Template::Symmetry => "symmetry",
            Template::HostileText => "hostile-text",
            Template::Multiplicity => "multiplicity",
        }
    }

    /// The checks whose TLC answer depends on TLC's random successor order, so TLC can answer
    /// them differently from run to run
    ///
    /// Under `-dfid` TLC takes successors in a random order, so which member of an orbit stands
    /// for it, and so an asymmetric invariant's verdict, changes between TLC's own runs
    pub fn random_tlc_order(self) -> &'static [Check] {
        match self {
            Template::Symmetry => &[Check::Dfid],
            Template::Random
            | Template::Override
            | Template::HostileText
            | Template::Multiplicity => &[],
        }
    }

    /// Why this template skips `check` before running it, if it does
    pub fn skip_reason(self, check: Check) -> Option<SkipReason> {
        if self.random_tlc_order().contains(&check) {
            Some(SkipReason {
                why: "random_tlc_order",
                detail: "TLC's -dfid explores successors in a random order, so SYMMETRY orbit representatives vary between runs",
            })
        } else {
            None
        }
    }

    /// The case `seed` names, or None for the random generator, whose specs are typed trees
    pub fn generate(self, seed: u64) -> Option<TextSpec> {
        let mut rng = Rng::new(seed);
        Some(match self {
            Template::Random => return None,
            Template::Override => override_spec(&mut rng),
            Template::Symmetry => symmetry_spec(&mut rng),
            Template::HostileText => hostile_spec(&mut rng),
            Template::Multiplicity => multiplicity_spec(&mut rng),
        })
    }
}

/// A generated module and cfg, with the features it exercises for the campaign's counts
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextSpec {
    pub module: String,
    pub cfg: String,
    pub features: BTreeSet<&'static str>,
}

/// Picks `n` distinct items of `xs` in a random order
fn sample<'a, T>(rng: &mut Rng, xs: &'a [T], n: usize) -> Vec<&'a T> {
    let mut idx: Vec<usize> = (0..xs.len()).collect();
    for i in (1..idx.len()).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        idx.swap(i, j);
    }
    idx.into_iter()
        .take(n.min(xs.len()))
        .map(|i| &xs[i])
        .collect()
}

/// Picks between `lo` and `hi` distinct items of `xs` in a random order
fn sample_between<'a, T>(rng: &mut Rng, xs: &'a [T], lo: i64, hi: i64) -> Vec<&'a T> {
    let n = rng.range(lo, hi) as usize;
    sample(rng, xs, n)
}

/// The module text around `body`: header, `EXTENDS`, and the closing line
fn wrap(preamble: &str, body: &str) -> String {
    format!(
        "---- MODULE {MODULE} ----\n{preamble}EXTENDS Integers, Sequences, FiniteSets, TLC\n{body}====\n"
    )
}

/// The cfg of a spec with `Init`, `Next` and these sections
fn cfg(constants: &[String], invariants: &[String], extra: &str, deadlock: bool) -> String {
    let mut o = String::new();
    if !constants.is_empty() {
        let _ = writeln!(o, "CONSTANTS {}", constants.join(" "));
    }
    o.push_str("INIT Init\nNEXT Next\n");
    for i in invariants {
        let _ = writeln!(o, "INVARIANT {i}");
    }
    o.push_str(extra);
    let _ = writeln!(
        o,
        "CHECK_DEADLOCK {}",
        if deadlock { "TRUE" } else { "FALSE" }
    );
    o
}

/// The key class of an `override` case's function
#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyClass {
    Int,
    Str,
    /// An integer and a string key in one domain, which TLC cannot compare and so fails on
    Mixed,
}

fn override_spec(rng: &mut Rng) -> TextSpec {
    let mut features = BTreeSet::from(["override"]);
    let class = match rng.below(16) {
        0 => KeyClass::Mixed,
        1..=7 => KeyClass::Str,
        _ => KeyClass::Int,
    };
    let keys: Vec<String> = match class {
        KeyClass::Int => (1..=rng.range(2, 3)).map(|k| k.to_string()).collect(),
        KeyClass::Str => sample_between(rng, &["\"a\"", "\"b\"", "\"c\""], 2, 3)
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
        KeyClass::Mixed => vec!["1".into(), "\"a\"".into()],
    };
    features.insert(match class {
        KeyClass::Int => "int_keys",
        KeyClass::Str => "string_keys",
        KeyClass::Mixed => "mixed_keys",
    });
    let v = rng.range(1, 2);
    let (k0, k1) = (&keys[0], &keys[1]);
    let init = match rng.below(3) {
        0 => format!("({k0} :> 0)"),
        1 => format!("[k \\in {{{k0}, {k1}}} |-> 0]"),
        _ => format!("({k0} :> 0) @@ ({k1} :> 1)"),
    };
    let step = |rng: &mut Rng| match rng.below(3) {
        0 => "/\\ UNCHANGED n".to_string(),
        d => format!("/\\ n' = (n + {d}) % 3"),
    };
    let pool: Vec<(&str, String)> = vec![
        (
            "override_left",
            "\\E k \\in Keys, x \\in Vals : f' = (k :> x) @@ f".into(),
        ),
        (
            "override_right",
            "\\E k \\in Keys, x \\in Vals : f' = f @@ (k :> x)".into(),
        ),
        (
            "domain_drop",
            "\\E k \\in DOMAIN f : /\\ Cardinality(DOMAIN f) > 1\n                         /\\ f' = [j \\in DOMAIN f \\ {k} |-> f[j]]".into(),
        ),
        (
            "except",
            format!("\\E k \\in DOMAIN f : f' = [f EXCEPT ![k] = (@ + 1) % {}]", v + 1),
        ),
        (
            "override_swap",
            "\\E a, b \\in DOMAIN f : f' = (a :> f[b]) @@ (b :> f[a]) @@ f".into(),
        ),
        (
            "override_merge",
            format!("f' = f @@ (({k1} :> {v}) @@ ({k0} :> 0))"),
        ),
    ];
    let n_actions = rng.range(2, 4) as usize;
    let mut body = String::new();
    let _ = writeln!(body, "VARIABLES f, n");
    let _ = writeln!(body, "vars == <<f, n>>");
    let _ = writeln!(body, "Keys == {{{}}}", keys.join(", "));
    let _ = writeln!(body, "Vals == 0..{v}");
    let _ = writeln!(body, "Init == /\\ f = {init}\n        /\\ n = 0");
    let mut names = Vec::new();
    for (i, (feature, text)) in sample(rng, &pool, n_actions).into_iter().enumerate() {
        features.insert(feature);
        let name = format!("A{}", i + 1);
        let _ = writeln!(
            body,
            "{name} == /\\ {text}\n{}{}",
            " ".repeat(name.len() + 4),
            step(rng)
        );
        names.push(name);
    }
    let _ = writeln!(body, "Next == {}", names.join(" \\/ "));
    let _ = writeln!(
        body,
        "TypeOK == /\\ DOMAIN f \\subseteq Keys\n          /\\ \\A k \\in DOMAIN f : f[k] \\in Vals\n          /\\ n \\in 0..2"
    );
    // invariants that hold and ones that may fail, each comparing differently built functions
    let mut invs: Vec<(&str, String)> = vec![
        (
            "override_commutes",
            "\\A k \\in Keys, x \\in Vals : ((k :> x) @@ f = f @@ (k :> x)) = (k \\notin DOMAIN f \\/ f[k] = x)".into(),
        ),
        (
            "domain_card",
            format!("Cardinality(DOMAIN f) <= {}", rng.range(1, keys.len() as i64)),
        ),
        ("empty_override", "f @@ <<>> = f /\\ <<>> @@ f = f".into()),
        (
            "value_sum",
            format!("\\A k \\in DOMAIN f : f[k] + n < {}", rng.range(2, 4)),
        ),
    ];
    match class {
        KeyClass::Int => {
            invs.push((
                "tuple_eq",
                "(DOMAIN f = 1..2) => (f = <<f[1], f[2]>>)".into(),
            ));
            invs.push((
                "tuple_ne",
                format!("f # <<{}, {}>>", rng.range(0, v), rng.range(0, v)),
            ));
        }
        KeyClass::Str => {
            let (a, b) = (k0.trim_matches('"'), k1.trim_matches('"'));
            invs.push((
                "record_eq",
                format!("(DOMAIN f = {{{k0}, {k1}}}) => (f = [{a} |-> f[{k0}], {b} |-> f[{k1}]])"),
            ));
            invs.push((
                "record_ne",
                format!(
                    "f # [{a} |-> {}, {b} |-> {}]",
                    rng.range(0, v),
                    rng.range(0, v)
                ),
            ));
        }
        KeyClass::Mixed => {
            invs.push(("mixed_eq", format!("f # ({k1} :> 0)")));
        }
    }
    let mut cfg_invs = vec!["TypeOK".to_string()];
    for (i, (feature, text)) in sample_between(rng, &invs, 1, 3).into_iter().enumerate() {
        features.insert(feature);
        let name = format!("Inv{}", i + 1);
        let _ = writeln!(body, "{name} == {text}");
        cfg_invs.push(name);
    }
    TextSpec {
        module: wrap("", &body),
        cfg: cfg(&[], &cfg_invs, "", rng.chance(1, 4)),
        features,
    }
}

/// Model value names; several pairs whose text order is not their listing order
const SYM_NAMES: &[&str] = &["zb", "ya", "m1", "b2", "a9", "q", "p1", "p2", "p3"];

fn symmetry_spec(rng: &mut Rng) -> TextSpec {
    let mut features = BTreeSet::from(["symmetry"]);
    let n = rng.range(2, 3) as usize;
    let names: Vec<&str> = if rng.chance(1, 2) {
        ["p1", "p2", "p3"][..n].to_vec()
    } else {
        sample(rng, &SYM_NAMES[..6], n)
            .into_iter()
            .copied()
            .collect()
    };
    let mut sorted = names.clone();
    sorted.sort_unstable();
    if sorted != names {
        // TLC orders model values as the cfg lists them, not by their text
        features.insert("unordered_names");
    }
    let k = rng.range(2, 4);
    let give = rng.chance(1, 2);
    let mut body = String::new();
    let _ = writeln!(body, "CONSTANTS {}, NoOne", names.join(", "));
    let _ = writeln!(body, "Procs == {{{}}}", names.join(", "));
    let _ = writeln!(body, "VARIABLES pc, owner, cnt");
    let _ = writeln!(body, "vars == <<pc, owner, cnt>>");
    body.push_str(
        "Init == /\\ pc = [p \\in Procs |-> 0]\n        /\\ owner = NoOne\n        /\\ cnt = 0\n",
    );
    body.push_str(
        "Want(p) == /\\ pc[p] = 0\n           /\\ pc' = [pc EXCEPT ![p] = 1]\n           /\\ UNCHANGED <<owner, cnt>>\n",
    );
    let _ = writeln!(
        body,
        "Enter(p) == /\\ pc[p] = 1\n            /\\ owner = NoOne\n            /\\ pc' = [pc EXCEPT ![p] = 2]\n            /\\ owner' = p\n            /\\ cnt' = (cnt + 1) % {k}"
    );
    body.push_str(
        "Exit(p) == /\\ pc[p] = 2\n           /\\ pc' = [pc EXCEPT ![p] = 0]\n           /\\ owner' = NoOne\n           /\\ UNCHANGED cnt\n",
    );
    let mut next = vec!["Want(p)", "Enter(p)", "Exit(p)"];
    if give {
        features.insert("handoff");
        body.push_str(
            "Give(p) == /\\ owner = p\n           /\\ \\E other \\in Procs \\ {p} : /\\ pc[other] = 1\n                                         /\\ owner' = other\n                                         /\\ pc' = [pc EXCEPT ![p] = 0, ![other] = 2]\n           /\\ UNCHANGED cnt\n",
        );
        next.push("Give(p)");
    }
    let _ = writeln!(body, "Next == \\E p \\in Procs : {}", next.join(" \\/ "));
    body.push_str("Perms == Permutations(Procs)\n");
    body.push_str(
        "TypeOK == /\\ pc \\in [Procs -> 0..2]\n          /\\ owner \\in Procs \\cup {NoOne}\n",
    );
    let _ = writeln!(body, "          /\\ cnt \\in 0..{}", k - 1);
    body.push_str("Mutex == \\A u, w \\in Procs : u # w => ~(pc[u] = 2 /\\ pc[w] = 2)\n");
    let pick = |rng: &mut Rng| *rng.pick(&names);
    let mut cfg_invs = vec!["TypeOK".to_string(), "Mutex".to_string()];
    for i in 0..rng.range(1, 3) {
        let (a, b) = (pick(rng), pick(rng));
        let text = match rng.below(4) {
            0 => format!("owner # {a} \\/ cnt # {}", rng.range(0, k - 1)),
            1 => format!("pc[{a}] # 2 \\/ pc[{b}] # 1"),
            2 => format!(
                "~(pc[{a}] = {} /\\ pc[{b}] = {})",
                rng.range(0, 2),
                rng.range(0, 2)
            ),
            _ => format!(
                "owner \\in {{NoOne, {a}}} \\/ cnt < {}",
                rng.range(1, k - 1)
            ),
        };
        let name = format!("Asym{}", i + 1);
        let _ = writeln!(body, "{name} == {text}");
        cfg_invs.push(name);
    }
    features.insert("asymmetric_invariant");
    let mut extra = String::from("SYMMETRY Perms\n");
    if rng.chance(1, 2) {
        features.insert("constraint");
        let text = if rng.chance(1, 2) {
            format!("cnt < {}", rng.range(1, k - 1))
        } else {
            format!(
                "Cardinality({{p \\in Procs : pc[p] # 0}}) <= {}",
                rng.range(1, n as i64)
            )
        };
        let _ = writeln!(body, "Bound == {text}");
        extra.push_str("CONSTRAINT Bound\n");
    }
    // the cfg lists the model values in the module's order, as TLC interns them in
    let mut constants: Vec<String> = names.iter().map(|m| format!("{m} = {m}")).collect();
    constants.push("NoOne = NoOne".into());
    TextSpec {
        module: wrap("", &body),
        cfg: cfg(&constants, &cfg_invs, &extra, rng.chance(1, 3)),
        features,
    }
}

/// Valid TLA+ identifiers that are Rust, CUDA or MSL keywords, prelude or generated names
const HOSTILE_IDENTS: &[&str] = &[
    "fn",
    "impl",
    "self",
    "Self",
    "crate",
    "super",
    "match",
    "loop",
    "mut",
    "ref",
    "move",
    "type",
    "struct",
    "enum",
    "trait",
    "where",
    "async",
    "await",
    "dyn",
    "unsafe",
    "static",
    "const",
    "pub",
    "mod",
    "use",
    "as",
    "break",
    "continue",
    "return",
    "yield",
    "box",
    "u32",
    "i64",
    "usize",
    "Vec",
    "Some",
    "None",
    "Ok",
    "Err",
    "std",
    "core",
    "alloc",
    "state",
    "out",
    "next",
    "model",
    "kernel",
    "device",
    "thread",
    "float",
    "int",
    "char",
    "unsigned",
    "goto",
    "register",
    "sizeof",
    "r",
    "br",
    "sp_build_9_9",
    "sp_keep_8",
    "x__",
    "_x",
    "W",
    "INIT",
];

/// TLA+ string literals, as written in the module, holding quotes, backslashes, comment,
/// raw-string, format and doc syntax, escapes and non-ASCII text
const HOSTILE_STRINGS: &[&str] = &[
    r#""a\"b""#,
    r#""back\\slash""#,
    r#""*/""#,
    r#""/*""#,
    r#""(*""#,
    r#""*)""#,
    r#""\\*""#,
    r##""r#\"x\"#""##,
    r#""'c'""#,
    r#""{}""#,
    r#""{0}""#,
    r#""%s""#,
    r#""tab\there""#,
    r#""nl\nx""#,
    r#""é""#,
    r#""日本""#,
    r#""🙂""#,
    r#""$x""#,
    r#""fn main() {}""#,
    r##""\"#""##,
    r#""""#,
    r#"" ""#,
    r#""\\""#,
    r#""sp_build_9_9(""#,
    r#""/// doc""#,
    r##""#[cfg(test)]""##,
    r#""<<1>>""#,
    r#""[a |-> 1]""#,
];

/// Comment text that would end or open a Rust comment or string if copied into one
const HOSTILE_COMMENTS: &[&str] = &[
    "*/ /* \" r#\"x\"# '\\''",
    "é 日本 🙂 \\u{0}",
    "sp_build_9_9(x, y) sp_keep_8(z) fn main() {}",
    "\" unterminated",
    "#[cfg(test)] /// doc //! inner",
];

fn hostile_spec(rng: &mut Rng) -> TextSpec {
    let mut features = BTreeSet::from(["hostile_text"]);
    // variables a, b, c, d; the string set S, an action parameter p, two actions and two
    // record fields
    let ids: Vec<&str> = sample(rng, HOSTILE_IDENTS, 10)
        .into_iter()
        .copied()
        .collect();
    let [a, b, c, d, set, p, act1, act2, f1, f2] = ids[..] else {
        unreachable!("ten distinct names")
    };
    let strs: Vec<&str> = sample_between(rng, HOSTILE_STRINGS, 3, 4)
        .into_iter()
        .copied()
        .collect();
    if strs.iter().any(|s| !s.is_ascii()) {
        features.insert("non_ascii");
    }
    if strs.iter().any(|s| s.contains('\\')) {
        features.insert("escapes");
    }
    let len = rng.range(1, 2);
    let mut preamble = String::new();
    let _ = writeln!(preamble, "\\* {}", rng.pick(HOSTILE_COMMENTS));
    let _ = writeln!(
        preamble,
        "(* {} (* nested *) *)",
        rng.pick(HOSTILE_COMMENTS)
    );
    let s = |i: usize| strs[i % strs.len()];
    let mut body = String::new();
    let _ = writeln!(body, "VARIABLES {a}, {b}, {c}, {d}");
    let _ = writeln!(body, "vars == <<{a}, {b}, {c}, {d}>>");
    let _ = writeln!(body, "{set} == {{{}}}", strs.join(", "));
    let _ = writeln!(
        body,
        "Init == /\\ {a} = {}\n        /\\ {b} = <<>>\n        /\\ {c} = [{f1} |-> 0, {f2} |-> {}]\n        /\\ {d} = [k \\in {set} |-> 0]",
        s(0),
        s(1)
    );
    let _ = writeln!(
        body,
        "{act1}({p}) == /\\ Len({b}) < {len}\n    /\\ {b}' = Append({b}, {p})\n    /\\ {a}' = {p}\n    /\\ {d}' = [{d} EXCEPT ![{p}] = (@ + 1) % 2]\n    /\\ UNCHANGED {c}"
    );
    let _ = writeln!(
        body,
        "{act2} == /\\ {b} # <<>>\n    /\\ {b}' = Tail({b})\n    /\\ {c}' = [{c} EXCEPT !.{f1} = (@ + 1) % 3, !.{f2} = IF {a} = {} THEN {} ELSE {a}]\n    /\\ UNCHANGED <<{a}, {d}>>",
        s(1),
        s(2)
    );
    let _ = writeln!(body, "\\* {}", rng.pick(HOSTILE_COMMENTS));
    let _ = writeln!(
        body,
        "Next == (\\E {p} \\in {set} : {act1}({p})) \\/ {act2}"
    );
    let _ = writeln!(
        body,
        "TypeOK == /\\ {a} \\in {set}\n          /\\ Len({b}) <= {len}\n          /\\ \\A i \\in DOMAIN {b} : {b}[i] \\in {set}\n          /\\ {c}.{f1} \\in 0..2\n          /\\ {c}.{f2} \\in {set}\n          /\\ {d} \\in [{set} -> 0..1]"
    );
    let mut cfg_invs = vec!["TypeOK".to_string()];
    let invs = [
        format!("~({a} = {} /\\ Len({b}) = {len})", s(rng.below(4) as usize)),
        format!("{c}.{f1} < 2 \\/ {c}.{f2} # {}", s(rng.below(4) as usize)),
        format!("{d}[{}] + {d}[{}] < 2", s(0), s(rng.below(4) as usize)),
        format!(
            "\\A i \\in DOMAIN {b} : {b}[i] # {}",
            s(rng.below(4) as usize)
        ),
    ];
    for (i, text) in sample_between(rng, &invs, 1, 2).into_iter().enumerate() {
        let name = format!("Inv{}", i + 1);
        let _ = writeln!(body, "{name} == {text}");
        cfg_invs.push(name);
    }
    TextSpec {
        module: wrap(&preamble, &body),
        cfg: cfg(&[], &cfg_invs, "", false),
        features,
    }
}

fn multiplicity_spec(rng: &mut Rng) -> TextSpec {
    let mut features = BTreeSet::from(["multiplicity"]);
    let n = rng.range(2, 3);
    let k = rng.range(3, 4);
    // a fork's copies, often past 16, kept small enough that TLC lists them quickly
    let wide = |rng: &mut Rng| -> i64 {
        if rng.chance(2, 3) {
            rng.range(17, 40)
        } else {
            rng.range(2, 16)
        }
    };
    let mut body = String::new();
    let _ = writeln!(body, "VARIABLES x, f");
    let _ = writeln!(body, "vars == <<x, f>>");
    let _ = writeln!(
        body,
        "Init == /\\ x = 0\n        /\\ f = [i \\in 1..{n} |-> 0]"
    );
    let mut names = Vec::new();
    for i in 0..rng.range(2, 4) {
        let mut conj: Vec<String> = Vec::new();
        for _ in 0..rng.range(1, 2) {
            let (fork, feature) = match rng.below(6) {
                0 => (format!("\\E a \\in 1..{} : TRUE", wide(rng)), "exists_fork"),
                1 => (
                    format!(
                        "\\E a \\in 1..{}, b \\in 1..{} : a + b > x",
                        wide(rng),
                        rng.range(2, 9)
                    ),
                    "state_fork",
                ),
                2 => ("TRUE \\/ TRUE \\/ x # 99".to_string(), "or_fork"),
                3 => (
                    format!("\\A j \\in 1..{} : (TRUE \\/ TRUE)", rng.range(2, 6)),
                    "forall_fork",
                ),
                4 => (
                    format!(
                        "IF x > {} THEN \\E a \\in 1..{} : TRUE ELSE TRUE",
                        rng.range(0, k - 1),
                        wide(rng)
                    ),
                    "if_fork",
                ),
                _ => (
                    format!(
                        "CASE x = 0 -> \\E a \\in 1..{} : TRUE [] x = 1 -> (TRUE \\/ TRUE) [] OTHER -> TRUE",
                        wide(rng)
                    ),
                    "case_fork",
                ),
            };
            features.insert(feature);
            conj.push(format!("({fork})"));
        }
        let (update, feature) = match rng.below(5) {
            0 => (format!("x' = (x + 1) % {k} /\\ UNCHANGED f"), "step"),
            1 => (
                format!(
                    "\\E i \\in 1..{n} : f' = [f EXCEPT ![i] = IF @ < 2 THEN @ + 1 ELSE 0] /\\ UNCHANGED x"
                ),
                "except",
            ),
            2 => (
                format!("f' = [f EXCEPT ![1] = (x + @) % 3, ![{n}] = 1] /\\ UNCHANGED x"),
                "multi_except",
            ),
            3 => ("x' = x /\\ f' = f".to_string(), "self_loop"),
            _ => (
                format!("(x' = (x + 1) % {k} \\/ x' = (x + 1) % {k}) /\\ UNCHANGED f"),
                "duplicate_branch",
            ),
        };
        features.insert(feature);
        conj.push(update);
        let name = format!("A{}", i + 1);
        let _ = writeln!(body, "{name} == {}", conj.join(" /\\ "));
        names.push(name);
    }
    let _ = writeln!(body, "Next == {}", names.join(" \\/ "));
    let _ = writeln!(
        body,
        "TypeOK == x \\in 0..{} /\\ f \\in [1..{n} -> 0..2]",
        k - 1
    );
    let _ = writeln!(
        body,
        "Inv == ~(x = {} /\\ f[1] = {})",
        rng.range(0, k - 1),
        rng.range(0, 2)
    );
    let invs = if rng.chance(1, 2) {
        vec!["TypeOK".into(), "Inv".into()]
    } else {
        vec!["TypeOK".into()]
    };
    TextSpec {
        module: wrap("", &body),
        cfg: cfg(&[], &invs, "", false),
        features,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names a module defines or declares
    fn defined(module: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for line in module.lines() {
            if let Some(rest) = line
                .strip_prefix("CONSTANTS ")
                .or_else(|| line.strip_prefix("VARIABLES "))
            {
                out.extend(rest.split(',').map(|n| n.trim().to_string()));
            } else if let Some((head, _)) = line.split_once(" ==") {
                let name = head.split('(').next().unwrap_or(head).trim();
                out.insert(name.to_string());
            }
        }
        out
    }

    #[test]
    fn a_seed_names_one_case_per_template() {
        for t in Template::ADVERSARIAL {
            let a = t.generate(7).unwrap();
            assert_eq!(a, t.generate(7).unwrap(), "{}", t.label());
            let distinct: BTreeSet<String> =
                (0..50).map(|s| t.generate(s).unwrap().module).collect();
            assert!(
                distinct.len() > 25,
                "{}: {} cases",
                t.label(),
                distinct.len()
            );
        }
        assert_eq!(Template::Random.generate(7), None);
    }

    #[test]
    fn every_cfg_name_is_defined_in_its_module() {
        for t in Template::ADVERSARIAL {
            for seed in 0..300 {
                let c = t.generate(seed).unwrap();
                assert!(
                    c.module.starts_with("---- MODULE Fuzz ----\n"),
                    "{}",
                    c.module
                );
                assert!(c.module.ends_with("====\n"), "{}", c.module);
                let names = defined(&c.module);
                for line in c.cfg.lines() {
                    let (key, rest) = line.split_once(' ').expect("a cfg line has a value");
                    let used: Vec<&str> = match key {
                        "INVARIANT" | "CONSTRAINT" | "SYMMETRY" | "INIT" | "NEXT" => {
                            vec![rest]
                        }
                        // `name = name` pairs: each model value is a declared constant
                        "CONSTANTS" => rest.split(" = ").flat_map(|s| s.split(' ')).collect(),
                        "CHECK_DEADLOCK" => vec![],
                        other => panic!("{}: unexpected cfg key {other}", t.label()),
                    };
                    for n in used {
                        assert!(
                            names.contains(n),
                            "{} seed {seed}: {n} is not defined\n{}\n{}",
                            t.label(),
                            c.module,
                            c.cfg
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn each_template_reaches_its_bug_class() {
        let features = |t: Template| -> BTreeSet<&'static str> {
            (0..200)
                .flat_map(|s| t.generate(s).unwrap().features)
                .collect()
        };
        let o = features(Template::Override);
        for f in [
            "override_left",
            "override_right",
            "override_swap",
            "mixed_keys",
            "tuple_ne",
            "record_ne",
            "domain_drop",
        ] {
            assert!(o.contains(f), "override never reaches {f}");
        }
        let s = features(Template::Symmetry);
        for f in [
            "unordered_names",
            "constraint",
            "handoff",
            "asymmetric_invariant",
        ] {
            assert!(s.contains(f), "symmetry never reaches {f}");
        }
        let h = features(Template::HostileText);
        for f in ["non_ascii", "escapes"] {
            assert!(h.contains(f), "hostile-text never reaches {f}");
        }
        let m = features(Template::Multiplicity);
        for f in [
            "exists_fork",
            "or_fork",
            "forall_fork",
            "if_fork",
            "case_fork",
            "multi_except",
            "duplicate_branch",
        ] {
            assert!(m.contains(f), "multiplicity never reaches {f}");
        }
        // a fork past 16 copies, which a 4-bit count would wrap
        assert!(
            (0..50).any(|s| {
                let text = Template::Multiplicity.generate(s).unwrap().module;
                (17..=40).any(|n| text.contains(&format!("1..{n} : TRUE")))
            }),
            "no fork past 16"
        );
    }

    #[test]
    fn model_values_never_collide_with_bound_names() {
        let bound = [
            "p", "u", "w", "other", "Procs", "NoOne", "Perms", "Bound", "pc", "owner", "cnt",
        ];
        for n in SYM_NAMES {
            assert!(!bound.contains(n), "{n}");
        }
    }

    #[test]
    fn hostile_names_never_collide_with_the_templates_own() {
        let own = ["Init", "Next", "TypeOK", "Inv1", "Inv2", "vars", "k", "i"];
        for n in HOSTILE_IDENTS {
            assert!(!own.contains(n), "{n}");
            assert!(n.chars().any(|c| c.is_ascii_alphabetic()), "{n}");
        }
        let strings: BTreeSet<&str> = HOSTILE_STRINGS.iter().copied().collect();
        assert_eq!(strings.len(), HOSTILE_STRINGS.len(), "a duplicated string");
    }
}

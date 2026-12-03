//! Module sources built into the generator, so specs that extend CommunityModules or TLC's
//! own extra modules generate without `--lib`, and the operators of those modules that TLC
//! implements in Java with a meaning their TLA+ definitions do not have
//!
//! A module is looked up in the spec's directory, then in each `--lib` directory, and only
//! then here, so a copy on disk always wins

use std::collections::HashSet;
use std::rc::Rc;
use warpspec_syntax::lower::{Ast, Def, Module};

/// The name a refused operator's body is rewritten to call; it is not an identifier, so no
/// module can define or write it
pub const JAVA_OVERRIDE: &str = "!java-override";

/// The name a natively computed operator's body is rewritten to call where a named instance
/// reads it, which the evaluator's native operators do not reach
pub const QUALIFIED_NATIVE: &str = "!qualified-native";

macro_rules! bundle {
    ($($dir:literal / $name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../modules/", $dir, $name, ".tla")))),*]
    };
}

/// (module name, source): CommunityModules at `cbf7a66`, TLC's `TLCExt` and `Randomization`
/// from tla2tools.jar v1.8.0 (`40a7882`), TLC's `Bags` with `EXTENDS TLC`, as tla-mc vendored
/// it, and the TLAPS proof modules from tlapm (`8759f9c`); the proof modules are loaded only so
/// a spec that extends one checks, since no model evaluates them
const SOURCES: &[(&str, &str)] = bundle![
    "" / "Bags",
    "tlapm/" / "TLAPS",
    "tlapm/" / "NaturalsInduction",
    "tlapm/" / "WellFoundedInduction",
    "tlapm/" / "FiniteSetTheorems",
    "tlapm/" / "SequenceTheorems",
    "CommunityModules/" / "SequencesExtTheorems",
    "CommunityModules/" / "FunctionTheorems",
    "tla2tools/" / "TLCExt",
    "tla2tools/" / "Randomization",
    "CommunityModules/" / "BagsExt",
    "CommunityModules/" / "Bitwise",
    "CommunityModules/" / "CBOR",
    "CommunityModules/" / "CSV",
    "CommunityModules/" / "Combinatorics",
    "CommunityModules/" / "DifferentialEquations",
    "CommunityModules/" / "DyadicRationals",
    "CommunityModules/" / "FiniteSetsExt",
    "CommunityModules/" / "Folds",
    "CommunityModules/" / "Functions",
    "CommunityModules/" / "GraphViz",
    "CommunityModules/" / "Graphs",
    "CommunityModules/" / "HTML",
    "CommunityModules/" / "IOUtils",
    "CommunityModules/" / "Json",
    "CommunityModules/" / "Quorum",
    "CommunityModules/" / "Relation",
    "CommunityModules/" / "SVG",
    "CommunityModules/" / "SequencesExt",
    "CommunityModules/" / "ShiViz",
    "CommunityModules/" / "Statistics",
    "CommunityModules/" / "UndirectedGraphs",
    "CommunityModules/" / "VectorClocks",
];

/// Every built-in module, as (name, source)
pub fn all() -> impl Iterator<Item = (&'static str, &'static str)> {
    SOURCES.iter().copied()
}

/// The built-in source of module `name`
pub fn source(name: &str) -> Option<&'static str> {
    SOURCES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Operators TLC replaces with Java whose TLA+ definitions do not say what the Java does:
/// they are placeholders (`TRUE`, `CHOOSE v : TRUE`) for I/O, randomness, the current trace
/// or TLC's registers, TLCCache reuses a value TLC computed earlier, or they format or order
/// values the way TLC's Java does rather than as the definition says. The definition is never
/// staged: on constant arguments, `const_eval::Builtins::java` computes what the Java does
/// for SetToSeq, IOEnv, atoi, the Json operators and CSVWrite, and every other call is refused.
/// TestRandomSetOfSubsets is not overridden itself, but calls RandomSetOfSubsets. TLC binds an override by module and operator
/// name, wherever the module's source comes from, so these are refused for a module of
/// that name read from disk as well
const REFUSED: &[(&str, &[&str])] = &[
    (
        "TLCExt",
        &[
            "AssertError",
            "TLCGetOrDefault",
            "TLCGetAndSet",
            "Trace",
            "CounterExample",
            "ToTrace",
            "TLCModelValue",
            "TLCDefer",
            "TLCCache",
            "PickSuccessor",
            "TLCFP",
            "TLCEvalDefinition",
        ],
    ),
    (
        "Randomization",
        &[
            "RandomSubset",
            "RandomSetOfSubsets",
            "TestRandomSetOfSubsets",
        ],
    ),
    (
        "IOUtils",
        &[
            "IOSerialize",
            "IODeserialize",
            "Serialize",
            "Deserialize",
            "IOExec",
            "IOEnvExec",
            "IOExecTemplate",
            "IOEnvExecTemplate",
            "IOEnv",
            "atoi",
        ],
    ),
    (
        "CSV",
        &["CSVWrite", "CSVWriteRecord", "CSVRead", "CSVRecords"],
    ),
    (
        "Json",
        &[
            "ToJson",
            "ToJsonArray",
            "ToJsonObject",
            "JsonSerialize",
            "JsonDeserialize",
            "ndJsonSerialize",
            "ndJsonDeserialize",
        ],
    ),
    (
        "CBOR",
        &["ToCBOR", "FromCBOR", "CBORSerialize", "CBORDeserialize"],
    ),
    ("Statistics", &["ChiSquare"]),
    (
        "SVG",
        &[
            "NodeOfRingNetwork",
            "NodesOfDirectedMultiGraph",
            "PointOnLine",
            "SVGElemToString",
            "SVGSerialize",
        ],
    ),
    ("GraphViz", &["DotDiGraph"]),
    ("VectorClocks", &["CausalOrder"]),
    ("ShiViz", &["Host", "Clock"]),
    // TLC's Java orders the sequence by its own set enumeration, not by the definition's
    // CHOOSE over injective functions
    ("SequencesExt", &["SetToSeq", "SetToSeqs"]),
];

/// How TLC binds the Java that a native operator reproduces
#[derive(Clone, Copy, PartialEq, Eq)]
enum Binding {
    /// The Java overrides the operator itself, by module and operator name, so it applies
    /// to a module of that name whatever its source
    Operator,
    /// The Java overrides a `LOCAL` helper the operator calls, so the operator means the
    /// Java only when its module is the built-in text
    Helper,
}

/// Operators TLC overrides in Java that the evaluator implements itself as TLC does, by module:
/// Graphs' AreConnectedIn (directed reachability; the definition ranges over the infinite
/// Seq(G.node)), Bitwise's `^^`, `&` and `|` (the machine operations
/// of the helpers Xor, And and Or, where the definitions recurse on the bits), Bitwise's
/// shiftR and Not (32-bit logical shift and complement, which differ from the definitions
/// for a negative argument), SequencesExt's LongestCommonPrefix, and DyadicRationals'
/// Reduce (a gcd, where the definition's GCD takes Max of an empty set for a zero numerator)
const NATIVE: &[(&str, &str, Binding)] = &[
    ("Graphs", "AreConnectedIn", Binding::Operator),
    ("Bitwise", "^^", Binding::Helper),
    ("Bitwise", "&", Binding::Helper),
    ("Bitwise", "|", Binding::Helper),
    ("Bitwise", "shiftR", Binding::Operator),
    ("Bitwise", "Not", Binding::Operator),
    ("SequencesExt", "LongestCommonPrefix", Binding::Operator),
    ("DyadicRationals", "Reduce", Binding::Operator),
];

/// Whether `src`, the source of module `name`, is the built-in text. Line endings are not
/// compared, so a copy checked out with CRLF line endings, as git does on Windows, still is
pub fn is_builtin_text(name: &str, src: &str) -> bool {
    source(name).is_some_and(|b| b.lines().eq(src.lines()))
}

/// The operators of `NATIVE` whose definition in scope is their module's own: the last
/// module defining the name, as a later definition replaces an earlier one. `builtin_text`
/// names the modules whose source is the built-in text; a name in `substituted` (a cfg
/// `x <- y`) and every operator of a module in `scoped` (a cfg `x <- [M] y`) is left to
/// its replacement
pub fn natives(
    modules: &[Module],
    builtin_text: &HashSet<String>,
    substituted: &HashSet<&str>,
    scoped: &HashSet<&str>,
) -> HashSet<&'static str> {
    NATIVE
        .iter()
        .filter(|(m, op, binding)| {
            !substituted.contains(op)
                && !scoped.contains(m)
                && (*binding == Binding::Operator || builtin_text.contains(*m))
                && modules
                    .iter()
                    .rev()
                    .find(|x| x.defs.iter().any(|d| d.name == *op))
                    .is_some_and(|x| x.name == *m)
        })
        .map(|(_, op, _)| *op)
        .collect()
}

/// Whether the generator computes operator `op` of module `module` natively, as TLC's Java
/// override does, when it is in scope
pub fn has_native(module: &str, op: &str) -> bool {
    NATIVE.iter().any(|(m, o, _)| *m == module && *o == op)
}

/// Whether TLC overrides operator `op` of module `module` in a way the generator refuses
pub fn refused(module: &str, op: &str) -> bool {
    REFUSED
        .iter()
        .any(|(m, ops)| *m == module && ops.contains(&op))
}

const OVERRIDE_ERROR: &str = "is implemented by TLC in Java (I/O, randomness, the trace or its own value order), which the generator does not reproduce";

/// The staging error for a call of refused operator `op` (`Module!Op`)
pub fn override_error(op: &str) -> String {
    format!("{op} {OVERRIDE_ERROR}")
}

const QUALIFIED_ERROR: &str = "is computed by TLC in Java, which the generator reproduces only for the operator in scope unqualified, not through a named instance";

/// The staging error for a call of natively computed operator `op` (`Module!Op`) through a
/// named instance
pub fn qualified_native_error(op: &str) -> String {
    format!("{op} {QUALIFIED_ERROR}")
}

/// Whether staging error `e` comes from a refused operator, which no fallback may hide
pub fn is_override_error(e: &str) -> bool {
    e.contains(OVERRIDE_ERROR) || e.contains(QUALIFIED_ERROR)
}

/// Rewrites the body of each refused operator of `m` to call `JAVA_OVERRIDE` with its name
/// and its value parameters, so the generator computes the Java's result on constant
/// arguments where `const_eval` can, and otherwise refuses a model that evaluates it; one
/// that never does still generates
pub fn refuse_overrides(m: &mut Module) {
    for d in &mut m.defs {
        if refused(&m.name, &d.name) {
            let mut args = vec![Ast::Str(format!("{}!{}", m.name, d.name))];
            // an operator parameter is no value, so the call stays refused
            if d.op_arity.iter().all(|&k| k == 0) {
                args.extend(d.params.iter().map(|p| Ast::Ident(p.clone())));
            }
            *d = Rc::new(Def {
                name: d.name.clone(),
                params: d.params.clone(),
                op_arity: d.op_arity.clone(),
                body: Ast::Apply(JAVA_OVERRIDE.into(), args),
            });
        }
    }
}

/// Rewrites, in `m` as a named instance reads it, the body of each operator TLC computes in
/// Java and the evaluator computes natively to fail staging with its name: the evaluator
/// binds its native operators by their unqualified names, and the definitions differ from
/// the Java, as Bitwise's shiftR does for a negative argument. `builtin_text` names the
/// modules whose source is the built-in text, without which a helper's Java does not apply
pub fn refuse_qualified_natives(m: &mut Module, builtin_text: &HashSet<String>) {
    for d in &mut m.defs {
        // a definition a bare INSTANCE brought in is bound by the module that wrote it
        let (om, on) = m
            .origins
            .get(&d.name)
            .cloned()
            .unwrap_or_else(|| (m.name.clone(), d.name.clone()));
        let java = NATIVE.iter().any(|(module, op, binding)| {
            *module == om
                && *op == on
                && (*binding == Binding::Operator || builtin_text.contains(&om))
        });
        if java {
            *d = Rc::new(Def {
                name: d.name.clone(),
                params: d.params.clone(),
                op_arity: d.op_arity.clone(),
                body: Ast::Apply(
                    QUALIFIED_NATIVE.into(),
                    vec![Ast::Str(format!("{om}!{on}"))],
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_module_names_itself() {
        for (name, src) in SOURCES {
            // the name follows MODULE, possibly with the dashes right after it
            let named = src
                .lines()
                .find_map(|l| l.split_once("MODULE "))
                .map(|(_, rest)| {
                    rest.trim_start()
                        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .next()
                        .unwrap_or_default()
                });
            assert_eq!(named, Some(*name));
        }
    }

    #[test]
    fn builtin_text_ignores_line_endings() {
        let lf = source("Folds").expect("Folds is bundled");
        let crlf = lf.replace("\r\n", "\n").replace('\n', "\r\n");
        assert!(is_builtin_text("Folds", lf));
        assert!(is_builtin_text("Folds", &crlf));
        assert!(!is_builtin_text(
            "Folds",
            &lf.replacen("MapThenFoldSet", "MapThenFold", 1)
        ));
        assert!(!is_builtin_text("Folds", ""));
    }

    #[test]
    fn every_refused_operator_is_defined_in_its_bundled_module() {
        for (m, ops) in REFUSED {
            let src = source(m).unwrap_or_else(|| panic!("{m} is not bundled"));
            for op in *ops {
                assert!(
                    src.lines().any(|l| l.trim_start().starts_with(op)
                        || l.trim_start()
                            .strip_prefix("LOCAL ")
                            .is_some_and(|r| r.starts_with(op))),
                    "{m}!{op} is not defined in the bundled source"
                );
            }
        }
    }
}

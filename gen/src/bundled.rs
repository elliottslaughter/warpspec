//! Module sources built into the generator, so specs that extend CommunityModules or TLC's
//! own extra modules generate without `--lib`, and the operators of those modules that TLC
//! implements in Java with a meaning their TLA+ definitions do not have
//!
//! A module is looked up in the spec's directory, then in each `--lib` directory, and only
//! then here, so a copy on disk always wins

use std::collections::HashSet;
use std::rc::Rc;
use tla_mc::ast::{Ast, Def, Module};

/// The name a refused operator's body is rewritten to call; it is not an identifier, so no
/// module can define or write it
pub const JAVA_OVERRIDE: &str = "!java-override";

macro_rules! bundle {
    ($($dir:literal / $name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("../modules/", $dir, $name, ".tla")))),*]
    };
}

/// (module name, source): CommunityModules at `cbf7a66`, TLC's `TLCExt` and `Randomization`
/// from tla2tools.jar v1.8.0 (`40a7882`), and TLC's `Bags` with `EXTENDS TLC`, as tla-mc
/// vendors it; theorem modules are left out, since no model evaluates them
const SOURCES: &[(&str, &str)] = bundle![
    "" / "Bags",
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

/// The built-in source of module `name`
pub fn source(name: &str) -> Option<&'static str> {
    SOURCES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Operators TLC replaces with Java whose result the generator cannot reproduce: their TLA+
/// definitions are placeholders (`TRUE`, `CHOOSE v : TRUE`) for I/O, randomness, the
/// current trace or TLC's registers, or they format or order values the way TLC's Java
/// does rather than as the definition says. TLC binds an override by module and operator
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

/// Operators TLC overrides in Java that the evaluator implements itself as TLC does, by module:
/// Graphs' AreConnectedIn (directed reachability; the definition ranges over the infinite
/// Seq(G.node)), Bitwise's `^^`, `&` and `|` (read as `\ominus`; the machine operations,
/// where the definitions recurse on the bits), SequencesExt's LongestCommonPrefix, and
/// DyadicRationals' Reduce (a gcd, where the definition's GCD takes Max of an empty set for
/// a zero numerator)
const NATIVE: &[(&str, &str)] = &[
    ("Graphs", "AreConnectedIn"),
    ("Bitwise", "^^"),
    ("Bitwise", "&"),
    ("Bitwise", "\\ominus"),
    ("SequencesExt", "LongestCommonPrefix"),
    ("DyadicRationals", "Reduce"),
];

/// The operators of `NATIVE` whose definition in scope is their module's own: the last
/// module defining the name, as a later definition replaces an earlier one
pub fn natives(modules: &[Module]) -> HashSet<&'static str> {
    NATIVE
        .iter()
        .filter(|(m, op)| {
            modules
                .iter()
                .rev()
                .find(|x| x.defs.iter().any(|d| d.name == *op))
                .is_some_and(|x| x.name == *m)
        })
        .map(|(_, op)| *op)
        .collect()
}

/// Whether TLC overrides operator `op` of module `module` in a way the generator refuses
pub fn refused(module: &str, op: &str) -> bool {
    REFUSED
        .iter()
        .any(|(m, ops)| *m == module && ops.contains(&op))
}

/// Rewrites the body of each refused operator of `m` to fail staging with its name, so a
/// model that evaluates one is refused and one that never does still generates
pub fn refuse_overrides(m: &mut Module) {
    for d in &mut m.defs {
        if refused(&m.name, &d.name) {
            *d = Rc::new(Def {
                name: d.name.clone(),
                params: d.params.clone(),
                op_arity: d.op_arity.clone(),
                body: Ast::Apply(
                    JAVA_OVERRIDE.into(),
                    vec![Ast::Str(format!("{}!{}", m.name, d.name))],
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

//! The parser against SANY's verdicts on the fixture modules and the standard modules
//!
//! Each fixture under `tests/fixtures/parse` was run through SANY (tla2tools.jar, revision
//! 40a7882): the ones listed in [`SANY_PARSE_ERRORS`] are the ones SANY rejects while parsing,
//! and every other fixture gets past SANY's parser (a few then fail its semantic checks)

use std::fs;
use std::path::Path;

use warpspec_syntax::ast::{DefKind, ExprKind, Unit};
use warpspec_syntax::{Phase, parse};

/// Fixtures SANY's parser rejects
const SANY_PARSE_ERRORS: &[&str] = &[
    "BulletInsideParens",
    "FairnessAlone",
    "JunctionElseLeft",
    "LabelNoName",
    "MinusPrefixDecl",
    "MissingEnd",
    "OpArgBare",
    "PrecAndOr",
    "PrecEqChain",
    "PrecImplies",
    "PrecInIn",
    "PrecPrefixAfterExpr",
    "PrecSubsetBackslash",
    "PrecTimesNeg",
    "PrecUnionMinus",
    "ProofBadLevel",
    "StepOutsideProof",
    "StringBadEscape",
    "TimesAsArg",
    "TrailingOp",
    "TwoExprs",
    "UnterminatedComment",
];

fn fixtures() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/parse");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "tla"))
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            (name, fs::read_to_string(&path).unwrap())
        })
        .collect();
    out.sort();
    out
}

#[test]
fn fixtures_match_sany_parse_verdicts() {
    let all = fixtures();
    assert_eq!(all.len(), 63);
    let mut mismatches = Vec::new();
    for (name, src) in &all {
        let expect_error = SANY_PARSE_ERRORS.contains(&name.as_str());
        match parse(name, src) {
            Ok(module) => {
                assert_eq!(&*module.name.name, name.as_str());
                if expect_error {
                    mismatches.push(format!("{name}: parsed, SANY rejects"));
                }
            }
            Err(err) => {
                assert_eq!(err.phase, Phase::Parse);
                assert_eq!(err.module, *name);
                if !expect_error {
                    mismatches.push(format!("{name}: {err}"));
                }
            }
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn standard_modules_parse() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("stdlib");
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        let src = fs::read_to_string(&path).unwrap();
        let module = parse(&name, &src).unwrap_or_else(|err| panic!("{err}"));
        assert_eq!(&*module.name.name, name.as_str());
        names.push(name);
    }
    names.sort();
    assert_eq!(names.len(), 21);
    assert_eq!(&names[..4], ["Bags", "FiniteSets", "Integers", "Json"]);
}

#[test]
fn precedence_and_junctions_shape_the_tree() {
    let src = "---- MODULE Shape ----\n\
               A == 1 + 2 * 3\n\
               B == /\\ TRUE\n     /\\ \\/ FALSE\n        \\/ TRUE\n\
               ====\n";
    let module = parse("Shape", src).unwrap();
    let bodies: Vec<&ExprKind> = module
        .units
        .iter()
        .filter_map(|unit| match unit {
            Unit::Def(def) => match &def.kind {
                DefKind::Op { body, .. } => Some(&body.kind),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(bodies.len(), 2);

    // `*` binds tighter than `+`
    let ExprKind::Infix(plus, _, right) = bodies[0] else {
        panic!("{:?}", bodies[0]);
    };
    assert_eq!(&*plus.name, "+");
    let ExprKind::Infix(times, _, _) = &right.kind else {
        panic!("{right:?}");
    };
    assert_eq!(&*times.name, "*");

    // the disjunction list is the second conjunct
    let ExprKind::Conj(items) = bodies[1] else {
        panic!("{:?}", bodies[1]);
    };
    assert_eq!(items.len(), 2);
    let ExprKind::Disj(disjuncts) = &items[1].kind else {
        panic!("{:?}", items[1]);
    };
    assert_eq!(disjuncts.len(), 2);
}

#[test]
fn errors_carry_sany_positions() {
    let src = "---- MODULE Bad ----\nA == 1 +\n====\n";
    let err = parse("Bad", src).unwrap_err();
    let range = err.range.expect("a located error");
    // SANY: Encountered "====" at line 3, column 1
    assert_eq!(
        (range.begin_line, range.begin_col, err.module.as_str()),
        (3, 1, "Bad")
    );
}

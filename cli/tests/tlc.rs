//! `warpspec tlc` end to end: TLC's options, its `-tool` frames and plain messages, and TLC's
//! exit codes, shared with `warpspec check`, on the small models in `tests/specs/tlc`
//!
//! The exit codes in `CASES` are TLC's (2026.12.01, rev faafd17). With TLC's jar at hand
//! (`TLA2TOOLS_JAR`, or `tools/tla2tools.jar`) and `java` on the PATH,
//! `the_codes_are_tlcs` runs TLC on every case and checks them; TLC is a dev-time oracle only

#[path = "support/harness.rs"]
mod harness;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

use harness::{cache_dir, generator, json, repo, stdout};

const DIR: &str = "cli/tests/specs/tlc";

/// One check: TLC's options and spec, run in the repository, and the exit code TLC gives
struct Case {
    args: &'static [&'static str],
    exit: i32,
}

const fn case(args: &'static [&'static str], exit: i32) -> Case {
    Case { args, exit }
}

/// Each `-config` names a file beside the spec, which TLC finds there when the working
/// directory holds no such file
const CASES: &[Case] = &[
    case(&["cli/tests/specs/tlc/Counter"], 0),
    case(
        &[
            "-config",
            "CounterAssume.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        10,
    ),
    case(
        &[
            "-config",
            "CounterDeadlock.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        11,
    ),
    case(
        &[
            "-deadlock",
            "-config",
            "CounterDeadlock.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        0,
    ),
    case(
        &[
            "-config",
            "CounterInvariant.cfg",
            "cli/tests/specs/tlc/Counter.tla",
        ],
        12,
    ),
    case(
        &[
            "-dfid",
            "4",
            "-config",
            "CounterInvariant.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        12,
    ),
    case(
        &[
            "-simulate",
            "num=5",
            "-depth",
            "5",
            "-seed",
            "1",
            "-config",
            "CounterInvariant.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        12,
    ),
    case(
        &[
            "-simulate",
            "num=5",
            "-depth",
            "5",
            "-seed",
            "1",
            "cli/tests/specs/tlc/Counter",
        ],
        0,
    ),
    case(
        &[
            "-config",
            "CounterBoxProperty.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        12,
    ),
    case(
        &[
            "-config",
            "CounterBoxBoxProperty.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        12,
    ),
    case(
        &[
            "-config",
            "CounterInitProperty.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        13,
    ),
    case(
        &[
            "-config",
            "CounterActionProperty.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        13,
    ),
    case(
        &[
            "-config",
            "CounterLiveness.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        13,
    ),
    case(
        &[
            "-config",
            "CounterNextError.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        75,
    ),
    case(
        &[
            "-config",
            "CounterInvariantError.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        76,
    ),
    case(&["cli/tests/specs/tlc/ParseError"], 150),
    case(&["cli/tests/specs/tlc/SemanticError"], 150),
    // TLC reads the cfg first, so a missing spec with no cfg beside it is a cfg error
    case(
        &["-config", "Counter.cfg", "cli/tests/specs/tlc/Missing"],
        150,
    ),
    case(&["cli/tests/specs/tlc/Missing"], 151),
    case(
        &[
            "-config",
            "CounterUndefined.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    case(
        &[
            "-config",
            "CounterNoValue.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    case(
        &[
            "-config",
            "CounterMalformed.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    case(
        &["-config", "Nowhere.cfg", "cli/tests/specs/tlc/Counter"],
        151,
    ),
    case(&["cli/tests/specs/tlc/Table"], 0),
    case(
        &["-config", "TableArity.cfg", "cli/tests/specs/tlc/Table"],
        151,
    ),
    case(
        &["-config", "TableReplaced.cfg", "cli/tests/specs/tlc/Table"],
        0,
    ),
    // []Q, with Q == []P, through Q's name
    case(
        &[
            "-config",
            "CounterBoxName.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        12,
    ),
    case(&["cli/tests/specs/tlc/AssertAssume"], 10),
    case(
        &[
            "-config",
            "CounterSpecInit.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    case(
        &[
            "-config",
            "CounterReplaceTypo.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    case(
        &[
            "-config",
            "CounterReplaceVar.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    // a malformed cfg is reported before a spec that fails to parse or is missing
    case(
        &[
            "-config",
            "CounterMalformed.cfg",
            "cli/tests/specs/tlc/ParseError",
        ],
        151,
    ),
    case(
        &[
            "-config",
            "CounterMalformed.cfg",
            "cli/tests/specs/tlc/Missing",
        ],
        151,
    ),
    // []Q, with Q == []P and P replaced in the cfg, checks the replacement
    case(
        &[
            "-config",
            "CounterBoxReplaced.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        12,
    ),
    // the cfg's own errors come before a false ASSUME
    case(
        &[
            "-config",
            "CounterSpecInitAssume.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    case(
        &[
            "-config",
            "CounterUndefinedAssume.cfg",
            "cli/tests/specs/tlc/Counter",
        ],
        151,
    ),
    // and a spec that fails to parse comes before an unsupported cfg section
    case(
        &[
            "-config",
            "ParsePostcondition.cfg",
            "cli/tests/specs/tlc/ParseError",
        ],
        150,
    ),
    case(&["cli/tests/specs/tlc/SortSeqVariable"], 151),
    case(&["cli/tests/specs/tlc/AssumeNotBoolean"], 10),
];

/// `warpspec tlc` with TLC's command line `args`, on the CPU, sharing the tests' cache
fn tlc(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_warpspec"))
        .arg("tlc")
        .args(args)
        .env("WARPSPEC_GEN", generator())
        .env("WARPSPEC_CACHE_DIR", cache_dir())
        .env("WARPSPEC_NO_GPU", "1")
        .current_dir(repo())
        .output()
        .expect("run warpspec tlc")
}

/// `warpspec check --cpu --json` on what the TLC command line `args` checks
fn check(args: &[&str]) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_warpspec"));
    cmd.arg("check");
    let mut args = args.iter();
    let mut spec_and_cfg: (Option<String>, Option<String>) = (None, None);
    while let Some(&a) = args.next() {
        match a {
            "-config" => spec_and_cfg.1 = args.next().map(|c| format!("{DIR}/{c}")),
            "-deadlock" => {
                cmd.arg("--no-deadlock");
            }
            "-dfid" | "-depth" | "-seed" => {
                cmd.arg(format!("-{a}")).arg(args.next().expect("a value"));
            }
            "-simulate" => {
                let num = args.next().expect("num=N");
                cmd.arg("--simulate")
                    .arg("--num-traces")
                    .arg(num.trim_start_matches("num="));
            }
            spec => {
                let spec = spec.strip_suffix(".tla").unwrap_or(spec);
                spec_and_cfg.0 = Some(format!("{spec}.tla"));
            }
        }
    }
    let (spec, cfg) = spec_and_cfg;
    cmd.arg(spec.expect("a spec"));
    if let Some(cfg) = cfg {
        cmd.arg(cfg);
    }
    cmd.args(["--cpu", "--json", "--cache-dir"])
        .arg(cache_dir())
        .env("WARPSPEC_GEN", generator())
        .env_remove("WARPSPEC_CACHE_DIR")
        .current_dir(repo())
        .output()
        .expect("run warpspec check")
}

#[test]
fn tlc_and_check_exit_as_tlc_does() {
    std::thread::scope(|s| {
        let runs: Vec<_> = CASES
            .iter()
            .map(|c| s.spawn(move || (c, tlc(c.args), check(c.args))))
            .collect();
        for run in runs {
            let (c, tlc, check) = run.join().expect("the run finished");
            assert_eq!(
                tlc.status.code(),
                Some(c.exit),
                "warpspec tlc {:?}: {}\n{}",
                c.args,
                stdout(&tlc),
                String::from_utf8_lossy(&tlc.stderr)
            );
            let v = json(&check);
            assert_eq!(
                check.status.code(),
                Some(c.exit),
                "warpspec check {:?}: {v}",
                c.args
            );
            assert_eq!(v["exit_code"], c.exit, "{:?}: {v}", c.args);
            let kind = match c.exit {
                150 => Some("spec"),
                151 => Some("config"),
                _ => None,
            };
            if let Some(kind) = kind {
                assert_eq!(v["result"], "stopped", "{:?}: {v}", c.args);
                assert_eq!(v["error"]["kind"], kind, "{:?}: {v}", c.args);
            }
        }
    });
}

/// TLC's jar, when it is at hand
fn tlc_jar() -> Option<PathBuf> {
    let jar = std::env::var_os("TLA2TOOLS_JAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| repo().join("tools/tla2tools.jar"));
    let java = Command::new("java").arg("-version").output();
    (jar.is_file() && java.is_ok_and(|o| o.status.success())).then_some(jar)
}

#[test]
fn the_codes_are_tlcs() {
    let Some(jar) = tlc_jar() else {
        eprintln!("skipped: no TLC (set TLA2TOOLS_JAR, or put tla2tools.jar in tools/) or no java");
        return;
    };
    let meta = tempfile::tempdir().expect("a temporary directory");
    std::thread::scope(|s| {
        let runs: Vec<_> = CASES
            .iter()
            .map(|c| {
                let (jar, meta) = (&jar, meta.path());
                s.spawn(move || {
                    let dir = meta.join(c.args.join("_").replace('/', "-"));
                    let out = Command::new("java")
                        .arg("-cp")
                        .arg(jar)
                        // without -noGenerateSpecTE TLC writes trace specs beside the fixtures
                        .args(["tlc2.TLC", "-noGenerateSpecTE", "-workers", "1", "-metadir"])
                        .arg(&dir)
                        .args(c.args)
                        .current_dir(repo())
                        .output()
                        .expect("run TLC");
                    (c, out)
                })
            })
            .collect();
        for run in runs {
            let (c, out) = run.join().expect("TLC finished");
            assert_eq!(
                out.status.code(),
                Some(c.exit),
                "TLC {:?}: {}",
                c.args,
                stdout(&out)
            );
        }
    });
}

/// The frames of `-tool` output, as (code, class, text), checking each closes as it opened
fn frames(out: &str) -> Vec<(u16, u8, String)> {
    let mut frames = Vec::new();
    let mut lines = out.lines();
    while let Some(line) = lines.next() {
        let head = line
            .strip_prefix("@!@!@STARTMSG ")
            .and_then(|l| l.strip_suffix(" @!@!@"))
            .unwrap_or_else(|| panic!("a line outside a frame: {line:?}\n{out}"));
        let (code, class) = head.split_once(':').expect("code:class");
        let (code, class) = (
            code.parse().expect("a code"),
            class.parse().expect("a class"),
        );
        let mut text = Vec::new();
        let end = format!("@!@!@ENDMSG {code} @!@!@");
        for l in lines.by_ref() {
            if l == end {
                break;
            }
            assert!(!l.starts_with("@!@!@"), "frame {code} not closed:\n{out}");
            text.push(l);
        }
        frames.push((code, class, text.join("\n")));
    }
    frames
}

#[test]
fn tool_frames_every_message_as_tlc_does() {
    let inv = tlc(&[
        "-tool",
        "-config",
        "CounterInvariant.cfg",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(inv.status.code(), Some(12));
    let f = frames(&stdout(&inv));
    let codes: Vec<u16> = f.iter().map(|(c, ..)| *c).collect();
    assert_eq!(
        codes,
        [
            2262, 2187, 2220, 2219, 2185, 2189, 2110, 2121, 2217, 2217, 2217, 2186
        ],
        "{f:#?}"
    );
    let errors: Vec<&str> = f
        .iter()
        .filter(|(_, class, _)| *class == 1)
        .map(|(.., t)| t.as_str())
        .collect();
    assert_eq!(
        errors,
        [
            "Invariant Bounded is violated.",
            "The behavior up to this point is:"
        ]
    );
    let states: Vec<&str> = f
        .iter()
        .filter(|(_, class, _)| *class == 4)
        .map(|(.., t)| t.as_str())
        .collect();
    assert_eq!(
        states,
        [
            "1: <Initial predicate>\nx = 0\n",
            "2: <Next>\nx = 1\n",
            "3: <Next>\nx = 2\n",
        ]
    );

    let live = tlc(&[
        "-tool",
        "-config",
        "CounterLiveness.cfg",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(live.status.code(), Some(13));
    let f = frames(&stdout(&live));
    let tail: Vec<(u16, u8, &str)> = f
        .iter()
        .skip_while(|(c, ..)| *c != 2116)
        .map(|(c, class, t)| (*c, *class, t.as_str()))
        .collect();
    assert_eq!(
        tail[..4],
        [
            (2116, 1, "Temporal property ReachesFive was violated.\n"),
            (
                2264,
                1,
                "The following behavior constitutes a counter-example:\n"
            ),
            (2217, 4, "1: <Initial predicate>\nx = 0\n"),
            (2218, 4, "2: Stuttering"),
        ],
        "{f:#?}"
    );
    assert!(
        tail.contains(&(
            2199,
            0,
            "4 states generated, 3 distinct states found, 0 states left on queue."
        )),
        "{f:#?}"
    );

    let parse = tlc(&["-tool", "cli/tests/specs/tlc/ParseError"]);
    assert_eq!(parse.status.code(), Some(150));
    let f = frames(&stdout(&parse));
    assert!(
        f.iter().any(|(c, class, t)| (*c, *class) == (3002, 1)
            && t == "Parsing or semantic analysis failed."),
        "{f:#?}"
    );
    assert!(!f.iter().any(|(c, ..)| *c == 2219), "{f:#?}");
}

/// The codes of `frames`
fn codes(frames: &[(u16, u8, String)]) -> Vec<u16> {
    frames.iter().map(|(c, ..)| *c).collect()
}

#[test]
fn tool_frames_what_tlc_frames_past_the_verdict() {
    // an action property's counterexample, as TLC frames it
    let act = tlc(&[
        "-tool",
        "-config",
        "CounterActionProperty.cfg",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(act.status.code(), Some(13));
    let f = frames(&stdout(&act));
    let tail: Vec<(u16, u8, &str)> = f
        .iter()
        .skip_while(|(c, ..)| *c != 2112)
        .take(6)
        .map(|(c, class, t)| (*c, *class, t.as_str()))
        .collect();
    assert_eq!(
        tail,
        [
            (2112, 1, "Action property Increases is violated."),
            (2121, 1, "The behavior up to this point is:"),
            (2217, 4, "1: <Initial predicate>\nx = 0\n"),
            (2217, 4, "2: <Next>\nx = 1\n"),
            (2217, 4, "3: <Next>\nx = 2\n"),
            (2217, 4, "4: <Next>\nx = 0\n"),
        ],
        "{f:#?}"
    );

    // -dfid claims completion, with TLC's depth-first codes, only for a bound two past the
    // deepest of Counter's three levels, as TLC does
    for (depth, verdict) in [(1, 1000), (4, 1000), (5, 2193)] {
        let out = tlc(&[
            "-tool",
            "-dfid",
            &depth.to_string(),
            "cli/tests/specs/tlc/Counter",
        ]);
        assert_eq!(out.status.code(), Some(0));
        let f = frames(&stdout(&out));
        assert_eq!(
            codes(&f),
            [2262, 2271, 2220, 2219, 2185, 2208, verdict, 2204, 2186],
            "-dfid {depth}: {f:#?}"
        );
    }
    let full = tlc(&["-tool", "-dfid", "10", "cli/tests/specs/tlc/Counter"]);
    let f = frames(&stdout(&full));
    // generated counts every iteration's expansions, so only the distinct states are fixed
    assert!(
        f.iter()
            .any(|(c, _, t)| *c == 2204
                && t.ends_with(" states generated, 3 distinct states found.")),
        "{f:#?}"
    );

    // a failure stops -dfid with TLC's counts around it, and a deadlocked behavior's states
    // without their actions
    let invariant = tlc(&[
        "-tool",
        "-dfid",
        "6",
        "-config",
        "CounterInvariant.cfg",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(invariant.status.code(), Some(12));
    let f = frames(&stdout(&invariant));
    assert_eq!(
        codes(&f),
        [
            2262, 2271, 2220, 2219, 2185, 2208, 2110, 2121, 2217, 2217, 2217, 2204, 2186
        ],
        "{f:#?}"
    );
    let deadlock = tlc(&[
        "-tool",
        "-dfid",
        "6",
        "-config",
        "CounterDeadlock.cfg",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(deadlock.status.code(), Some(11));
    let f = frames(&stdout(&deadlock));
    assert_eq!(
        codes(&f),
        [
            2262, 2271, 2220, 2219, 2185, 2208, 2114, 2121, 2216, 2216, 2216, 2204, 2186
        ],
        "{f:#?}"
    );
    assert!(
        f.iter().any(|(c, _, t)| *c == 2216 && t == "2:\nx = 1\n"),
        "{f:#?}"
    );
    assert!(
        f.iter()
            .any(|(c, _, t)| *c == 2204 && t.ends_with(" 3 distinct states found.")),
        "{f:#?}"
    );

    // an ASSUME whose Assert fails is TLC's failed evaluation, never a pass, warnings or not
    let assume = tlc(&["-tool", "-nowarning", "cli/tests/specs/tlc/AssertAssume"]);
    assert_eq!(assume.status.code(), Some(10), "{}", stdout(&assume));
    let f = frames(&stdout(&assume));
    assert_eq!(
        codes(&f),
        [2262, 2187, 2220, 2219, 2185, 2105, 2186],
        "{f:#?}"
    );
    // so is one that is not a Boolean
    let number = tlc(&[
        "-tool",
        "-nowarning",
        "cli/tests/specs/tlc/AssumeNotBoolean",
    ]);
    assert_eq!(number.status.code(), Some(10), "{}", stdout(&number));
    let f = frames(&stdout(&number));
    assert_eq!(
        codes(&f),
        [2262, 2187, 2220, 2219, 2185, 2105, 2186],
        "{f:#?}"
    );
}

#[test]
fn plain_output_reads_as_tlcs() {
    let out = tlc(&[
        "-config",
        "CounterInvariant.cfg",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(out.status.code(), Some(12));
    let text = stdout(&out);
    assert!(
        text.contains(concat!(
            "Error: Invariant Bounded is violated.\n",
            "Error: The behavior up to this point is:\n",
            "State 1: <Initial predicate>\nx = 0\n\n",
            "State 2: <Next>\nx = 1\n\n",
        )),
        "{text}"
    );
    assert!(
        text.lines()
            .last()
            .is_some_and(|l| l.starts_with("Finished in ")),
        "{text}"
    );

    let ok = tlc(&["-workers", "2", "cli/tests/specs/tlc/Counter"]);
    let text = stdout(&ok);
    assert_eq!(ok.status.code(), Some(0), "{text}");
    for line in [
        // the backend's name is warpspec's, not TLC's
        "Running breadth-first search Model-Checking with 2 workers on the CPU.\n",
        "Finished computing initial states: 1 distinct state generated at ",
        "Model checking completed. No error has been found.",
        "4 states generated, 3 distinct states found, 0 states left on queue.",
        "The depth of the complete state graph search is 3.",
    ] {
        assert!(text.contains(line), "{line:?} in:\n{text}");
    }
}

#[test]
fn ignores_tlc_tuning_and_refuses_what_it_cannot_honour() {
    let tuned = tlc(&[
        "-cleanup",
        "-fpmem",
        "0.5",
        "-coverage",
        "1",
        "cli/tests/specs/tlc/Counter",
    ]);
    let text = stdout(&tuned);
    assert_eq!(tuned.status.code(), Some(0), "{text}");
    assert!(text.contains("Warning: -fpmem is ignored: "), "{text}");
    // the warning names warpspec's own coverage, not a coverage it lacks
    assert!(
        text.contains(
            "Warning: -coverage is ignored: `warpspec check --coverage` reports each action's coverage.\n"
        ),
        "{text}"
    );
    let quiet = tlc(&["-nowarning", "-cleanup", "cli/tests/specs/tlc/Counter"]);
    assert!(!stdout(&quiet).contains("Warning:"), "{}", stdout(&quiet));

    let dump = tlc(&[
        "-tool",
        "-dump",
        "dot",
        "states.dot",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(dump.status.code(), Some(1));
    let f = frames(&stdout(&dump));
    // TLC names its version before it reads the command line
    assert_eq!(f.len(), 2, "{f:#?}");
    assert_eq!((f[0].0, f[0].1), (2262, 0));
    let (code, class, text) = &f[1];
    assert_eq!((*code, *class), (1102, 1));
    assert!(
        text.starts_with(
            "the TLC option -dump is not supported: `warpspec check --dump-dot FILE` writes the state graph as DOT"
        ),
        "{text}"
    );
    assert!(!Path::new(&repo()).join("states.dot").exists());

    for (args, want) in [
        (
            &["-bogus", "cli/tests/specs/tlc/Counter"][..],
            "Error: unrecognized option: -bogus",
        ),
        (&["-workers"], "Error: the option -workers needs a value"),
        (&[], "Error: missing input TLA+ module"),
        (
            &["-simulate", "-continue", "cli/tests/specs/tlc/Counter"],
            "Error: warpspec does not run -simulate together with -continue",
        ),
    ] {
        let out = tlc(args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        let text = stdout(&out);
        let error = text.lines().nth(1).unwrap_or_default();
        assert!(error.starts_with(want), "{args:?}: {text}");
    }
    // a number TLC parses, though it ignores the option, is not the next option
    let coverage = tlc(&[
        "-tool",
        "-coverage",
        "-deadlock",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(coverage.status.code(), Some(1));
    let f = frames(&stdout(&coverage));
    assert_eq!(f[1].0, 1102, "{f:#?}");
    assert!(
        f[1].2
            .starts_with("bad value \"-deadlock\" for -coverage: expected an integer"),
        "{f:#?}"
    );
    // a text value may be anything, as in TLC
    let text = tlc(&["-lncheck", "-deadlock", "cli/tests/specs/tlc/Counter"]);
    assert_eq!(text.status.code(), Some(0), "{}", stdout(&text));
    // -config adds the extension a bare name lacks, as TLC does
    let bare = tlc(&["-config", "CounterInvariant", "cli/tests/specs/tlc/Counter"]);
    assert_eq!(bare.status.code(), Some(12), "{}", stdout(&bare));
    let help = tlc(&["-help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout(&help).contains("Usage: warpspec tlc [-option] SPEC[.tla]"));
}

#[test]
fn cfg_values_beyond_tlcs() {
    // TLC's cfg parser rejects negative numbers and tuples; warpspec reads both
    let out = check(&["cli/tests/specs/tlc/CfgValues"]);
    let v: Value = json(&out);
    assert_eq!(out.status.code(), Some(0), "{v}");
    assert_eq!(v["stats"]["distinct"], 3, "{v}");

    // the table takes x through 7 and 9; `F <- G` replaces it, so x stays 9, as in TLC
    let table = json(&check(&["cli/tests/specs/tlc/Table"]));
    assert_eq!(table["stats"]["distinct"], 2, "{table}");
    let replaced = json(&check(&[
        "-config",
        "TableReplaced.cfg",
        "cli/tests/specs/tlc/Table",
    ]));
    assert_eq!(replaced["stats"]["distinct"], 1, "{replaced}");
}

#[test]
fn prints_what_print_and_printt_print_unframed_as_tlc_does() {
    // TLC prints the ASSUMEs' lines as they are, between its frames, even under -tool
    let tool = tlc(&["-tool", "-nowarning", "cli/tests/specs/tlc/Prints"]);
    let text = stdout(&tool);
    assert_eq!(tool.status.code(), Some(0), "{text}");
    assert!(
        text.contains(concat!(
            "@!@!@ENDMSG 2185 @!@!@\n",
            "\"hello\"\n",
            "<<1, \"a\">>  TRUE\n",
            "@!@!@STARTMSG 2189:0 @!@!@\n",
        )),
        "{text}"
    );
    let framed = text
        .replace("\"hello\"\n", "")
        .replace("<<1, \"a\">>  TRUE\n", "");
    assert_eq!(
        codes(&frames(&framed)),
        [
            2262, 2187, 2220, 2219, 2185, 2189, 2190, 2193, 2199, 2194, 2186
        ]
    );

    let plain = tlc(&["cli/tests/specs/tlc/Prints"]);
    let text = stdout(&plain);
    assert_eq!(plain.status.code(), Some(0), "{text}");
    assert!(
        text.contains("\n\"hello\"\n<<1, \"a\">>  TRUE\nComputing initial states...\n"),
        "{text}"
    );
}

#[test]
fn tool_writes_nothing_outside_its_frames() {
    // the check's notes, such as the GPU probe's and the inferred types, stay off stderr
    let out = tlc(&["-tool", "cli/tests/specs/tlc/Counter"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout(&out));
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    frames(&stdout(&out));
    // without -tool they still go to stderr
    let plain = tlc(&["cli/tests/specs/tlc/Counter"]);
    assert!(
        String::from_utf8_lossy(&plain.stderr).contains("warpspec: note: "),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
}

#[test]
fn a_cfg_tlc_cannot_read_stops_it_before_sany() {
    // TLC reads the cfg first, so a missing spec with no cfg beside it is TLC's unreadable
    // cfg, reported before SANY and without warpspec check's hint about its arguments
    let missing = tlc(&["cli/tests/specs/tlc/Missing"]);
    let text = stdout(&missing);
    assert_eq!(missing.status.code(), Some(151), "{text}");
    assert_eq!(
        text.lines().skip(1).collect::<Vec<_>>(),
        [
            "Error: Cannot read the configuration file cli/tests/specs/tlc/Missing.cfg:",
            "File not found."
        ],
        "{text}"
    );
    let tool = tlc(&[
        "-tool",
        "-config",
        "Nowhere.cfg",
        "cli/tests/specs/tlc/Counter",
    ]);
    assert_eq!(tool.status.code(), Some(151));
    let f = frames(&stdout(&tool));
    // TLC exits at once, without its closing message
    assert_eq!(codes(&f), [2262, 5001], "{f:#?}");
    assert_eq!(
        f[1].2,
        "Cannot read the configuration file Nowhere.cfg:\nFile not found."
    );

    // a malformed cfg stops TLC before SANY too, but with its closing message
    let malformed = tlc(&[
        "-tool",
        "-config",
        "CounterMalformed.cfg",
        "cli/tests/specs/tlc/Missing",
    ]);
    assert_eq!(malformed.status.code(), Some(151));
    let f = frames(&stdout(&malformed));
    let c = codes(&f);
    assert!(!c.contains(&2220), "{f:#?}");
    assert_eq!(c[c.len() - 2..], [5002, 2186], "{f:#?}");

    // a missing spec with its cfg found is SANY's, as in TLC
    let spec = tlc(&[
        "-tool",
        "-config",
        "Counter.cfg",
        "cli/tests/specs/tlc/Missing",
    ]);
    assert_eq!(spec.status.code(), Some(150));
    let c = codes(&frames(&stdout(&spec)));
    assert!(c.contains(&2220) && c.contains(&3002), "{c:?}");
}

#[test]
fn tool_frames_the_aliass_warnings() {
    let out = tlc(&[
        "-tool",
        "-config",
        "cli/tests/specs/AliasTraceNotRecord.cfg",
        "cli/tests/specs/AliasTrace",
    ]);
    let f = frames(&stdout(&out));
    assert!(
        f.iter().any(|(c, class, t)| (*c, *class) == (1000, 3)
            && t == "ALIAS NotRecord is no record on states 1, 2, 3, 4; as TLC does, those states print their variables."),
        "{f:#?}"
    );
}

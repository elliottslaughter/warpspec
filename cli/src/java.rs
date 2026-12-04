//! `warpspec java`: a stand-in for `java` under the scripts, editors and agents that run the
//! TLA+ tools as `java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC ...` or
//! `java ... tla2sany.SANY ...`. It skips the JVM's own options, keeps the module search path
//! the Java tools would read from the command line, and runs the main class's warpspec
//! counterpart: `tlc2.TLC` as `warpspec tlc`, `tla2sany.SANY` as `warpspec sany` and
//! `pcal.trans` as `warpspec pcal`. Any other main class, and any JVM option it does not know,
//! is refused with an error, so a script never takes a tool that did not run for one that
//! passed
//!
//! The Java tools look for a module in their working directory, then (TLC only) in the root
//! spec's directory, then in each directory of the `TLA-Library` system property, then under
//! `tla2sany/StandardModules` on the classpath, and look up a root spec that is not where its
//! path points the same way. [`ModulePath`] holds the part the command line gives

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;

use crate::{pcal, sany, tlc};

/// The Java system property SANY and TLC read their module search path from
const TLA_LIBRARY: &str = "-DTLA-Library=";

/// Where the TLA+ tools keep their standard modules, as a classpath resource
const STANDARD_MODULES: &str = "tla2sany/StandardModules";

/// The jar the TLA+ tools ship in, whose manifest names `tlc2.TLC`
const TLA2TOOLS_JAR: &str = "tla2tools.jar";

const USAGE: &str = "Usage: warpspec java [JVM_OPTIONS] MAIN_CLASS [ARGS]...";

const HELP: &str = "\
warpspec java: run the TLA+ tools' Java command lines with warpspec

Usage: warpspec java [JVM_OPTIONS] MAIN_CLASS [ARGS]...

Takes the command line a script or editor gives `java` and runs the main class's warpspec
counterpart, with the same arguments and exit codes:

  tlc2.TLC        warpspec tlc   (also `-jar tla2tools.jar`, whose main class it is)
  tla2sany.SANY   warpspec sany
  pcal.trans      warpspec pcal

Modules are looked up as the Java tools look them up: in the working directory, then (TLC
only) the spec's directory, then the directories of the last -DTLA-Library=DIRS, then
tla2sany/StandardModules under each classpath directory, then the CommunityModules, TLC and
TLAPS modules built into warpspec, then SANY's standard modules. A spec not found where its
path points is looked up the same way.

Other JVM options (-X..., -XX:..., -D..., -ea, -server, --add-opens, ...) are skipped. An
unknown option, or any other main class, such as tlc2.REPL, exits 1 with an error.";

/// The main classes warpspec runs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// `tlc2.TLC`, run as `warpspec tlc`
    Tlc,
    /// `tla2sany.SANY`, run as `warpspec sany`
    Sany,
    /// `pcal.trans`, run as `warpspec pcal`
    Pcal,
}

impl Tool {
    fn of(class: &str) -> Option<Self> {
        match class {
            "tlc2.TLC" => Some(Self::Tlc),
            "tla2sany.SANY" => Some(Self::Sany),
            "pcal.trans" => Some(Self::Pcal),
            _ => None,
        }
    }
}

/// The module search path a `java` command line gives the TLA+ tools, after the working
/// directory (and, for TLC, the spec's own directory)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModulePath {
    /// The directories of the `TLA-Library` property, in order
    pub library: Vec<PathBuf>,
    /// `tla2sany/StandardModules` under each classpath directory, in classpath order
    pub classpath: Vec<PathBuf>,
}

impl ModulePath {
    /// The directories searched, in order
    pub fn dirs(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.library.iter().chain(&self.classpath).cloned()
    }

    /// Where the tools read the root spec `spec` from: where its path points when there is a
    /// file there, as the working directory comes first, else the first of the search path's
    /// directories holding it; else `spec`, which then fails to load
    pub fn find(&self, spec: &Path) -> PathBuf {
        if spec.is_file() || spec.is_absolute() {
            return spec.to_path_buf();
        }
        self.dirs()
            .map(|dir| dir.join(spec))
            .find(|p| p.is_file())
            .unwrap_or_else(|| spec.to_path_buf())
    }
}

/// A `java` command line, parsed
#[derive(Debug, PartialEq)]
pub struct Invocation {
    pub tool: Tool,
    pub path: ModulePath,
    /// The arguments after the main class, the tool's own
    pub args: Vec<OsString>,
}

/// What a `java` command line asks for, when it is not a tool to run
#[derive(Debug, PartialEq)]
pub enum ArgError {
    /// `-help`, `-h`, `-?` or `--help`
    Help,
    /// `-version` or `--version`
    Version,
    /// A JVM option this shim does not know, which a real `java` might read otherwise
    Unknown(String),
    MissingValue(String),
    NoMainClass,
    /// `-jar` with a jar other than tla2tools.jar, whose main class is unknown
    UnknownJar(String),
    /// A main class warpspec has no counterpart for
    UnsupportedClass(String),
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Help => f.write_str("-help"),
            Self::Version => f.write_str("-version"),
            Self::Unknown(flag) => write!(f, "unrecognized java option: {flag}"),
            Self::MissingValue(flag) => write!(f, "the java option {flag} needs a value"),
            Self::NoMainClass => f.write_str("missing the main class, such as tlc2.TLC"),
            Self::UnknownJar(jar) => write!(
                f,
                "cannot tell the main class of {jar}: warpspec java runs -jar only for {TLA2TOOLS_JAR} (tlc2.TLC); name the main class instead"
            ),
            Self::UnsupportedClass(class) => write!(
                f,
                "warpspec java runs only tlc2.TLC (warpspec tlc), tla2sany.SANY (warpspec sany) and pcal.trans (warpspec pcal), not {class}; run {class} with Java and the TLA+ tools"
            ),
        }
    }
}

/// The classpath options, whose value is the next argument or follows `=` for the long one
const CLASSPATH: &[&str] = &["-cp", "-classpath", "--class-path"];

/// Other JVM options whose value is the next argument, or follows `=`
const WITH_VALUE: &[&str] = &[
    "-p",
    "--module-path",
    "--upgrade-module-path",
    "--add-modules",
    "--add-opens",
    "--add-exports",
    "--add-reads",
    "--limit-modules",
    "--patch-module",
    "--enable-native-access",
];

/// JVM options that tune the JVM alone, by prefix
const SKIPPED_PREFIXES: &[&str] = &[
    "-X",
    "-D",
    "-ea",
    "-da",
    "-enableassertions",
    "-disableassertions",
    "-esa",
    "-dsa",
    "-enablesystemassertions",
    "-disablesystemassertions",
    "-verbose",
    "-javaagent:",
    "-agentlib:",
    "-agentpath:",
    "-splash:",
];

/// JVM options that tune the JVM alone, whole
const SKIPPED: &[&str] = &["-server", "-client", "-showversion", "--enable-preview"];

/// The paths of a path-separated list, as Java splits a classpath or `TLA-Library`
fn split(list: &str) -> impl Iterator<Item = PathBuf> + '_ {
    std::env::split_paths(list).filter(|d| !d.as_os_str().is_empty())
}

/// The tool and its arguments a `java` command line runs
pub fn parse(args: &[OsString]) -> Result<Invocation, ArgError> {
    // like any system property, and like the classpath, the last one given wins
    let mut library: Option<String> = None;
    let mut classpath: Option<String> = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        let mut value = |flag: &str| {
            args.next()
                .map(|v| v.to_string_lossy().into_owned())
                .ok_or_else(|| ArgError::MissingValue(flag.into()))
        };
        let class = match &*text {
            "-help" | "-h" | "-?" | "--help" => return Err(ArgError::Help),
            "-version" | "--version" | "-fullversion" => return Err(ArgError::Version),
            "-jar" => {
                let jar = value("-jar")?;
                if Path::new(&jar)
                    .file_name()
                    .is_none_or(|n| n != TLA2TOOLS_JAR)
                {
                    return Err(ArgError::UnknownJar(jar));
                }
                classpath = Some(jar);
                "tlc2.TLC"
            }
            flag if CLASSPATH.contains(&flag) => {
                classpath = Some(value(flag)?);
                continue;
            }
            flag if WITH_VALUE.contains(&flag) => {
                value(flag)?;
                continue;
            }
            flag if flag.starts_with(TLA_LIBRARY) => {
                library = Some(flag[TLA_LIBRARY.len()..].to_string());
                continue;
            }
            flag if SKIPPED.contains(&flag)
                || SKIPPED_PREFIXES.iter().any(|p| flag.starts_with(p)) =>
            {
                continue;
            }
            // the long options' `--name=value` form
            flag if flag.starts_with("--") && flag.contains('=') => {
                let (name, v) = flag.split_once('=').expect("contains =");
                if name == "--class-path" {
                    classpath = Some(v.to_string());
                } else if !WITH_VALUE.contains(&name) {
                    return Err(ArgError::Unknown(flag.into()));
                }
                continue;
            }
            flag if flag.starts_with('-') => return Err(ArgError::Unknown(flag.into())),
            class => class,
        };
        let tool = Tool::of(class).ok_or_else(|| ArgError::UnsupportedClass(class.into()))?;
        let path = ModulePath {
            library: library
                .as_deref()
                .map(split)
                .into_iter()
                .flatten()
                .collect(),
            classpath: classpath
                .as_deref()
                .map(split)
                .into_iter()
                .flatten()
                .map(|entry| entry.join(STANDARD_MODULES))
                .filter(|dir| dir.is_dir())
                .collect(),
        };
        return Ok(Invocation {
            tool,
            path,
            args: args.cloned().collect(),
        });
    }
    Err(ArgError::NoMainClass)
}

/// `warpspec java`: runs the tool the `java` command line `args` names, exiting with its exit
/// code, or 1 when there is none to run
pub fn main(args: &[OsString]) -> ExitCode {
    match parse(args) {
        Ok(Invocation {
            tool: Tool::Tlc,
            path,
            args,
        }) => tlc::main(&args, &path),
        Ok(Invocation {
            tool: Tool::Sany,
            path,
            args,
        }) => sany::main(&args, sany::Search::Java(path)),
        // pcal.trans reads only the file it translates, so the search path does not matter
        Ok(Invocation {
            tool: Tool::Pcal,
            args,
            ..
        }) => pcal_trans(args),
        Err(ArgError::Help) => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        // java prints its version on stderr, where a script that probes it looks
        Err(ArgError::Version) => {
            eprintln!(
                "warpspec {}: runs tlc2.TLC and tla2sany.SANY without Java",
                env!("CARGO_PKG_VERSION")
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("warpspec java: {e}\n{USAGE}");
            ExitCode::from(1)
        }
    }
}

/// pcal.trans's command line, read as `warpspec pcal` reads its own
#[derive(Parser)]
#[command(name = "pcal.trans", disable_version_flag = true)]
struct PcalTrans {
    #[command(flatten)]
    args: pcal::PcalArgs,
}

fn pcal_trans(args: Vec<OsString>) -> ExitCode {
    // the rewrite reads options after a `pcal` word that follows the program name
    let mut argv = pcal::rewrite_java_options(
        ["pcal.trans".into(), "pcal".into()]
            .into_iter()
            .chain(args)
            .collect(),
    );
    argv.remove(1);
    match PcalTrans::try_parse_from(argv) {
        Ok(trans) => pcal::run(&trans.args),
        Err(e) => {
            let _ = e.print();
            if e.use_stderr() {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<OsString> {
        a.iter().map(OsString::from).collect()
    }

    fn library(dirs: &[&str]) -> String {
        let joined = std::env::join_paths(dirs).expect("joins");
        format!("{TLA_LIBRARY}{}", joined.to_string_lossy())
    }

    #[test]
    fn skips_jvm_options_and_keeps_the_library() {
        let inv = parse(&args(&[
            "-XX:+UseParallelGC",
            "-Xmx4g",
            "-cp",
            "/x/tla2tools.jar",
            "-Dtlc2.TLC.stopAfter=10",
            &library(&["a", "b"]),
            "-ea",
            "-server",
            "--add-opens=java.base/java.lang=ALL-UNNAMED",
            "--add-opens",
            "java.base/java.util=ALL-UNNAMED",
            "tlc2.TLC",
            "-workers",
            "4",
            "-cp",
            "Spec",
        ]))
        .expect("the arguments parse");
        assert_eq!(
            inv,
            Invocation {
                tool: Tool::Tlc,
                path: ModulePath {
                    library: vec!["a".into(), "b".into()],
                    // a jar holds no directory of modules
                    classpath: Vec::new(),
                },
                // the tool's own arguments are passed on whole, JVM-like or not
                args: args(&["-workers", "4", "-cp", "Spec"]),
            }
        );
        let inv = parse(&args(&["-classpath", "t.jar", "tla2sany.SANY", "S.tla"]))
            .expect("the arguments parse");
        assert_eq!((inv.tool, inv.args), (Tool::Sany, args(&["S.tla"])));
        let inv = parse(&args(&["-jar", "/opt/tla2tools.jar", "S"])).expect("parses");
        assert_eq!(inv.tool, Tool::Tlc);
    }

    /// A system property given twice takes its last value, as a classpath does
    #[test]
    fn the_last_library_and_classpath_win() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let (first, last) = (dir.path().join("first"), dir.path().join("last"));
        for d in [&first, &last] {
            std::fs::create_dir_all(d.join(STANDARD_MODULES)).expect("create the directory");
        }
        let (first, last) = (first.to_string_lossy(), last.to_string_lossy());
        let inv = parse(&args(&[
            &library(&["a", "b"]),
            "-cp",
            &first,
            &library(&["c"]),
            "--class-path",
            &last,
            "tla2sany.SANY",
            "S",
        ]))
        .expect("the arguments parse");
        assert_eq!(
            inv.path,
            ModulePath {
                library: vec!["c".into()],
                classpath: vec![Path::new(&*last).join(STANDARD_MODULES)],
            }
        );
    }

    #[test]
    fn refuses_what_it_cannot_run() {
        assert_eq!(parse(&args(&["-cp", "t.jar"])), Err(ArgError::NoMainClass));
        assert_eq!(
            parse(&args(&["-cp"])),
            Err(ArgError::MissingValue("-cp".into()))
        );
        assert_eq!(
            parse(&args(&["-cp", "t.jar", "tlc2.REPL"])),
            Err(ArgError::UnsupportedClass("tlc2.REPL".into()))
        );
        assert_eq!(
            parse(&args(&["-cp", "t.jar", "pcal.trans", "-wf", "S"])).map(|i| (i.tool, i.args)),
            Ok((Tool::Pcal, args(&["-wf", "S"])))
        );
        for jar in ["other.jar", "tla2tools-old.jar", "/x/tla2tools.jar.bak"] {
            assert_eq!(
                parse(&args(&["-jar", jar])),
                Err(ArgError::UnknownJar(jar.into()))
            );
        }
        for flag in ["-bogus", "--bogus=x", "--bogus"] {
            assert_eq!(
                parse(&args(&[flag, "tlc2.TLC"])),
                Err(ArgError::Unknown(flag.into()))
            );
        }
        assert_eq!(parse(&args(&["-version"])), Err(ArgError::Version));
    }
}

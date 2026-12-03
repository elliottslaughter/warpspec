//! Finding a C compiler that builds a model lowered to C into a shared library the runner
//! loads through the model ABI (host/src/model_abi.rs), with no rustc
//!
//! `discover` tries, in order, and takes the first compiler that builds a probe library:
//! 1. `$WARPSPEC_CC`, a program and its leading arguments such as `zig cc`; when set it is
//!    the only candidate, so a broken override fails rather than being skipped
//! 2. `clang`, `gcc` and `cc` on PATH
//! 3. `zig` on PATH, run as `zig cc`
//!
//! Nothing is downloaded or installed: with none of these, the outcome is `Unavailable`, so
//! the caller can fall back to a backend that needs no C compiler or say how to get one

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::download::TempDir;

/// A C compiler that built the probe library
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CCompiler {
    /// The program, and the arguments every compile starts with (`cc` for Zig)
    pub program: PathBuf,
    pub lead: Vec<OsString>,
}

impl CCompiler {
    /// How the compiler is run, such as `/usr/bin/clang` or `/opt/zig/zig cc`
    pub fn display(&self) -> String {
        std::iter::once(self.program.display().to_string())
            .chain(self.lead.iter().map(|a| a.to_string_lossy().into_owned()))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Compiles the C99 source `src` into the shared library `out` at `-O2`, with each of
    /// `includes` on the header search path
    pub fn compile_shared(&self, src: &Path, includes: &[&Path], out: &Path) -> Result<(), String> {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.lead).args(["-std=c99", "-O2", "-shared"]);
        // position-independent code is the default and the flag a warning on Windows
        if !cfg!(windows) {
            cmd.arg("-fPIC");
        }
        for dir in includes {
            cmd.arg("-I").arg(dir);
        }
        cmd.arg(src).arg("-o").arg(out);
        // in a process group of its own, so the compiler dies with warpspec
        let res =
            crate::proc::output(&mut cmd).map_err(|e| format!("run {}: {e}", self.display()))?;
        if !res.status.success() {
            let stderr = String::from_utf8_lossy(&res.stderr);
            let detail: Vec<&str> = stderr.lines().take(8).collect();
            return Err(format!(
                "{} exited with {}: {}",
                self.display(),
                res.status,
                detail.join("\n")
            ));
        }
        if !out.is_file() {
            return Err(format!("{} wrote no {}", self.display(), out.display()));
        }
        Ok(())
    }
}

/// The file name a shared library gets on this platform
pub fn shared_library_name(stem: &str) -> String {
    format!(
        "{}{stem}{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_SUFFIX
    )
}

/// What discovery reads from the environment
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// `$WARPSPEC_CC`, split on whitespace
    pub cc_override: Option<Vec<OsString>>,
    /// The PATH directories, in order
    pub path: Vec<PathBuf>,
}

impl Env {
    pub fn from_process() -> Self {
        let cc_override = std::env::var_os("WARPSPEC_CC").and_then(|v| split_command(&v));
        let path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        Self { cc_override, path }
    }

    /// The first `name` on PATH that is an executable file, adding the executable suffix on
    /// Windows, so a stray non-executable `cc` does not hide a working one later on PATH
    pub fn which(&self, name: &str) -> Option<PathBuf> {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        self.path
            .iter()
            .map(|d| d.join(&file))
            .find(|p| is_executable(p))
    }
}

/// Whether `path` is a file this user's shell would run
fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    // Windows runs any file with an executable suffix
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// `text` as a program and its arguments, or None when it is blank
///
/// A value naming an existing file is that program alone, so a path with spaces needs no
/// quoting; otherwise words split on whitespace, and single or double quotes keep a word whole
pub fn split_command(text: &std::ffi::OsStr) -> Option<Vec<OsString>> {
    let s = text.to_string_lossy();
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if Path::new(s).is_file() {
        // a relative path would be looked up on PATH when it runs
        let path = std::path::absolute(s).unwrap_or_else(|_| PathBuf::from(s));
        return Some(vec![path.into_os_string()]);
    }
    let mut parts = Vec::new();
    let mut word = String::new();
    // a quoted empty word is still a word
    let mut started = false;
    let mut quote = None;
    for c in s.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                started = true;
            }
            None if c.is_whitespace() => {
                if started || !word.is_empty() {
                    parts.push(OsString::from(std::mem::take(&mut word)));
                    started = false;
                }
            }
            None => word.push(c),
        }
    }
    if started || !word.is_empty() {
        parts.push(word.into());
    }
    Some(parts)
}

/// No C compiler is usable: each candidate tried and why it was passed over, and how to get
/// one. The caller may fall back to a backend that needs none
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable {
    pub tried: Vec<(String, String)>,
    pub hint: String,
}

impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no usable C compiler")?;
        for (what, why) in &self.tried {
            write!(f, "\n  {what}: {why}")?;
        }
        Ok(())
    }
}

/// The hint when no candidate works and no override is set
const NO_COMPILER_HINT: &str = "install clang, gcc or zig, or set WARPSPEC_CC to a C compiler";

/// What discovery runs against: the environment, and the cache the probe builds in
pub struct Discovery<'a> {
    pub env: &'a Env,
    /// The warpspec cache root; probes build under `tmp/`
    pub cache_root: &'a Path,
}

impl Discovery<'_> {
    /// The first compiler, in the order the module describes, that builds the probe
    pub fn run(&self) -> Result<CCompiler, Unavailable> {
        let scratch = match tempdir(self.cache_root) {
            Ok(d) => d,
            Err(e) => {
                return Err(Unavailable {
                    tried: vec![("probe directory".into(), e)],
                    hint: "check that the warpspec cache directory is writable".into(),
                });
            }
        };

        if let Some(parts) = &self.env.cc_override {
            let cc = CCompiler {
                program: PathBuf::from(&parts[0]),
                lead: parts[1..].to_vec(),
            };
            return match probe(&cc, scratch.path()) {
                Ok(()) => Ok(cc),
                Err(why) => Err(Unavailable {
                    tried: vec![(format!("WARPSPEC_CC={}", cc.display()), why)],
                    hint: "fix or unset WARPSPEC_CC".into(),
                }),
            };
        }

        let mut tried = Vec::new();
        // zig is a C compiler only behind its `cc` subcommand
        let candidates: [(&str, &[&str]); 4] =
            [("clang", &[]), ("gcc", &[]), ("cc", &[]), ("zig", &["cc"])];
        for (name, lead) in candidates {
            let Some(program) = self.env.which(name) else {
                tried.push((name.to_string(), "not on PATH".into()));
                continue;
            };
            let cc = CCompiler {
                program,
                lead: lead.iter().map(OsString::from).collect(),
            };
            match probe(&cc, scratch.path()) {
                Ok(()) => return Ok(cc),
                Err(why) => tried.push((cc.display(), why)),
            }
        }
        Err(Unavailable {
            tried,
            hint: NO_COMPILER_HINT.into(),
        })
    }
}

/// Builds a one-function shared library with `cc`, then loads it and calls the function, so
/// a compiler that targets another architecture or writes something else is passed over
fn probe(cc: &CCompiler, dir: &Path) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    // the loader keeps a library open by path, so each probe gets a path of its own
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let src = dir.join("probe.c");
    std::fs::write(
        &src,
        // exported as model_abi.h's WS_EXPORT exports the entry point, so flags such as
        // -fvisibility=hidden that a model builds with do not fail the probe
        "#if defined(_WIN32)\n__declspec(dllexport)\n#else\n__attribute__((visibility(\"default\")))\n#endif\nint warpspec_probe(int x) { return x + 1; }\n",
    )
    .map_err(|e| format!("write {}: {e}", src.display()))?;
    let out = dir.join(shared_library_name(&format!(
        "probe{}",
        SEQ.fetch_add(1, Ordering::Relaxed)
    )));
    cc.compile_shared(&src, &[], &out)?;
    // SAFETY: the library is the probe just built, which has no initializers
    let lib = unsafe { libloading::Library::new(&out) }
        .map_err(|e| format!("built a library this machine cannot load: {e}"))?;
    // SAFETY: the probe defines warpspec_probe with this signature
    let f = unsafe { lib.get::<unsafe extern "C" fn(i32) -> i32>(b"warpspec_probe") }
        .map_err(|e| format!("the library it built exports no warpspec_probe: {e}"))?;
    // SAFETY: as above
    match unsafe { f(41) } {
        42 => Ok(()),
        n => Err(format!("the library it built returned {n}, not 42")),
    }
}

/// A fresh directory under `<root>/tmp` for probes, removed when dropped
fn tempdir(root: &Path) -> Result<TempDir, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = root.join("tmp").join(format!(
        "cc-{}-{nanos}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    Ok(TempDir(dir))
}

/// The C compiler for this machine, from `WARPSPEC_CC` or PATH
pub fn discover(cache_root: &Path) -> Result<CCompiler, Unavailable> {
    Discovery {
        env: &Env::from_process(),
        cache_root,
    }
    .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> tempfile::TempDir {
        tempfile::tempdir().expect("a temporary directory")
    }

    /// What a stand-in compiler does
    #[cfg(unix)]
    #[derive(Clone, Copy)]
    enum Fake {
        /// Builds with this machine's `cc`
        Works,
        /// Exits with an error
        Broken,
        /// Succeeds but writes a file that is no library, as a cross compiler's output is
        /// to this machine
        Junk,
    }

    /// The machine's own `cc`, which a working stand-in hands its arguments to
    #[cfg(unix)]
    fn real_cc() -> PathBuf {
        Env::from_process()
            .which("cc")
            .expect("the tests need a cc on PATH")
    }

    /// A stand-in compiler: a script that logs its name and arguments to `log` and then
    /// does what `kind` says. Run as `zig cc`, it drops the `cc`
    ///
    /// A child `sh` writes the script, so this process never holds it open for writing: a
    /// test thread that forks while it is open would leave an inherited write descriptor,
    /// and Linux refuses to run the script (`ETXTBSY`) until that child execs
    #[cfg(unix)]
    fn fake_cc(dir: &Path, name: &str, kind: Fake, log: &Path) -> PathBuf {
        let path = dir.join(name);
        let head = format!(
            "#!/bin/sh\necho \"{name} $*\" >> '{}'\n[ \"$1\" = cc ] && shift\n",
            log.display()
        );
        let body = match kind {
            Fake::Works => format!("{head}exec '{}' \"$@\"\n", real_cc().display()),
            Fake::Broken => format!("{head}echo broken >&2\nexit 1\n"),
            Fake::Junk => format!(
                "{head}out=\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = -o ]; then out=$2; fi\n  shift\ndone\nprintf lib > \"$out\"\n"
            ),
        };
        let st = Command::new("/bin/sh")
            .args([
                "-c",
                "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"",
                "sh",
            ])
            .arg(&body)
            .arg(&path)
            .status()
            .expect("run sh");
        assert!(st.success(), "write {}", path.display());
        path
    }

    #[cfg(unix)]
    fn find(env: &Env, root: &Path) -> Result<CCompiler, Unavailable> {
        Discovery {
            env,
            cache_root: root,
        }
        .run()
    }

    #[cfg(unix)]
    #[test]
    fn which_skips_files_that_are_not_executable() {
        use std::os::unix::fs::PermissionsExt;

        let root = tempfile::tempdir().unwrap();
        let (first, second) = (root.path().join("a"), root.path().join("b"));
        for (dir, mode) in [(&first, 0o644), (&second, 0o755)] {
            std::fs::create_dir(dir).unwrap();
            let cc = dir.join("cc");
            std::fs::write(&cc, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&cc, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        let env = Env {
            path: vec![first.clone(), second.clone()],
            ..Env::default()
        };
        assert_eq!(env.which("cc"), Some(second.join("cc")));
        assert_eq!(env.which("clang"), None);
        // a directory named like the program is not it either
        std::fs::create_dir(first.join("clang")).unwrap();
        assert_eq!(env.which("clang"), None);
    }

    #[test]
    fn overrides_split_into_a_program_and_its_arguments() {
        assert_eq!(
            split_command("  zig   cc ".as_ref()),
            Some(vec!["zig".into(), "cc".into()])
        );
        assert_eq!(split_command(" ".as_ref()), None);
        assert_eq!(
            split_command(r#""/opt/C Tools/clang" -w '' x"#.as_ref()),
            Some(vec![
                "/opt/C Tools/clang".into(),
                "-w".into(),
                "".into(),
                "x".into()
            ])
        );

        // an existing file is the program, spaces and all
        let r = root();
        let spaced = r.path().join("C Toolchain").join("clang");
        std::fs::create_dir_all(spaced.parent().unwrap()).unwrap();
        std::fs::write(&spaced, "").unwrap();
        assert_eq!(
            split_command(spaced.as_os_str()),
            Some(vec![spaced.clone().into_os_string()])
        );
        // a relative one comes back absolute, since PATH would be searched for it
        #[cfg(unix)]
        {
            let cwd = std::env::current_dir().unwrap();
            let rel: PathBuf = cwd
                .components()
                .skip(1)
                .map(|_| Path::new(".."))
                .collect::<PathBuf>()
                .join(spaced.strip_prefix("/").unwrap());
            let got = split_command(rel.as_os_str()).unwrap();
            assert!(Path::new(&got[0]).is_absolute(), "{got:?}");
            assert!(Path::new(&got[0]).is_file(), "{got:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn discovery_order() {
        let r = root();
        let (a, b) = (r.path().join("a"), r.path().join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let log = r.path().join("log");

        // gcc on PATH, and a broken clang ahead of it, which is passed over
        fake_cc(&a, "clang", Fake::Broken, &log);
        let gcc = fake_cc(&b, "gcc", Fake::Works, &log);
        let cc_path = fake_cc(&b, "cc", Fake::Works, &log);
        let zig = fake_cc(&b, "zig", Fake::Works, &log);
        let env = Env {
            path: vec![a.clone(), b.clone()],
            ..Env::default()
        };
        let cc = find(&env, r.path()).unwrap();
        assert_eq!((cc.program, cc.lead), (gcc.clone(), vec![]));
        let probes = std::fs::read_to_string(&log).unwrap();
        assert!(
            probes.starts_with("clang -std=c99 -O2 -shared -fPIC"),
            "{probes}"
        );
        assert!(
            probes.lines().nth(1).unwrap().starts_with("gcc "),
            "{probes}"
        );

        // the override wins over PATH, and a broken override fails without falling back
        let over = fake_cc(&a, "mycc", Fake::Works, &log);
        let env_over = Env {
            cc_override: Some(vec![over.clone().into(), "-w".into()]),
            ..env.clone()
        };
        let cc = find(&env_over, r.path()).unwrap();
        assert_eq!((cc.program, cc.lead), (over, vec!["-w".into()]));
        let broken = Env {
            cc_override: Some(vec![a.join("clang").into()]),
            ..env.clone()
        };
        let err = find(&broken, r.path()).unwrap_err();
        assert_eq!(err.tried.len(), 1, "{err}");
        assert!(err.hint.contains("WARPSPEC_CC"), "{err}");

        // a compiler whose output this machine cannot load, such as a cross compiler's, fails
        // the probe even though it exits cleanly
        let junk = Env {
            cc_override: Some(vec![fake_cc(&a, "crosscc", Fake::Junk, &log).into()]),
            ..env.clone()
        };
        let err = find(&junk, r.path()).unwrap_err();
        assert!(err.tried[0].1.contains("cannot load"), "{err}");

        // hidden visibility, as a model may build with, still exports the probe
        let hidden = Env {
            cc_override: Some(vec![real_cc().into(), "-fvisibility=hidden".into()]),
            ..env.clone()
        };
        find(&hidden, r.path()).unwrap();

        // without gcc, cc comes next
        std::fs::remove_file(&gcc).unwrap();
        let cc = find(&env, r.path()).unwrap();
        assert_eq!((cc.program, cc.lead), (cc_path.clone(), vec![]));

        // with no C compiler, zig on PATH runs as `zig cc`
        std::fs::remove_file(&cc_path).unwrap();
        let cc = find(&env, r.path()).unwrap();
        assert_eq!(
            (cc.program, cc.lead),
            (zig.clone(), vec![OsString::from("cc")])
        );
        assert!(
            std::fs::read_to_string(&log)
                .unwrap()
                .lines()
                .any(|l| l.starts_with("zig cc -std=c99")),
            "zig runs as `zig cc`"
        );

        // and with nothing usable, unavailable, naming every candidate and how to get one
        std::fs::remove_file(&zig).unwrap();
        let err = find(&env, r.path()).unwrap_err();
        let tried: Vec<&str> = err.tried.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(tried.len(), 4, "{err}");
        assert!(
            tried[0].ends_with("clang")
                && tried[1] == "gcc"
                && tried[2] == "cc"
                && tried[3] == "zig",
            "{err}"
        );
        assert_eq!(err.hint, NO_COMPILER_HINT);
        // nothing went into the cache but the probe scratch, which is gone
        let left: Vec<_> = std::fs::read_dir(r.path().join("tmp")).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
        assert!(!r.path().join("toolchains").exists());
    }

    /// An empty PATH finds nothing, names all four candidates as missing, and says how to get
    /// a compiler
    #[cfg(unix)]
    #[test]
    fn no_compiler_on_path_is_unavailable_with_a_hint() {
        let r = root();
        let env = Env {
            path: vec![r.path().join("empty")],
            ..Env::default()
        };
        let err = find(&env, r.path()).unwrap_err();
        assert_eq!(
            err.tried,
            ["clang", "gcc", "cc", "zig"]
                .map(|n| (n.to_string(), "not on PATH".to_string()))
                .to_vec()
        );
        assert!(
            ["clang", "gcc", "zig", "WARPSPEC_CC"]
                .iter()
                .all(|w| err.hint.contains(w)),
            "{}",
            err.hint
        );
        assert_eq!(
            err.to_string(),
            "no usable C compiler\n  clang: not on PATH\n  gcc: not on PATH\n  cc: not on PATH\n  zig: not on PATH"
        );
    }

    /// The C DieHard fixture, built with the compiler discovery picks on this machine, runs on
    /// a runner built from the embedded host sources with no model compiled in, and matches
    /// TLC: 16 distinct states, 97 generated, depth 8
    #[cfg(unix)]
    #[test]
    fn discovered_compiler_builds_a_model_the_engine_checks() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| repo.join("target"));
        let r = root();
        let cc = discover(r.path()).unwrap_or_else(|e| panic!("{e}"));
        let fixtures = repo.join("host/tests/fixtures");
        let lib = r.path().join(shared_library_name("diehard"));
        cc.compile_shared(
            &fixtures.join("diehard.c"),
            &[&repo.join("host/include")],
            &lib,
        )
        .unwrap();

        let tree = crate::runtime::write_into(&r.path().join("tree")).unwrap();
        let list = r.path().join("models.rs");
        std::fs::write(&list, "models! {\n}\n").unwrap();
        let engine_target = target.join("cli-test-engine");
        let mut cmd = crate::runner::cargo();
        cmd.args([
            "build",
            "--locked",
            "--features",
            "sweep,dynamic",
            "--message-format",
            "json-render-diagnostics",
        ])
        .current_dir(tree.host_dir())
        .env("CARGO_TARGET_DIR", &engine_target)
        .env("CARGO_BUILD_BUILD_DIR", &engine_target)
        .env("TLA_SWEEP_MODELS", &list);
        let stdout = crate::runner::run_build(cmd, "building the engine").unwrap();
        let engine = crate::runner::built_executable(&stdout, "tla-gpu-host").unwrap();

        let out = Command::new(engine)
            .args(["gen-cpu-bfs", "--threads", "2", "--lib"])
            .arg(&lib)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let v: serde_json::Value = serde_json::from_slice(out.stdout.trim_ascii()).unwrap();
        assert_eq!(
            (&v["distinct"], &v["generated_all"], &v["depth"], &v["spec"]),
            (&16.into(), &97.into(), &8.into(), &"DieHard".into())
        );
    }
}

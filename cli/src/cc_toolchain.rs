//! Finding a C compiler that builds a model lowered to C into a shared library the runner
//! loads through the model ABI (host/src/model_abi.rs), with no rustc
//!
//! `discover` tries, in order, and takes the first compiler that builds a probe library:
//! 1. `$WARPSPEC_CC` (or `--cc`), a program and its leading arguments such as `zig cc`; when
//!    set it is the only candidate, so a broken override fails rather than being skipped
//! 2. `clang`, `gcc` and `cc` on PATH
//! 3. `zig` on PATH, then a Zig warpspec installed before under
//!    `<cache>/toolchains/zig-<ZIG_VERSION>-<platform>/`, run as `zig cc`
//! 4. a pinned official Zig release, downloaded into that directory, only with consent:
//!    `--install-zig` or `WARPSPEC_INSTALL_ZIG` set to `1`, `true` or `yes`, or a yes at a
//!    prompt on an interactive terminal. Without consent nothing is downloaded and the outcome
//!    is `Unavailable`, so the caller can fall back to a backend that needs no C compiler
//!
//! The download is checked against the SHA-256 pinned below before it is unpacked, and
//! unpacked into a staging directory renamed into place, so an interrupted or concurrent
//! install never leaves a half-written toolchain. It runs the system's `curl` and `tar`, as
//! macOS, Windows 10 and later and most Linux distributions ship them

use std::ffi::OsString;
use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

/// The Zig release the installer downloads
pub const ZIG_VERSION: &str = "0.17.1";

/// How a Zig release is packed
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveKind {
    TarXz,
    Zip,
}

/// One platform's pinned Zig release
#[derive(Clone, Copy, Debug)]
pub struct ZigRelease {
    /// Zig's name for the platform, such as `aarch64-macos`
    pub platform: &'static str,
    pub url: &'static str,
    /// Lowercase hex SHA-256 of the archive, from ziglang.org/download/index.json
    pub sha256: &'static str,
    pub size: u64,
    pub kind: ArchiveKind,
}

impl ZigRelease {
    /// The directory the archive holds everything under
    pub fn top_dir(&self) -> String {
        format!("zig-{}-{ZIG_VERSION}", self.platform)
    }

    fn archive_name(&self) -> &'static str {
        match self.kind {
            ArchiveKind::TarXz => "zig.tar.xz",
            ArchiveKind::Zip => "zig.zip",
        }
    }
}

/// The pinned releases, one per platform warpspec ships for
pub const ZIG_RELEASES: &[ZigRelease] = &[
    ZigRelease {
        platform: "x86_64-linux",
        url: "https://ziglang.org/download/0.17.1/zig-x86_64-linux-0.17.1.tar.xz",
        sha256: "3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a",
        size: 57_411_036,
        kind: ArchiveKind::TarXz,
    },
    ZigRelease {
        platform: "aarch64-linux",
        url: "https://ziglang.org/download/0.17.1/zig-aarch64-linux-0.17.1.tar.xz",
        sha256: "a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795",
        size: 52_977_364,
        kind: ArchiveKind::TarXz,
    },
    ZigRelease {
        platform: "aarch64-macos",
        url: "https://ziglang.org/download/0.17.1/zig-aarch64-macos-0.17.1.tar.xz",
        sha256: "75f1bc7a1e9852f17ec9a0c1895f767c4ec56d46bc8a834920eece1d0359dd8d",
        size: 54_001_240,
        kind: ArchiveKind::TarXz,
    },
    ZigRelease {
        platform: "x86_64-macos",
        url: "https://ziglang.org/download/0.17.1/zig-x86_64-macos-0.17.1.tar.xz",
        sha256: "9af07b20319fbd0c92ee46ad23e81d6a782b1aaea2cfb8dcbff35f1d2c7ddbb7",
        size: 59_496_824,
        kind: ArchiveKind::TarXz,
    },
    ZigRelease {
        platform: "x86_64-windows",
        url: "https://ziglang.org/download/0.17.1/zig-x86_64-windows-0.17.1.zip",
        sha256: "b03f477a1943673e02aca0f570e8030dffd536ce1f45cbc4d3326ec31159562e",
        size: 100_343_666,
        kind: ArchiveKind::Zip,
    },
];

/// The pinned release for `arch` and `os` (`std::env::consts` names), if there is one
pub fn zig_release_for(arch: &str, os: &str) -> Option<&'static ZigRelease> {
    let os = match os {
        "macos" => "macos",
        "linux" => "linux",
        "windows" => "windows",
        _ => return None,
    };
    let platform = format!("{arch}-{os}");
    ZIG_RELEASES.iter().find(|r| r.platform == platform)
}

/// Where a C compiler came from
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// `$WARPSPEC_CC` or `--cc`
    Override,
    /// `clang`, `gcc` or `cc` on PATH
    System,
    /// `zig` on PATH
    ZigOnPath,
    /// A Zig an earlier install left in the cache
    ZigCached,
    /// The Zig this discovery downloaded
    ZigInstalled,
}

/// A C compiler that built the probe library
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CCompiler {
    /// The program, and the arguments every compile starts with (`cc` for Zig)
    pub program: PathBuf,
    pub lead: Vec<OsString>,
    pub origin: Origin,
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

/// Whether discovery may download Zig
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    /// `--install-zig` or `WARPSPEC_INSTALL_ZIG=1`
    Granted,
    /// An interactive terminal: ask, defaulting to no
    Ask,
    /// Neither: never download
    Refused,
}

impl Consent {
    /// Consent from the flag, `WARPSPEC_INSTALL_ZIG` and whether a person is at the terminal
    pub fn resolve(flag: bool, env: &Env, interactive: bool) -> Self {
        if flag || env.install_zig {
            Self::Granted
        } else if interactive {
            Self::Ask
        } else {
            Self::Refused
        }
    }
}

/// Whether stdin, stdout and stderr are all a terminal outside CI, so a prompt can be
/// answered; a run piped anywhere, such as into `tee`, never prompts
pub fn interactive() -> bool {
    interactive_with(
        [
            std::io::stdin().is_terminal(),
            std::io::stdout().is_terminal(),
            std::io::stderr().is_terminal(),
        ],
        std::env::var_os("CI").as_deref(),
    )
}

/// [`interactive`] given whether stdin, stdout and stderr are terminals and the value of `CI`
pub fn interactive_with(terminals: [bool; 3], ci: Option<&std::ffi::OsStr>) -> bool {
    terminals.iter().all(|&t| t) && ci.is_none_or(|v| v.is_empty() || v == "false")
}

/// What discovery reads from the environment
#[derive(Clone, Debug, Default)]
pub struct Env {
    /// `$WARPSPEC_CC`, split on whitespace
    pub cc_override: Option<Vec<OsString>>,
    /// The PATH directories, in order
    pub path: Vec<PathBuf>,
    /// `WARPSPEC_INSTALL_ZIG` is `1`, `true` or `yes`
    pub install_zig: bool,
}

impl Env {
    pub fn from_process() -> Self {
        let cc_override = std::env::var_os("WARPSPEC_CC").and_then(|v| split_command(&v));
        let path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        let install_zig = std::env::var("WARPSPEC_INSTALL_ZIG")
            .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"));
        Self {
            cc_override,
            path,
            install_zig,
        }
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

/// Downloads a URL to a file
pub trait Fetch {
    fn fetch(&self, url: &str, dest: &Path) -> Result<(), String>;
}

/// `curl` over HTTPS only
pub struct Curl;

impl Fetch for Curl {
    fn fetch(&self, url: &str, dest: &Path) -> Result<(), String> {
        let out = crate::proc::output(
            Command::new("curl")
                .args([
                    "--proto",
                    "=https",
                    "--tlsv1.2",
                    "-fsSL",
                    "--retry",
                    "2",
                    "-o",
                ])
                .arg(dest)
                .arg(url),
        )
        .map_err(|e| format!("run curl: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "curl {url} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }
}

/// Asks the person at the terminal whether to download Zig
pub trait Prompt {
    fn confirm(&mut self, message: &str) -> bool;
}

/// Asks on stderr and reads the answer from stdin, defaulting to no
pub struct Terminal;

impl Prompt for Terminal {
    fn confirm(&mut self, message: &str) -> bool {
        eprint!("{message} [y/N] ");
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() {
            return false;
        }
        matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes")
    }
}

/// What discovery runs against: the environment, the cache, and how it downloads and asks
pub struct Discovery<'a> {
    pub env: &'a Env,
    /// The warpspec cache root; Zig goes under `toolchains/`
    pub cache_root: &'a Path,
    pub consent: Consent,
    /// The release to install; None when none is pinned for this platform
    pub release: Option<&'a ZigRelease>,
    pub fetch: &'a dyn Fetch,
    pub prompt: &'a mut dyn Prompt,
}

/// The directory a Zig release installs into under the cache root
pub fn zig_dir(cache_root: &Path, platform: &str) -> PathBuf {
    cache_root
        .join("toolchains")
        .join(format!("zig-{ZIG_VERSION}-{platform}"))
}

fn zig_exe(dir: &Path) -> PathBuf {
    dir.join(format!("zig{}", std::env::consts::EXE_SUFFIX))
}

impl Discovery<'_> {
    /// The first compiler, in the order the module describes, that builds the probe
    pub fn run(&mut self) -> Result<CCompiler, Unavailable> {
        let mut tried = Vec::new();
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
                origin: Origin::Override,
            };
            return match probe(&cc, scratch.path()) {
                Ok(()) => Ok(cc),
                Err(why) => Err(Unavailable {
                    tried: vec![(format!("WARPSPEC_CC={}", cc.display()), why)],
                    hint: "fix or unset WARPSPEC_CC".into(),
                }),
            };
        }

        for name in ["clang", "gcc", "cc"] {
            let Some(program) = self.env.which(name) else {
                tried.push((name.to_string(), "not on PATH".into()));
                continue;
            };
            let cc = CCompiler {
                program,
                lead: Vec::new(),
                origin: Origin::System,
            };
            match probe(&cc, scratch.path()) {
                Ok(()) => return Ok(cc),
                Err(why) => tried.push((cc.display(), why)),
            }
        }

        let zig = |program: PathBuf, origin| CCompiler {
            program,
            lead: vec!["cc".into()],
            origin,
        };
        let cached_dir = match self.release {
            Some(release) => zig_dir(self.cache_root, release.platform),
            None => zig_dir(
                self.cache_root,
                &format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS),
            ),
        };
        let candidates = [
            self.env.which("zig").map(|p| zig(p, Origin::ZigOnPath)),
            Some(zig_exe(&cached_dir))
                .filter(|p| p.is_file())
                .map(|p| zig(p, Origin::ZigCached)),
        ];
        if candidates[0].is_none() {
            tried.push(("zig".into(), "not on PATH".into()));
        }
        for cc in candidates.into_iter().flatten() {
            match probe(&cc, scratch.path()) {
                Ok(()) => return Ok(cc),
                Err(why) => tried.push((cc.display(), why)),
            }
        }

        let Some(release) = self.release else {
            return Err(Unavailable {
                tried,
                hint: format!(
                    "install clang or gcc, or set WARPSPEC_CC; warpspec pins no Zig build for {}-{}",
                    std::env::consts::ARCH,
                    std::env::consts::OS
                ),
            });
        };
        let dir = zig_dir(self.cache_root, release.platform);
        let allowed = match self.consent {
            Consent::Granted => true,
            Consent::Refused => false,
            Consent::Ask => self.prompt.confirm(&format!(
                "warpspec compiles models to C for full LLVM -O2 speed on the CPU without rustc or the Visual Studio build tools, and found no C compiler.\nDownload Zig {ZIG_VERSION} ({} MB, checked against its pinned SHA-256) from ziglang.org into {}?",
                release.size.div_ceil(1 << 20),
                dir.display()
            )),
        };
        if !allowed {
            tried.push((format!("Zig {ZIG_VERSION} download"), "not allowed".into()));
            return Err(Unavailable {
                tried,
                hint: "install clang or gcc, set WARPSPEC_CC, or allow the Zig download with --install-zig or WARPSPEC_INSTALL_ZIG=1".into(),
            });
        }

        let installed = (|| {
            // one install per cache at a time, held until the new Zig passes its probe, so a
            // concurrent discovery never moves a copy another is about to probe
            let _lock = lock_toolchains(self.cache_root)?;
            // a discovery that held the lock before this one may have installed it already
            let cached = zig(zig_exe(&dir), Origin::ZigCached);
            if cached.program.is_file() && probe(&cached, scratch.path()).is_ok() {
                return Ok(cached);
            }
            let cc = install_zig(release, self.cache_root, self.fetch)
                .map(|dir| zig(zig_exe(&dir), Origin::ZigInstalled))?;
            probe(&cc, scratch.path()).map(|()| cc)
        })();
        match installed {
            Ok(cc) => Ok(cc),
            Err(why) => {
                tried.push((format!("Zig {ZIG_VERSION} download"), why));
                Err(Unavailable {
                    tried,
                    hint: "install clang or gcc, or set WARPSPEC_CC".into(),
                })
            }
        }
    }
}

/// Holds the lock on `<cache>/toolchains` until dropped, waiting for another holder
fn lock_toolchains(cache_root: &Path) -> Result<std::fs::File, String> {
    let dir = cache_root.join("toolchains");
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let path = dir.join("install.lock");
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| format!("open {}: {e}", path.display()))?;
    file.lock()
        .map_err(|e| format!("lock {}: {e}", path.display()))?;
    Ok(file)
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

/// A directory removed with everything in it when dropped
pub(crate) struct TempDir(pub(crate) PathBuf);

impl TempDir {
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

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

/// Lowercase hex SHA-256 of the file at `path`
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Downloads `release`, checks its SHA-256 and unpacks it into
/// `zig_dir(cache_root, release.platform)`; returns the directory it installed into. A Zig
/// already there is replaced, since discovery installs only when none is there or the one
/// there failed its probe
pub fn install_zig(
    release: &ZigRelease,
    cache_root: &Path,
    fetch: &dyn Fetch,
) -> Result<PathBuf, String> {
    let dest = zig_dir(cache_root, release.platform);
    let toolchains = dest.parent().expect("zig_dir has a parent");
    std::fs::create_dir_all(toolchains)
        .map_err(|e| format!("create {}: {e}", toolchains.display()))?;
    // staging sits beside the destination so the final rename stays on one file system
    let staging = TempDir(toolchains.join(format!(
        ".zig-{ZIG_VERSION}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    )));
    std::fs::create_dir_all(staging.path())
        .map_err(|e| format!("create {}: {e}", staging.path().display()))?;

    let archive = staging.path().join(release.archive_name());
    fetch.fetch(release.url, &archive)?;
    let got = sha256_file(&archive)?;
    if got != release.sha256 {
        return Err(format!(
            "{} has SHA-256 {got}, not the pinned {}; nothing was installed",
            release.url, release.sha256
        ));
    }

    let unpacked = staging.path().join("unpacked");
    std::fs::create_dir_all(&unpacked)
        .map_err(|e| format!("create {}: {e}", unpacked.display()))?;
    let out = crate::proc::output(
        Command::new("tar")
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&unpacked),
    )
    .map_err(|e| format!("run tar: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "tar could not unpack {}: {}",
            archive.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let top = unpacked.join(release.top_dir());
    if !zig_exe(&top).is_file() {
        return Err(format!(
            "the archive holds no {}",
            zig_exe(Path::new(&release.top_dir())).display()
        ));
    }

    if dest.exists() {
        // the old copy leaves with the staging directory
        let _ = std::fs::rename(&dest, staging.path().join("replaced"));
    }
    match std::fs::rename(&top, &dest) {
        Ok(()) => Ok(dest),
        // another install finished first; its copy is the same release
        Err(_) if zig_exe(&dest).is_file() => Ok(dest),
        Err(e) => Err(format!("move {} to {}: {e}", top.display(), dest.display())),
    }
}

/// The C compiler for this machine, downloading Zig only with `consent`
pub fn discover(cache_root: &Path, consent: Consent) -> Result<CCompiler, Unavailable> {
    let env = Env::from_process();
    Discovery {
        env: &env,
        cache_root,
        consent,
        release: zig_release_for(std::env::consts::ARCH, std::env::consts::OS),
        fetch: &Curl,
        prompt: &mut Terminal,
    }
    .run()
}

#[cfg(test)]
mod tests {
    /// A prompt needs all three standard streams on a terminal outside CI, so a run piped into
    /// `tee` or reading a file never asks
    #[test]
    fn only_a_run_wholly_at_a_terminal_is_interactive() {
        use std::ffi::OsStr;
        assert!(interactive_with([true; 3], None));
        assert!(interactive_with([true; 3], Some(OsStr::new("false"))));
        assert!(interactive_with([true; 3], Some(OsStr::new(""))));
        assert!(!interactive_with([true; 3], Some(OsStr::new("true"))));
        assert!(!interactive_with([false, true, true], None));
        assert!(!interactive_with([true, false, true], None));
        assert!(!interactive_with([true, true, false], None));
    }

    #[cfg(unix)]
    use std::cell::Cell;

    use super::*;

    #[cfg(unix)]
    /// Copies a local file in place of a download, counting the calls
    #[cfg(unix)]
    struct LocalFetch {
        file: PathBuf,
        calls: Cell<u32>,
    }

    #[cfg(unix)]
    impl Fetch for LocalFetch {
        fn fetch(&self, _url: &str, dest: &Path) -> Result<(), String> {
            self.calls.set(self.calls.get() + 1);
            std::fs::copy(&self.file, dest)
                .map(|_| ())
                .map_err(|e| e.to_string())
        }
    }

    #[cfg(unix)]
    /// Answers a prompt with a fixed reply, counting the questions
    #[cfg(unix)]
    struct Answer(bool, u32);

    #[cfg(unix)]
    impl Prompt for Answer {
        fn confirm(&mut self, _message: &str) -> bool {
            self.1 += 1;
            self.0
        }
    }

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
    #[cfg(unix)]
    fn fake_cc(dir: &Path, name: &str, kind: Fake, log: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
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
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[cfg(unix)]
    fn discovery_with<'a>(
        env: &'a Env,
        root: &'a Path,
        consent: Consent,
        release: Option<&'a ZigRelease>,
        fetch: &'a dyn Fetch,
        prompt: &'a mut dyn Prompt,
    ) -> Discovery<'a> {
        Discovery {
            env,
            cache_root: root,
            consent,
            release,
            fetch,
            prompt,
        }
    }

    /// A mock Zig release: a tar.gz holding `zig-<platform>-<version>/zig`, a working fake
    /// compiler, and the release pinned to its real SHA-256
    #[cfg(unix)]
    fn mock_release(dir: &Path, log: &Path) -> (ZigRelease, PathBuf) {
        mock_release_for(dir, "mock-test", log)
    }

    #[cfg(unix)]
    fn mock_release_for(dir: &Path, platform: &'static str, log: &Path) -> (ZigRelease, PathBuf) {
        let pack = dir.join(format!("pack-{platform}"));
        let top = pack.join(format!("zig-{platform}-{ZIG_VERSION}"));
        std::fs::create_dir_all(&top).unwrap();
        fake_cc(&top, "zig", Fake::Works, log);
        let archive = dir.join(format!("zig-{platform}.tar.gz"));
        let st = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&pack)
            .arg(top.file_name().unwrap())
            .status()
            .unwrap();
        assert!(st.success());
        let sha: &'static str = String::leak(sha256_file(&archive).unwrap());
        let release = ZigRelease {
            platform,
            url: "https://ziglang.org/mock",
            sha256: sha,
            size: std::fs::metadata(&archive).unwrap().len(),
            kind: ArchiveKind::TarXz,
        };
        (release, archive)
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
    fn pinned_releases_cover_the_shipped_platforms() {
        for (arch, os) in [
            ("x86_64", "linux"),
            ("aarch64", "linux"),
            ("aarch64", "macos"),
            ("x86_64", "macos"),
            ("x86_64", "windows"),
        ] {
            let r = zig_release_for(arch, os).unwrap_or_else(|| panic!("{arch}-{os}"));
            assert!(r.url.starts_with("https://ziglang.org/download/"));
            assert!(r.url.contains(&r.top_dir()), "{}", r.url);
            assert_eq!(r.sha256.len(), 64);
            assert!(
                r.sha256
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            );
        }
        assert!(zig_release_for("x86_64", "freebsd").is_none());
        assert!(zig_release_for("riscv64", "linux").is_none());
    }

    #[test]
    fn consent_needs_a_flag_or_a_terminal() {
        let env = Env::default();
        assert_eq!(Consent::resolve(false, &env, false), Consent::Refused);
        assert_eq!(Consent::resolve(false, &env, true), Consent::Ask);
        assert_eq!(Consent::resolve(true, &env, false), Consent::Granted);
        let env = Env {
            install_zig: true,
            ..Env::default()
        };
        assert_eq!(Consent::resolve(false, &env, false), Consent::Granted);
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
        let fetch = LocalFetch {
            file: PathBuf::new(),
            calls: Cell::new(0),
        };
        let mut ask = Answer(false, 0);
        let find = |env: &Env, ask: &mut Answer| {
            discovery_with(env, r.path(), Consent::Refused, None, &fetch, ask).run()
        };

        // gcc on PATH, and a broken clang ahead of it, which is passed over
        fake_cc(&a, "clang", Fake::Broken, &log);
        let gcc = fake_cc(&b, "gcc", Fake::Works, &log);
        fake_cc(&b, "zig", Fake::Works, &log);
        let env = Env {
            path: vec![a.clone(), b.clone()],
            ..Env::default()
        };
        let cc = find(&env, &mut ask).unwrap();
        assert_eq!((cc.program, cc.origin), (gcc.clone(), Origin::System));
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
        let cc = find(&env_over, &mut ask).unwrap();
        assert_eq!(
            (cc.program, cc.lead, cc.origin),
            (over, vec!["-w".into()], Origin::Override)
        );
        let broken = Env {
            cc_override: Some(vec![a.join("clang").into()]),
            ..env.clone()
        };
        let err = find(&broken, &mut ask).unwrap_err();
        assert!(err.hint.contains("WARPSPEC_CC"), "{err}");

        // a compiler whose output this machine cannot load, such as a cross compiler's, fails
        // the probe even though it exits cleanly
        let junk = Env {
            cc_override: Some(vec![fake_cc(&a, "crosscc", Fake::Junk, &log).into()]),
            ..env.clone()
        };
        let err = find(&junk, &mut ask).unwrap_err();
        assert!(err.tried[0].1.contains("cannot load"), "{err}");

        // hidden visibility, as a model may build with, still exports the probe
        let hidden = Env {
            cc_override: Some(vec![real_cc().into(), "-fvisibility=hidden".into()]),
            ..env.clone()
        };
        find(&hidden, &mut ask).unwrap();

        // with no C compiler, zig on PATH runs as `zig cc`
        std::fs::remove_file(&gcc).unwrap();
        let cc = find(&env, &mut ask).unwrap();
        assert_eq!(
            (cc.lead, cc.origin),
            (vec![OsString::from("cc")], Origin::ZigOnPath)
        );

        // without zig on PATH, the cached install
        std::fs::remove_file(b.join("zig")).unwrap();
        let host_platform = format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS);
        let cached = zig_dir(r.path(), &host_platform);
        std::fs::create_dir_all(&cached).unwrap();
        fake_cc(&cached, "zig", Fake::Works, &log);
        let cc = find(&env, &mut ask).unwrap();
        assert_eq!(
            (cc.program, cc.origin),
            (cached.join("zig"), Origin::ZigCached)
        );

        // and with nothing at all, unavailable, naming every candidate
        std::fs::remove_dir_all(&cached).unwrap();
        let err = find(&env, &mut ask).unwrap_err();
        let tried: Vec<&str> = err.tried.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(tried.len(), 4, "{err}");
        assert!(
            tried[0].ends_with("clang")
                && tried[1] == "gcc"
                && tried[2] == "cc"
                && tried[3] == "zig",
            "{err}"
        );
        assert_eq!(fetch.calls.get(), 0);
        assert_eq!(ask.1, 0);
    }

    #[cfg(unix)]
    #[test]
    fn no_download_without_consent() {
        let r = root();
        let log = r.path().join("log");
        let (release, archive) = mock_release(r.path(), &log);
        let fetch = LocalFetch {
            file: archive,
            calls: Cell::new(0),
        };
        let env = Env {
            path: vec![r.path().join("empty")],
            ..Env::default()
        };

        let mut ask = Answer(true, 0);
        let err = discovery_with(
            &env,
            r.path(),
            Consent::Refused,
            Some(&release),
            &fetch,
            &mut ask,
        )
        .run()
        .unwrap_err();
        assert_eq!(
            fetch.calls.get(),
            0,
            "a non-interactive run must not download"
        );
        assert_eq!(ask.1, 0, "a non-interactive run must not prompt");
        assert!(
            err.hint.contains("--install-zig") && err.hint.contains("WARPSPEC_INSTALL_ZIG"),
            "{err}"
        );

        // a no at the prompt downloads nothing either
        let mut no = Answer(false, 0);
        discovery_with(
            &env,
            r.path(),
            Consent::Ask,
            Some(&release),
            &fetch,
            &mut no,
        )
        .run()
        .unwrap_err();
        assert_eq!((no.1, fetch.calls.get()), (1, 0));
        assert!(!zig_dir(r.path(), release.platform).exists());

        // a yes installs it, and the next discovery finds the cached copy without a download
        let mut yes = Answer(true, 0);
        let cc = discovery_with(
            &env,
            r.path(),
            Consent::Ask,
            Some(&release),
            &fetch,
            &mut yes,
        )
        .run()
        .unwrap();
        assert_eq!((cc.origin, fetch.calls.get()), (Origin::ZigInstalled, 1));
        assert_eq!(cc.program, zig_dir(r.path(), release.platform).join("zig"));
        let cc = discovery_with(
            &env,
            r.path(),
            Consent::Refused,
            Some(&release),
            &fetch,
            &mut no,
        )
        .run()
        .unwrap();
        assert_eq!((cc.origin, fetch.calls.get()), (Origin::ZigCached, 1));

        // a cached Zig that fails its probe is replaced by a verified download, not reused
        let cached = zig_dir(r.path(), release.platform);
        fake_cc(&cached, "zig", Fake::Broken, &log);
        let cc = discovery_with(
            &env,
            r.path(),
            Consent::Granted,
            Some(&release),
            &fetch,
            &mut no,
        )
        .run()
        .unwrap();
        assert_eq!((cc.origin, fetch.calls.get()), (Origin::ZigInstalled, 2));
        assert!(
            !std::fs::read_to_string(cached.join("zig"))
                .unwrap()
                .contains("broken")
        );
    }

    #[cfg(unix)]
    #[test]
    fn install_checks_sha256_and_moves_into_place_whole() {
        let r = root();
        let log = r.path().join("log");
        let (release, archive) = mock_release(r.path(), &log);
        let fetch = LocalFetch {
            file: archive,
            calls: Cell::new(0),
        };

        let wrong = ZigRelease {
            sha256: "0000000000000000000000000000000000000000000000000000000000000000",
            ..release
        };
        let err = install_zig(&wrong, r.path(), &fetch).unwrap_err();
        assert!(err.contains("not the pinned"), "{err}");
        let toolchains = r.path().join("toolchains");
        assert!(!zig_dir(r.path(), release.platform).exists());
        // the staging directory is gone too
        assert_eq!(std::fs::read_dir(&toolchains).unwrap().count(), 0);

        let missing = ZigRelease {
            platform: "other",
            ..release
        };
        let err = install_zig(&missing, r.path(), &fetch).unwrap_err();
        assert!(err.contains("holds no"), "{err}");
        assert!(!zig_dir(r.path(), missing.platform).exists());

        let dir = install_zig(&release, r.path(), &fetch).unwrap();
        assert_eq!(dir, zig_dir(r.path(), release.platform));
        assert!(dir.join("zig").is_file());
        assert_eq!(std::fs::read_dir(&toolchains).unwrap().count(), 1);
        // installing over a copy replaces it whole, leaving no staging or old copy behind
        std::fs::write(dir.join("stale"), "").unwrap();
        install_zig(&release, r.path(), &fetch).unwrap();
        assert_eq!(fetch.calls.get(), 4);
        assert!(dir.join("zig").is_file() && !dir.join("stale").exists());
        assert_eq!(std::fs::read_dir(&toolchains).unwrap().count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn platform_zig_installs_do_not_clobber_each_other() {
        let r = root();
        let log = r.path().join("log");
        let (arm_release, arm_archive) = mock_release_for(r.path(), "aarch64-macos", &log);
        let (x64_release, x64_archive) = mock_release_for(r.path(), "x86_64-macos", &log);
        let arm_fetch = LocalFetch {
            file: arm_archive,
            calls: Cell::new(0),
        };
        let x64_fetch = LocalFetch {
            file: x64_archive,
            calls: Cell::new(0),
        };
        let env = Env {
            path: vec![r.path().join("empty")],
            ..Env::default()
        };
        let mut ask = Answer(false, 0);

        let arm = discovery_with(
            &env,
            r.path(),
            Consent::Granted,
            Some(&arm_release),
            &arm_fetch,
            &mut ask,
        )
        .run()
        .unwrap();
        let x64 = discovery_with(
            &env,
            r.path(),
            Consent::Granted,
            Some(&x64_release),
            &x64_fetch,
            &mut ask,
        )
        .run()
        .unwrap();
        assert_ne!(arm.program, x64.program);
        assert_eq!(arm.program, zig_dir(r.path(), "aarch64-macos").join("zig"));
        assert_eq!(x64.program, zig_dir(r.path(), "x86_64-macos").join("zig"));

        // switching back reuses each platform's cached copy without downloading again
        let arm_again = discovery_with(
            &env,
            r.path(),
            Consent::Refused,
            Some(&arm_release),
            &arm_fetch,
            &mut ask,
        )
        .run()
        .unwrap();
        let x64_again = discovery_with(
            &env,
            r.path(),
            Consent::Refused,
            Some(&x64_release),
            &x64_fetch,
            &mut ask,
        )
        .run()
        .unwrap();
        assert_eq!(
            (arm_again.origin, arm_fetch.calls.get()),
            (Origin::ZigCached, 1)
        );
        assert_eq!(
            (x64_again.origin, x64_fetch.calls.get()),
            (Origin::ZigCached, 1)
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
        let cc = discover(r.path(), Consent::Refused).unwrap_or_else(|e| panic!("{e}"));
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

    #[test]
    fn sha256_of_a_known_file() {
        let r = root();
        let f = r.path().join("abc");
        std::fs::write(&f, "abc").unwrap();
        assert_eq!(
            sha256_file(&f).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

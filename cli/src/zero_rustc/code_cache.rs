//! The cache of compiled models, `code/` in warpspec's cache: one `.wscode` file per model
//! Cranelift compiled ([`warpspec_cranelift::wscode`]), so a later check maps the code instead of
//! compiling it again
//!
//! A file is named `<build>-<model>.wscode`. `<build>` names everything that decides what the
//! code means apart from the model: the file format, the model ABI, this `warpspec` build
//! ([`CODE_BUILD`]) and the CPU target with its features and Cranelift settings. `<model>` names
//! the model's generated Rust, its IR and its description. The file is stamped with the whole
//! name, so one renamed, cut short or corrupted is refused and replaced
//!
//! The cache keeps within a budget, [`DEFAULT_MAX`] or `WARPSPEC_CODE_CACHE_MAX`. Only a write
//! tidies it: it removes every file of another build, then the least recently used files until
//! the rest fit. A hit reads its one file and nothing else, touching its time at most once an
//! hour so the least recently used order holds

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};
use warpspec_cranelift::wscode::{Artifact, FORMAT};

include!(concat!(env!("OUT_DIR"), "/code_build.rs"));

/// The budget's variable: bytes, with an optional K, M, G or T suffix; 0 turns the cache off
pub const ENV_MAX: &str = "WARPSPEC_CODE_CACHE_MAX";
/// The budget without `WARPSPEC_CODE_CACHE_MAX`: 512 MiB, thousands of compiled models
pub const DEFAULT_MAX: u64 = 512 << 20;
/// How stale a hit's time may grow before the hit touches it
const TOUCH_AFTER: Duration = Duration::from_secs(3600);
/// How old a partial file must be before a write takes it for one a dead process left
const PARTIAL_AGE: Duration = Duration::from_secs(3600);
const SUFFIX: &str = ".wscode";
/// The lock in `code/` a write holds while it files its model and tidies, so two writers never
/// both count the other's new file over the budget and evict it
pub const LOCK: &str = "write.lock";
/// The largest file the cache writes or reads, whatever the budget: a compiled model is
/// kilobytes to a few megabytes, so a larger file is a damaged one, which a hit must not
/// allocate for
const MAX_FILE: u64 = 256 << 20;

/// The `code/` directory of a cache and the budget it keeps to
#[derive(Clone, Debug)]
pub struct CodeCache {
    dir: PathBuf,
    max: u64,
}

/// What a file of the cache is named by
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    build: &'static str,
    model: String,
}

impl Key {
    /// The key of a model: its generated Rust `model`, its IR `lir` when the generator wrote
    /// one, and its `description`, compiled by this build for this CPU
    pub fn of(model: &[u8], lir: Option<&[u8]>, description: &[u8]) -> Result<Self, String> {
        let mut h = Sha256::new();
        for part in [model, lir.unwrap_or(b"\0no lir"), description] {
            h.update((part.len() as u64).to_le_bytes());
            h.update(part);
        }
        Ok(Key {
            build: build_tag()?,
            model: hex(&h.finalize())[..40].to_string(),
        })
    }

    /// The file's name
    pub fn file_name(&self) -> String {
        format!("{}-{}{SUFFIX}", self.build, self.model)
    }
}

/// `<build>`: the file format, the model ABI, this build and the CPU target, once per process
fn build_tag() -> Result<&'static str, String> {
    static TAG: std::sync::OnceLock<Result<String, String>> = std::sync::OnceLock::new();
    TAG.get_or_init(|| {
        let target = warpspec_cranelift::target_id().map_err(|e| e.to_string())?;
        let mut h = Sha256::new();
        for part in [
            FORMAT.to_le_bytes().as_slice(),
            tla_gpu_host::model_abi::ABI_VERSION
                .to_le_bytes()
                .as_slice(),
            CODE_BUILD.as_bytes(),
            target.as_bytes(),
        ] {
            h.update((part.len() as u64).to_le_bytes());
            h.update(part);
        }
        Ok(hex(&h.finalize())[..16].to_string())
    })
    .as_deref()
    .map_err(Clone::clone)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The budget `WARPSPEC_CODE_CACHE_MAX` sets, or the default
pub fn max_bytes() -> Result<u64, String> {
    match std::env::var(ENV_MAX) {
        Ok(v) if !v.trim().is_empty() => {
            crate::cache_cmd::parse_bytes(v.trim()).map_err(|e| format!("{ENV_MAX}={v}: {e}"))
        }
        _ => Ok(DEFAULT_MAX),
    }
}

/// What a write removed to keep the cache tidy
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tidied {
    /// Files of another build, or partial files a dead process left
    pub stale: u64,
    /// Files of this build removed, least recently used first, to fit the budget
    pub evicted: u64,
    pub freed_bytes: u64,
}

impl CodeCache {
    /// The code cache of the cache at `root`, keeping to the budget the environment sets
    pub fn new(root: &Path) -> Result<Self, String> {
        Ok(CodeCache {
            dir: root.join(crate::cache::CODE),
            max: max_bytes()?,
        })
    }

    fn path(&self, key: &Key) -> PathBuf {
        self.dir.join(key.file_name())
    }

    /// The largest file this cache writes, and so reads: one larger than the whole budget is
    /// never kept
    fn file_limit(&self) -> u64 {
        self.max.min(MAX_FILE)
    }

    /// The compiled model filed under `key`, or None when there is none or it is unreadable
    /// or larger than any this cache writes, which it removes for a write to replace. Reads
    /// that one file only, and at most [`MAX_FILE`] bytes of it
    pub fn get(&self, key: &Key) -> Option<Artifact> {
        if self.max == 0 {
            return None;
        }
        let path = self.path(key);
        let file = std::fs::File::open(&path).ok()?;
        let meta = file.metadata().ok()?;
        let limit = self.file_limit();
        // one past the limit, so a file that grew since its metadata was read is caught too
        let mut bytes = Vec::with_capacity(meta.len().min(limit) as usize);
        std::io::Read::read_to_end(&mut std::io::Read::take(file, limit + 1), &mut bytes).ok()?;
        let decoded = match bytes.len() as u64 > limit {
            true => Err("a file larger than any this cache writes".to_string()),
            // SAFETY: a file named for this key was written by `put` in a warpspec of this
            // build, as `<build>` names CODE_BUILD, the format and the CPU target: the cache
            // directory is the user's own, as trusted as the executable reading it
            false => unsafe { Artifact::decode(&bytes, key.file_name().as_bytes()) },
        };
        match decoded {
            Ok(a) => {
                let stale = meta
                    .modified()
                    .ok()
                    .and_then(|m| SystemTime::now().duration_since(m).ok())
                    .is_some_and(|age| age > TOUCH_AFTER);
                if stale {
                    // only orders the least recently used, so failing to touch it fails nothing
                    let _ = std::fs::File::options()
                        .write(true)
                        .open(&path)
                        .and_then(|f| f.set_modified(SystemTime::now()));
                }
                Some(a)
            }
            Err(_) => {
                let _ = std::fs::remove_file(&path);
                None
            }
        }
    }

    /// Files `artifact` under `key`, then tidies the cache, holding [`LOCK`] for both; a file
    /// larger than the whole budget is not kept
    pub fn put(&self, key: &Key, artifact: &Artifact) -> Result<Tidied, String> {
        let name = key.file_name();
        let bytes = artifact.encode(name.as_bytes())?;
        if bytes.len() as u64 > self.file_limit() {
            return Ok(Tidied::default());
        }
        std::fs::create_dir_all(&self.dir)
            .map_err(|e| format!("create {}: {e}", self.dir.display()))?;
        let path = self.path(key);
        let tmp = self
            .dir
            .join(format!("{name}.partial-{}", std::process::id()));
        std::fs::write(&tmp, &bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        let lock_path = self.dir.join(LOCK);
        let lock = std::fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .and_then(|f| f.lock().map(|()| f))
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                format!("lock {}: {e}", lock_path.display())
            })?;
        if let Err(e) = std::fs::rename(&tmp, &path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!(
                "rename {} to {}: {e}",
                tmp.display(),
                path.display()
            ));
        }
        let tidied = self.tidy(&name);
        drop(lock);
        Ok(tidied)
    }

    /// Removes other builds' files and dead writers' partial files, then this build's least
    /// recently used files until the rest fit the budget, never `keep`
    fn tidy(&self, keep: &str) -> Tidied {
        let mut out = Tidied::default();
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return out;
        };
        let build = build_tag().unwrap_or_default();
        let now = SystemTime::now();
        let mut ours: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        let mut total = 0u64;
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(parsed) = parse_name(&name) else {
                // not a file this cache writes
                continue;
            };
            let Ok(meta) = e.metadata() else {
                continue;
            };
            let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let stale = match parsed {
                Name::Code { build: b } => b != build,
                Name::Partial => now
                    .duration_since(modified)
                    .is_ok_and(|age| age > PARTIAL_AGE),
            };
            if stale {
                if std::fs::remove_file(e.path()).is_ok() {
                    out.stale += 1;
                    out.freed_bytes += meta.len();
                }
                continue;
            }
            if let Name::Code { .. } = parsed {
                total += meta.len();
                if name != keep {
                    ours.push((modified, meta.len(), e.path()));
                }
            }
        }
        ours.sort();
        for (_, len, path) in ours {
            if total <= self.max {
                break;
            }
            if std::fs::remove_file(&path).is_ok() {
                total -= len;
                out.evicted += 1;
                out.freed_bytes += len;
            }
        }
        out
    }
}

/// A name in `code/`
enum Name<'a> {
    Code {
        build: &'a str,
    },
    /// `<name>.partial-<pid>`, a file being written
    Partial,
}

fn parse_name(name: &str) -> Option<Name<'_>> {
    if let Some((base, pid)) = name.split_once(".partial-") {
        return (is_code_name(base) && !pid.is_empty() && pid.bytes().all(|b| b.is_ascii_digit()))
            .then_some(Name::Partial);
    }
    is_code_name(name).then(|| Name::Code { build: &name[..16] })
}

/// Whether `name` is `<16 hex>-<40 hex>.wscode`
pub fn is_code_name(name: &str) -> bool {
    let hexes = |s: &str, n: usize| {
        s.len() == n
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    name.strip_suffix(SUFFIX)
        .and_then(|s| s.split_once('-'))
        .is_some_and(|(b, m)| hexes(b, 16) && hexes(m, 40))
}

/// Whether `name` is a file `code/` holds: a compiled model or one being written
pub fn is_cache_file(name: &str) -> bool {
    parse_name(name).is_some()
}

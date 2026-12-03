//! The on-disk cache: `runtime/<hash>/` holds the embedded host sources, written when a runner
//! is first built with rustc, `bundled/<hash>/` the generator's bundled modules, `models/<key>/`
//! one generated model and its compiled runner, `inputs/<key>.json` what the generator wrote
//! for one set of inputs, `digests/` the SHA-256 of the generator executable the input keys
//! cover, and `targets/<hash>/` the cargo build directory every runner built from runtime
//! `<hash>` shares, where the host library compiles once and a new model recompiles only the
//! runner binary

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use color_eyre::eyre::{Result, WrapErr, eyre};
use sha2::{Digest, Sha256};

use crate::generator::Generated;

/// The cache root and the directories under it
#[derive(Clone, Debug)]
pub struct Cache {
    pub root: PathBuf,
}

impl Cache {
    /// `--cache-dir`, else `$WARPSPEC_CACHE_DIR`, `$XDG_CACHE_HOME/warpspec` or the platform's
    /// default (`default_root`)
    pub fn locate(flag: Option<&Path>) -> Result<Self> {
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
        let root = match flag {
            Some(dir) => dir.to_path_buf(),
            None => match var("WARPSPEC_CACHE_DIR") {
                Some(dir) => PathBuf::from(dir),
                None => match var("XDG_CACHE_HOME") {
                    Some(dir) => PathBuf::from(dir).join("warpspec"),
                    None => default_root()?,
                },
            },
        };
        std::fs::create_dir_all(&root)
            .wrap_err_with(|| format!("create cache directory {}", root.display()))?;
        let root = std::path::absolute(&root)?;
        Ok(Self { root })
    }

    pub fn runtime_dir(&self, hash: &str) -> PathBuf {
        self.root.join("runtime").join(hash)
    }

    pub fn bundled_dir(&self, hash: &str) -> PathBuf {
        self.root.join("bundled").join(hash)
    }

    pub fn model_dir(&self, key: &str) -> PathBuf {
        self.root.join("models").join(key)
    }

    /// The generation recorded for the generator inputs `key` (`generator::input_key`)
    pub fn recorded(&self, key: &str) -> Option<Generated> {
        let text = std::fs::read(self.inputs_file(key)).ok()?;
        serde_json::from_slice(&text).ok()
    }

    /// Records `generated` as what the generator wrote for the inputs `key`
    pub fn record(&self, key: &str, generated: &Generated) -> Result<()> {
        let path = self.inputs_file(key);
        let dir = path.parent().expect("inputs/<key>.json has a parent");
        std::fs::create_dir_all(dir).wrap_err_with(|| format!("create {}", dir.display()))?;
        let tmp = path.with_extension(format!("partial-{}", std::process::id()));
        std::fs::write(&tmp, serde_json::to_vec(generated)?)
            .wrap_err_with(|| format!("write {}", tmp.display()))?;
        std::fs::rename(&tmp, &path)
            .wrap_err_with(|| format!("rename {} to {}", tmp.display(), path.display()))
    }

    fn inputs_file(&self, key: &str) -> PathBuf {
        self.root.join("inputs").join(format!("{key}.json"))
    }

    /// Lowercase hex SHA-256 of the executable at `path` before the program runs: remembered
    /// by an earlier `exe_digest` of the file as it is now, which takes no reading of the file,
    /// or, where this platform remembers none (`MEMO`), hashed now, so a lookup keyed on it
    /// still finds what earlier checks recorded
    pub fn known_exe_digest(&self, path: &Path) -> Option<String> {
        self.known_digest(path, MEMO)
    }

    fn known_digest(&self, path: &Path, memo: bool) -> Option<String> {
        if !memo {
            return self.digest(path, false);
        }
        let id = file_identity(path)?;
        let text = std::fs::read_to_string(self.digest_memo(&id)).ok()?;
        let (who, digest) = text.split_once('\n')?;
        (who == id && digest.len() == 64).then(|| digest.to_string())
    }

    /// Lowercase hex SHA-256 of the executable at `path`, or `None` when it cannot be read or
    /// is a script (`#!`), whose bytes say nothing about the program it runs. Hashing a
    /// generator of several megabytes took longer than the rest of a warm check, so the digest
    /// is remembered under `digests/` by the file's identity (`file_identity`), which any write
    /// to the file changes
    pub fn exe_digest(&self, path: &Path) -> Option<String> {
        self.digest(path, MEMO)
    }

    fn digest(&self, path: &Path, memo: bool) -> Option<String> {
        if memo && let Some(d) = self.known_digest(path, true) {
            return Some(d);
        }
        let id = memo.then(|| file_identity(path)).flatten();
        let bytes = std::fs::read(path).ok()?;
        if bytes.starts_with(b"#!") {
            return None;
        }
        let digest = hash_bytes(&bytes);
        // the file may have changed while it was read, so the memo is kept only when its
        // identity is still the one read before
        if let Some(id) = id
            && file_identity(path).as_deref() == Some(id.as_str())
        {
            let _ = write_atomic(&self.digest_memo(&id), format!("{id}\n{digest}").as_bytes());
        }
        Some(digest)
    }

    fn digest_memo(&self, id: &str) -> PathBuf {
        self.root.join("digests").join(&id[..32])
    }

    /// The cargo target directory the runners built from runtime `hash` share. Another
    /// warpspec's runtime gets its own, so it never builds over this one's host library
    pub fn target_dir(&self, hash: &str) -> PathBuf {
        self.root.join("targets").join(hash)
    }

    /// A fresh directory under `tmp/` for one invocation's scratch files, removed when the
    /// returned guard drops
    pub fn scratch(&self, tag: &str) -> Result<Scratch> {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = self.root.join("tmp").join(format!(
            "{tag}-{}-{nanos}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).wrap_err_with(|| format!("create {}", dir.display()))?;
        Ok(Scratch(dir))
    }

    /// Holds the lock for runtime `hash` until dropped, serializing writes and stale-tree
    /// replacement for that runtime directory across processes
    pub fn runtime_lock(&self, hash: &str) -> Result<File> {
        std::fs::create_dir_all(&self.root)
            .wrap_err_with(|| format!("create {}", self.root.display()))?;
        let path = self.root.join(format!("runtime-{hash}.lock"));
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .wrap_err_with(|| format!("open {}", path.display()))?;
        file.lock()
            .wrap_err_with(|| format!("lock {}", path.display()))?;
        Ok(file)
    }

    /// Holds the build lock until dropped. Runner builds share `targets/<hash>/`, and each copies
    /// the binary cargo writes at one fixed path out of it, so they take turns
    pub fn build_lock(&self, on_wait: impl FnOnce()) -> Result<File> {
        let path = self.root.join("build.lock");
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .wrap_err_with(|| format!("open {}", path.display()))?;
        match file.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                on_wait();
                file.lock().wrap_err("wait for the build lock")?;
            }
            Err(std::fs::TryLockError::Error(e)) => {
                return Err(e).wrap_err_with(|| format!("lock {}", path.display()));
            }
        }
        Ok(file)
    }
}

/// `~/.cache/warpspec`
#[cfg(not(windows))]
fn default_root() -> Result<PathBuf> {
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| eyre!("no cache directory: set HOME, WARPSPEC_CACHE_DIR or --cache-dir"))?;
    Ok(PathBuf::from(home).join(".cache").join("warpspec"))
}

/// `%LOCALAPPDATA%\warpspec`, which stays on this machine rather than roaming with the profile
#[cfg(windows)]
fn default_root() -> Result<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            eyre!("no cache directory: set LOCALAPPDATA, WARPSPEC_CACHE_DIR or --cache-dir")
        })?;
    Ok(PathBuf::from(local).join("warpspec"))
}

/// A scratch directory, removed with everything in it when dropped
#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // a directory renamed into place is gone from here already
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Lowercase hex SHA-256 of `bytes`
fn hash_bytes(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Lowercase hex SHA-256 over `parts`, each length-prefixed so that no two part lists
/// hash the same
pub fn hash_parts<'a>(parts: impl IntoIterator<Item = &'a [u8]>) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether digests are remembered, which takes `file_identity`'s inode and change time.
/// Windows exposes neither on stable Rust, and a file replaced there with its old size and
/// modification time would keep the old digest, so it hashes every time
const MEMO: bool = cfg!(unix);

/// What identifies the file at `path` without reading it: its path, size and modification
/// time, and on Unix its device, inode and change time, which no tool sets back, so a file
/// rewritten in place with its old size and modification time still gets another
pub fn file_identity(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    #[cfg(unix)]
    let extra = {
        use std::os::unix::fs::MetadataExt;
        format!(
            "{} {} {}.{}",
            meta.dev(),
            meta.ino(),
            meta.ctime(),
            meta.ctime_nsec()
        )
    };
    #[cfg(not(unix))]
    let extra = String::new();
    Some(hash_parts([
        path.as_os_str().as_encoded_bytes(),
        &meta.len().to_le_bytes(),
        &modified.to_le_bytes(),
        extra.as_bytes(),
    ]))
}

/// Writes `bytes` to `to` through a temporary file and a rename, so no reader sees part of it
fn write_atomic(to: &Path, bytes: &[u8]) -> Result<()> {
    let dir = to.parent().expect("a cache file has a parent");
    std::fs::create_dir_all(dir).wrap_err_with(|| format!("create {}", dir.display()))?;
    let tmp = to.with_extension(format!("partial-{}", std::process::id()));
    std::fs::write(&tmp, bytes).wrap_err_with(|| format!("write {}", tmp.display()))?;
    std::fs::rename(&tmp, to)
        .wrap_err_with(|| format!("rename {} to {}", tmp.display(), to.display()))
}

/// Copies `from` to `to` through a temporary file and a rename, keeping the permissions
pub fn copy_atomic(from: &Path, to: &Path) -> Result<()> {
    let tmp = to.with_extension(format!("partial-{}", std::process::id()));
    std::fs::copy(from, &tmp)
        .wrap_err_with(|| format!("copy {} to {}", from.display(), tmp.display()))?;
    std::fs::rename(&tmp, to)
        .wrap_err_with(|| format!("rename {} to {}", tmp.display(), to.display()))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::Cache;

    /// The digest is remembered for the file as it is, and a rewrite of the file is hashed
    /// again; a script has none
    #[test]
    fn an_executable_s_digest_is_remembered_until_it_changes() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache {
            root: dir.path().join("cache"),
        };
        let exe = dir.path().join("tla-gpu-gen");
        std::fs::write(&exe, b"generator one").unwrap();
        assert_eq!(cache.known_digest(&exe, true), None);
        let one = cache.digest(&exe, true).unwrap();
        assert_eq!(
            one,
            "a738335ecd000a6b220df198f739ba0da3a23e8124749c2384fd3d1ac6fcff31"
        );
        assert_eq!(
            cache.known_digest(&exe, true).as_deref(),
            Some(one.as_str())
        );

        // the same length, so only the file's identity tells the two apart: its inode and
        // change time on Unix, while elsewhere only the modification time could, which a
        // coarse clock may leave unchanged
        std::fs::write(&exe, b"generator two").unwrap();
        #[cfg(unix)]
        assert_eq!(cache.known_digest(&exe, true), None);
        let two = "8b955764476ffd9487a715966495f11c70277882af5f7e61df78aca27bf7fd0d";
        #[cfg(unix)]
        assert_eq!(cache.digest(&exe, true).as_deref(), Some(two));

        // with no memo, as on Windows, the digest is hashed up front, so a lookup keyed on it
        // still hits, and nothing is remembered
        let bare = Cache {
            root: dir.path().join("bare"),
        };
        assert_eq!(bare.known_digest(&exe, false).as_deref(), Some(two));
        assert_eq!(bare.digest(&exe, false).as_deref(), Some(two));
        assert!(!bare.root.join("digests").exists());

        let script = dir.path().join("launcher");
        std::fs::write(&script, b"#!/bin/sh\nexec tla-gpu-gen \"$@\"\n").unwrap();
        assert_eq!(cache.exe_digest(&script), None);
    }

    #[test]
    fn each_runtime_builds_in_its_own_target_dir() {
        let cache = Cache {
            root: PathBuf::from("/cache"),
        };
        assert_eq!(cache.target_dir("0a1b"), Path::new("/cache/targets/0a1b"));
        assert_ne!(cache.target_dir("0a1b"), cache.target_dir("2c3d"));
    }
}

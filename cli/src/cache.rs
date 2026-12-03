//! The on-disk cache: `runtime/<hash>/` holds the embedded host sources, `models/<key>/`
//! one generated model and its compiled runner, `inputs/<key>.json` what the generator wrote
//! for one set of inputs, and `targets/<hash>/` the cargo build directory every runner built from
//! runtime `<hash>` shares, where the host library compiles once and a new model recompiles
//! only the runner binary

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

    #[test]
    fn each_runtime_builds_in_its_own_target_dir() {
        let cache = Cache {
            root: PathBuf::from("/cache"),
        };
        assert_eq!(cache.target_dir("0a1b"), Path::new("/cache/targets/0a1b"));
        assert_ne!(cache.target_dir("0a1b"), cache.target_dir("2c3d"));
    }
}

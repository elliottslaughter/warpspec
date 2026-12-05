//! The host driver, shared model and kernel sources embedded at build time (build.rs),
//! written out under the cache so `warpspec` needs no repository checkout to compile a runner

use std::path::{Path, PathBuf};

use color_eyre::eyre::{Result, WrapErr, eyre};

use crate::cache::Cache;

include!(concat!(env!("OUT_DIR"), "/runtime_files.rs"));

/// Hash of every embedded file and its path: the runtime tree's directory name, and part of
/// every model's cache key, so a changed driver never reuses a runner built from the old one.
/// build.rs computes it, so naming the runtime costs a check nothing
pub fn hash() -> &'static str {
    HASH
}

/// Why this build cannot check specs: a packaged crate built outside the repository embeds no
/// runtime sources
pub const NOT_EMBEDDED: &str = "this warpspec was built from a packaged crate without the runtime sources; install a release binary (https://github.com/praveenperera/warpspec/releases) or build from the repository";

/// Whether this build embedded the runtime sources every check writes into the cache, or why
/// not; `check` and `doctor` both ask this
pub fn embedded() -> Result<(), &'static str> {
    if EMBEDDED { Ok(()) } else { Err(NOT_EMBEDDED) }
}

/// A directory holding the embedded files in the repository's layout
#[derive(Clone, Debug)]
pub struct Tree {
    pub root: PathBuf,
}

impl Tree {
    pub fn host_dir(&self) -> PathBuf {
        self.root.join("host")
    }

    pub fn kernels_dir(&self) -> PathBuf {
        self.root.join("kernels")
    }
}

/// The shared tree under `runtime/<hash>/`: the embedded files except the GPU kernels,
/// which only a GPU build reads, from its own full copy (`write_into`)
#[derive(Clone, Debug)]
pub struct SharedTree {
    pub root: PathBuf,
}

impl SharedTree {
    pub fn host_dir(&self) -> PathBuf {
        self.root.join("host")
    }
}

/// The generator's bundled modules (TLC's Bags) under `bundled/<hash>/`, apart from the shared
/// tree so a check that builds no runner with rustc writes only them
#[derive(Clone, Debug)]
pub struct Bundled {
    pub root: PathBuf,
}

impl Bundled {
    /// The directory passed as the generator's last `--lib`, so an installed generator finds
    /// the modules without its source directory
    pub fn modules_dir(&self) -> PathBuf {
        self.root.join("gen/modules")
    }
}

/// Whether the shared tree holds the embedded file `rel`
fn shared_file(rel: &str) -> bool {
    !rel.starts_with("kernels/")
}

/// Whether the bundled tree holds the embedded file `rel`
fn bundled_file(rel: &str) -> bool {
    rel.starts_with("gen/modules/")
}

/// The driver sources' directory in the shared tree `shared` writes, known before the tree is,
/// so a runner's cache key, which reads the cargo config a build there would, needs no tree
pub fn shared_host_dir(cache: &Cache) -> PathBuf {
    cache.runtime_dir(hash()).join("host")
}

/// The shared tree under `runtime/<hash>/`, written once, which the rustc runner builds read
pub fn shared(cache: &Cache) -> Result<SharedTree> {
    let hash = hash();
    let root = cache.runtime_dir(hash);
    if is_complete(&root) {
        return Ok(SharedTree { root });
    }

    // serialize concurrent repairs of one runtime hash so a process that saw a pruned tree
    // before another finished installing it never moves the new tree aside. std locks with
    // flock on Linux and macOS and LockFileEx on Windows, each held per open file, so threads
    // of one process that each open the lock exclude each other too
    let _lock = cache.runtime_lock(hash)?;
    install(cache, &root, hash, shared_file, |_| {})?;
    Ok(SharedTree { root })
}

/// The generator's bundled modules under `bundled/<hash>/`, written once
pub fn bundled(cache: &Cache) -> Result<Bundled> {
    let hash = hash();
    let root = cache.bundled_dir(hash);
    if is_complete(&root) {
        return Ok(Bundled { root });
    }
    let _lock = cache.runtime_lock(hash)?;
    install(cache, &root, hash, bundled_file, |_| {})?;
    Ok(Bundled { root })
}

/// Whether `root` holds a finished tree: one only ever arrives whole, by rename
fn is_complete(root: &Path) -> bool {
    root.join(".complete").is_file()
}

/// The points in `install` where a test publishes a tree the way a binary from before the
/// runtime lock could, without taking it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Staged,
    MovedAside,
}

/// How many times `install` replaces an incomplete tree before giving up on a cache that
/// another process keeps rewriting
const INSTALL_ATTEMPTS: usize = 4;

/// Installs the embedded files `keep` picks at `root` unless a complete one is there. A binary from before
/// the runtime lock may publish a complete tree at any point without it; one for the same
/// hash holds the same files, so a complete tree found at `root` is kept rather than moved
/// aside or treated as a failed install
fn install(
    cache: &Cache,
    root: &Path,
    hash: &str,
    keep: impl Fn(&str) -> bool,
    mut at: impl FnMut(Step),
) -> Result<()> {
    if is_complete(root) {
        return Ok(());
    }

    let stage = cache.scratch("runtime")?;
    write_files(stage.path(), keep)?;
    std::fs::write(stage.path().join(".complete"), hash)?;
    std::fs::create_dir_all(root.parent().expect("a tree has a parent"))?;
    at(Step::Staged);

    for _ in 0..INSTALL_ATTEMPTS {
        if is_complete(root) {
            return Ok(());
        }
        let err = match std::fs::rename(stage.path(), root) {
            Ok(()) => return Ok(()),
            Err(err) => err,
        };
        if root.symlink_metadata().is_err() {
            return Err(err).wrap_err_with(|| {
                format!("could not write the runtime sources to {}", root.display())
            });
        }
        if is_complete(root) {
            return Ok(());
        }

        // a tree without its marker never finished or was pruned since, as a CI cache's
        // cleanup of target/ prunes it, and it moves aside rather than blocking every later
        // check
        let stale = cache.scratch("runtime-stale")?;
        match std::fs::rename(root, stale.path().join("tree")) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return Err(e).wrap_err_with(|| {
                    format!(
                        "move incomplete runtime sources aside from {}",
                        root.display()
                    )
                });
            }
        }
        at(Step::MovedAside);
    }

    if is_complete(root) {
        return Ok(());
    }
    Err(eyre!(
        "could not write the runtime sources to {}: another process kept replacing them",
        root.display()
    ))
}

/// Writes every embedded file under `dir`
pub fn write_into(dir: &Path) -> Result<Tree> {
    write_files(dir, |_| true)
}

/// Writes the embedded files `keep` picks under `dir`
fn write_files(dir: &Path, keep: impl Fn(&str) -> bool) -> Result<Tree> {
    embedded().map_err(|e| eyre!(e))?;
    for (rel, contents) in FILES.iter().filter(|(rel, _)| keep(rel)) {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().expect("a file has a parent"))
            .wrap_err_with(|| format!("create {}", path.display()))?;
        std::fs::write(&path, contents).wrap_err_with(|| format!("write {}", path.display()))?;
    }

    Ok(Tree {
        root: dir.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::Duration;

    use super::{
        FILES, Step, bundled, hash, install, is_complete, shared, shared_file, write_files,
    };
    use crate::cache::Cache;

    fn cache(dir: &Path) -> Cache {
        Cache {
            root: dir.to_path_buf(),
            _in_use: None,
        }
    }

    /// A tree with the host sources but no marker, as a CI cache's cleanup leaves it
    fn prune(root: &Path) {
        std::fs::create_dir_all(root.join("host")).expect("a pruned tree");
        std::fs::write(root.join("host/leftover"), "").expect("a leftover file");
    }

    /// Publishes a complete tree at `root` the way a binary from before the runtime lock
    /// does, with a file that marks it as that binary's tree
    fn publish_unlocked(cache: &Cache, root: &Path) {
        let tmp = cache.scratch("unlocked").expect("a scratch directory");
        write_files(tmp.path(), shared_file).expect("the tree");
        std::fs::write(tmp.path().join("unlocked"), "").expect("the sentinel");
        std::fs::write(tmp.path().join(".complete"), hash()).expect("the marker");
        std::fs::rename(tmp.path(), root).expect("publish");
    }

    fn scratch_entries(cache: &Cache) -> Vec<PathBuf> {
        std::fs::read_dir(cache.root.join("tmp"))
            .map(|d| d.map(|e| e.expect("an entry").path()).collect())
            .unwrap_or_default()
    }

    #[test]
    fn a_tree_published_after_the_pruned_one_moves_aside_is_kept() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let cache = cache(dir.path());
        let root = cache.runtime_dir(hash());
        prune(&root);

        let mut steps = Vec::new();
        install(&cache, &root, hash(), shared_file, |step| {
            steps.push(step);
            if step == Step::MovedAside {
                publish_unlocked(&cache, &root);
            }
        })
        .expect("install accepts the published tree");

        assert_eq!(steps, [Step::Staged, Step::MovedAside]);
        assert!(is_complete(&root));
        assert!(
            root.join("unlocked").is_file(),
            "the published tree was replaced"
        );
        assert!(root.join("host/Cargo.toml").is_file());
        assert_eq!(scratch_entries(&cache), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_tree_published_while_staging_is_never_moved_aside() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let cache = cache(dir.path());
        let root = cache.runtime_dir(hash());
        prune(&root);

        let mut steps = Vec::new();
        install(&cache, &root, hash(), shared_file, |step| {
            steps.push(step);
            if step == Step::Staged {
                std::fs::remove_dir_all(&root).expect("the pruned tree");
                publish_unlocked(&cache, &root);
            }
        })
        .expect("install accepts the published tree");

        assert_eq!(steps, [Step::Staged]);
        assert!(
            root.join("unlocked").is_file(),
            "the published tree moved aside"
        );
        assert_eq!(scratch_entries(&cache), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_pruned_tree_is_replaced() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let cache = cache(dir.path());
        let root = cache.runtime_dir(hash());
        prune(&root);

        let tree = shared(&cache).expect("the shared tree");
        assert_eq!(tree.root, root);
        assert!(is_complete(&root));
        assert!(root.join("host/Cargo.toml").is_file());
        assert!(!root.join("host/leftover").exists());
        assert_eq!(scratch_entries(&cache), Vec::<PathBuf>::new());
    }

    #[test]
    fn threads_repairing_one_cache_and_two_caches_all_succeed() {
        let one = tempfile::tempdir().expect("a temporary directory");
        let two = tempfile::tempdir().expect("a temporary directory");
        let caches = [cache(one.path()), cache(two.path())];
        for cache in &caches {
            prune(&cache.runtime_dir(hash()));
        }

        let barrier = std::sync::Barrier::new(8);
        std::thread::scope(|s| {
            for i in 0..8 {
                let cache = &caches[i % 2];
                let barrier = &barrier;
                s.spawn(move || {
                    barrier.wait();
                    let tree = shared(cache).expect("the shared tree");
                    assert!(tree.host_dir().join("Cargo.toml").is_file());
                });
            }
        });
        for cache in &caches {
            let root = cache.runtime_dir(hash());
            assert!(is_complete(&root));
            assert!(!root.join("host/leftover").exists());
        }
    }

    #[test]
    fn the_runtime_lock_excludes_threads_of_one_process_per_cache() {
        let one = tempfile::tempdir().expect("a temporary directory");
        let two = tempfile::tempdir().expect("a temporary directory");
        let held = cache(one.path()).runtime_lock(hash()).expect("the lock");

        let (other_tx, other_rx) = mpsc::channel();
        let (same_tx, same_rx) = mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(|| {
                let _lock = cache(two.path()).runtime_lock(hash()).expect("the lock");
                other_tx.send(()).expect("send");
            });
            s.spawn(|| {
                let _lock = cache(one.path()).runtime_lock(hash()).expect("the lock");
                same_tx.send(()).expect("send");
            });

            other_rx
                .recv_timeout(Duration::from_secs(10))
                .expect("an independent cache's lock never waits");
            assert!(
                same_rx.recv_timeout(Duration::from_millis(300)).is_err(),
                "a second open of a held lock went through"
            );
            drop(held);
            same_rx
                .recv_timeout(Duration::from_secs(10))
                .expect("the lock is taken once released");
        });
    }

    /// build.rs names the runtime as hashing the embedded files here would
    #[test]
    fn the_build_time_hash_is_the_files_hash() {
        let full =
            crate::cache::hash_parts(FILES.iter().flat_map(|(p, c)| [p.as_bytes(), c.as_bytes()]));
        assert_eq!(hash(), &full[..16]);
    }

    /// A check that runs no rustc build writes the bundled modules alone
    #[test]
    fn the_bundled_tree_holds_only_the_generator_modules() {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache {
            root: dir.path().to_path_buf(),
            _in_use: None,
        };
        let b = bundled(&cache).unwrap();
        assert!(b.modules_dir().join("Bags.tla").is_file());
        assert!(!b.root.join("host").exists());
        assert!(!cache.runtime_dir(hash()).exists());
        let s = shared(&cache).unwrap();
        assert!(s.host_dir().join("Cargo.toml").is_file());
        assert!(!s.root.join("kernels").exists());
    }
}

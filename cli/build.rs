//! Embeds the sources `warpspec check` builds each generated model against: the host driver
//! crate, the interned-value arena it depends on, the shared model files it includes, the
//! kernel crate for GPU runs and the generator's bundled modules. Walking the directories, not listing files, keeps a new
//! file under host/src or kernels/src embedded without touching this script

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

fn main() {
    let manifest = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"),
    );
    let root = manifest
        .parent()
        .expect("cli/ sits in the repository root")
        .to_path_buf();

    let mut files = Vec::new();
    for f in [
        "host/Cargo.toml",
        "host/Cargo.lock",
        "kernels/Cargo.toml",
        "kernels/Cargo.lock",
        "kernels/rust-toolchain.toml",
        "intern/Cargo.toml",
        // intern/Cargo.toml declares this bench target, so cargo wants the file to exist
        "intern/benches/intern.rs",
    ] {
        files.push(PathBuf::from(f));
    }
    // the hand-written models and the compact set host/ and kernels/ include by path, but
    // not model/gen/, which only the non-sweep host build lists
    files.extend(walk(&root, "model", false, "rs"));
    files.extend(walk(&root, "host/src", true, "rs"));
    files.extend(walk(&root, "intern/src", true, "rs"));
    files.extend(walk(&root, "kernels/src", true, "rs"));
    files.extend(walk(&root, "gen/modules", false, "tla"));
    files.sort();
    files.dedup();

    let mut out = String::from(
        "/// Files under the repository root, as `(relative path, contents)`\npub const FILES: &[(&str, &str)] = &[\n",
    );
    // the runtime's hash, over each path and its contents length-prefixed as
    // `cache::hash_parts` hashes, so a check need not hash half a megabyte of sources to name it
    let mut hash = Sha256::new();
    for rel in &files {
        let abs = root.join(rel);
        assert!(abs.is_file(), "missing runtime source {}", abs.display());
        println!("cargo:rerun-if-changed={}", abs.display());
        let rel_str = rel.to_str().expect("utf-8 path").replace('\\', "/");
        let contents = std::fs::read(&abs).expect("read a runtime source");
        for part in [rel_str.as_bytes(), contents.as_slice()] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        writeln!(
            out,
            "    ({:?}, include_str!({:?})),",
            rel.to_str().expect("utf-8 path").replace('\\', "/"),
            abs.to_str().expect("utf-8 path")
        )
        .expect("write to a String");
    }
    out.push_str("];\n");
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    writeln!(
        out,
        "/// The first 16 hex digits of the SHA-256 over every file's path and contents\npub const HASH: &str = {:?};",
        &digest[..16]
    )
    .expect("write to a String");
    for dir in [
        "model",
        "host/src",
        "intern/src",
        "kernels/src",
        "gen/modules",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(dir).display());
    }

    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out_dir.join("runtime_files.rs"), out).expect("write runtime_files.rs");
    code_build(&root, &out_dir);
}

/// Names the build of everything that decides what a cached `.wscode` file's code means:
/// the Cranelift backend and the IR it compiles, the arena whose seeded handles the code names
/// as constants, the zero-rustc JIT's glue and the model ABI it fills, every dependency's version, and the compiler, target and profile, so a file
/// another build wrote is never loaded. Hashed here so a check never hashes `warpspec` itself
fn code_build(root: &Path, out_dir: &Path) {
    let mut files = vec![
        PathBuf::from("Cargo.lock"),
        PathBuf::from("cranelift/Cargo.toml"),
        PathBuf::from("lir/Cargo.toml"),
        PathBuf::from("intern/Cargo.toml"),
        PathBuf::from("cli/src/zero_rustc.rs"),
        PathBuf::from("host/src/model_abi.rs"),
        PathBuf::from("host/src/rt.rs"),
    ];
    files.extend(walk(root, "cranelift/src", true, "rs"));
    files.extend(walk(root, "lir/src", true, "rs"));
    files.extend(walk(root, "intern/src", true, "rs"));
    files.extend(walk(root, "cli/src/zero_rustc", true, "rs"));
    files.sort();
    files.dedup();
    let mut hash = Sha256::new();
    for rel in &files {
        let abs = root.join(rel);
        println!("cargo:rerun-if-changed={}", abs.display());
        let contents =
            std::fs::read(&abs).unwrap_or_else(|e| panic!("read {}: {e}", abs.display()));
        let rel = rel.to_str().expect("utf-8 path").replace('\\', "/");
        for part in [rel.as_bytes(), contents.as_slice()] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    for dir in [
        "cranelift/src",
        "lir/src",
        "intern/src",
        "cli/src/zero_rustc",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(dir).display());
    }
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let version = std::process::Command::new(rustc)
        .arg("-vV")
        .output()
        .map(|o| o.stdout)
        .unwrap_or_default();
    for part in [
        version.as_slice(),
        std::env::var("TARGET").unwrap_or_default().as_bytes(),
        std::env::var("PROFILE").unwrap_or_default().as_bytes(),
        std::env::var("CARGO_PKG_VERSION")
            .unwrap_or_default()
            .as_bytes(),
    ] {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(
        out_dir.join("code_build.rs"),
        format!(
            "/// The first 16 hex digits of the SHA-256 naming this build's compiled code\npub const CODE_BUILD: &str = {:?};\n",
            &digest[..16]
        ),
    )
    .expect("write code_build.rs");
}

/// Paths relative to `root` of the files with extension `ext` under `root/dir`
fn walk(root: &Path, dir: &str, recurse: bool, ext: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.join(dir)];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("read {}: {e}", d.display())) {
            let path = entry.expect("directory entry").path();
            if path.is_dir() {
                if recurse {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == ext) {
                found.push(path.strip_prefix(root).expect("under root").to_path_buf());
            }
        }
    }
    found
}

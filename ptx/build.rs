//! Hashes the sources that decide what PTX a model gets, this crate's and warpspec-lir's, into
//! `$OUT_DIR/sources.txt`, so a cache of emitted PTX keyed by it never serves the output of
//! another version of the emitter

use std::path::{Path, PathBuf};

/// FNV-1a over `bytes`, from `h`
fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(p);
        }
    }
}

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let root = manifest.parent().unwrap_or(&manifest);
    // in the repository warpspec-lir's sources sit beside this crate; a packaged crate gets
    // the warpspec-lir its exact version pin names, so the version stands in for them
    let lir = root.join("lir/src");
    let in_repository = root.join("lir/Cargo.toml").is_file() && lir.is_dir();
    let mut paths = Vec::new();
    let mut dirs = vec![manifest.join("src")];
    if in_repository {
        dirs.push(lir);
    }
    for dir in dirs {
        println!("cargo:rerun-if-changed={}", dir.display());
        files(&dir, &mut paths);
    }
    paths.sort();
    // two FNV streams from different offsets make a 128-bit identity
    let (mut a, mut b) = (0xcbf2_9ce4_8422_2325u64, 0x8422_2325_cbf2_9ce4u64);
    for p in &paths {
        let rel = p
            .strip_prefix(root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = std::fs::read(p).expect("read a source file");
        for part in [rel.as_bytes(), &(bytes.len() as u64).to_le_bytes(), &bytes] {
            a = fnv(a, part);
            b = fnv(b, part);
        }
        println!("cargo:rerun-if-changed={}", p.display());
    }
    if !in_repository {
        let pin = format!(
            "warpspec-lir ={}",
            std::env::var("CARGO_PKG_VERSION").expect("set by cargo")
        );
        a = fnv(a, pin.as_bytes());
        b = fnv(b, pin.as_bytes());
    }
    // a file, not rustc-env, which rustdoc's doctest builds do not get
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("set by cargo"));
    std::fs::write(out.join("sources.txt"), format!("{a:016x}{b:016x}"))
        .expect("write sources.txt");
}

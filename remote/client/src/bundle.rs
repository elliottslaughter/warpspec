//! Builds a `CheckRequest` from a spec on disk: the root module, its config and every local
//! module it reaches through `EXTENDS` and `INSTANCE`
//!
//! A module the spec names is bundled when `<dir>/<Name>.tla` exists, where `<dir>` is the root
//! module's directory; any other name is left for the server, which has the standard modules
//! and CommunityModules. Module names are identifiers, so a name can't walk out of `<dir>`, and
//! a file found there is refused when it resolves outside `<dir>` through a symlink, so a
//! downloaded spec can't make the bundler upload a file from elsewhere on the machine

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use eyre::{Result, WrapErr};

use crate::protocol::{
    CheckOptions, CheckRequest, FileName, MAX_BODY_BYTES, MAX_FILES, ModuleName, ProtocolError,
};

/// Why a spec could not be bundled
#[derive(Debug, thiserror::Error)]
pub enum BundleError {
    #[error("{0} is not a .tla file")]
    NotTla(PathBuf),
    #[error("{path} resolves to {resolved}, outside the spec directory {root}")]
    OutsideRoot {
        path: PathBuf,
        resolved: PathBuf,
        root: PathBuf,
    },
    #[error("{0} is not a regular file")]
    NotAFile(PathBuf),
    #[error("{path} is {len} bytes; at most {max} are allowed per file")]
    FileTooLarge { path: PathBuf, len: u64, max: u64 },
    #[error("the bundle is {total} bytes; at most {max} are allowed")]
    BundleTooLarge { total: u64, max: u64 },
    #[error("the bundle needs more than {MAX_FILES} files")]
    TooManyFiles,
    #[error("{0} is not UTF-8")]
    NotUtf8(PathBuf),
    #[error("{0} has no config; pass one or create it")]
    NoCfg(PathBuf),
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
}

/// Size bounds the bundler enforces before the request is built
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BundleLimits {
    /// The most bytes one file may have
    pub max_file_bytes: u64,
    /// The most bytes all files together may have
    pub max_total_bytes: u64,
}

impl Default for BundleLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: 256 * 1024,
            max_total_bytes: MAX_BODY_BYTES as u64,
        }
    }
}

/// Bundles `spec` (a `.tla` file), its config (`cfg`, or `<spec stem>.cfg` beside it) and the
/// local modules it reaches, with the default limits
pub fn bundle(spec: &Path, cfg: Option<&Path>, options: CheckOptions) -> Result<CheckRequest> {
    bundle_with_limits(spec, cfg, options, BundleLimits::default())
}

/// `bundle` with explicit size limits
pub fn bundle_with_limits(
    spec: &Path,
    cfg: Option<&Path>,
    options: CheckOptions,
    limits: BundleLimits,
) -> Result<CheckRequest> {
    if spec.extension().and_then(|e| e.to_str()) != Some("tla") {
        return Err(BundleError::NotTla(spec.to_owned()).into());
    }
    let stem = spec
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let root_module = ModuleName::parse(stem)?;
    let dir = match spec.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_owned(),
        _ => PathBuf::from("."),
    };
    let root = fs::canonicalize(&dir)
        .wrap_err_with(|| format!("reading spec directory {}", dir.display()))?;

    let mut files = BTreeMap::new();
    let mut total = 0u64;

    // the config, given or found beside the spec, where it must stay inside the directory
    let (cfg_path, cfg_inside) = match cfg {
        Some(c) => (c.to_owned(), false),
        None => (dir.join(format!("{root_module}.cfg")), true),
    };
    if cfg.is_none() && fs::symlink_metadata(&cfg_path).is_err() {
        return Err(BundleError::NoCfg(spec.to_owned()).into());
    }
    let cfg_name = FileName::parse(
        cfg_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default(),
    )?;
    let cfg_text = read_bounded(
        &cfg_path,
        cfg_inside.then_some(root.as_path()),
        &limits,
        &mut total,
    )?;
    files.insert(cfg_name.clone(), cfg_text);

    // the modules, breadth first from the root
    let mut queue = vec![root_module.clone()];
    let mut seen = BTreeSet::from([root_module.clone()]);
    while let Some(module) = queue.pop() {
        let path = dir.join(format!("{module}.tla"));
        let is_root = module == root_module;
        if !is_root && fs::symlink_metadata(&path).is_err() {
            // not local: a standard module or one the server provides
            continue;
        }
        if files.len() >= MAX_FILES {
            return Err(BundleError::TooManyFiles.into());
        }
        let text = read_bounded(&path, Some(root.as_path()), &limits, &mut total)?;
        for m in module_refs(&text) {
            if seen.insert(m.clone()) {
                queue.push(m);
            }
        }
        files.insert(FileName::tla(module), text);
    }

    Ok(CheckRequest::new(root_module, cfg_name, files, options)?)
}

/// Reads `path` as UTF-8 within the size limits, first checking that it resolves inside `root`
/// when one is given
fn read_bounded(
    path: &Path,
    root: Option<&Path>,
    limits: &BundleLimits,
    total: &mut u64,
) -> Result<String> {
    let resolved =
        fs::canonicalize(path).wrap_err_with(|| format!("reading {}", path.display()))?;
    if let Some(root) = root
        && resolved.parent() != Some(root)
    {
        return Err(BundleError::OutsideRoot {
            path: path.to_owned(),
            resolved,
            root: root.to_owned(),
        }
        .into());
    }
    let meta = fs::metadata(&resolved).wrap_err_with(|| format!("reading {}", path.display()))?;
    if !meta.is_file() {
        return Err(BundleError::NotAFile(path.to_owned()).into());
    }
    if meta.len() > limits.max_file_bytes {
        return Err(BundleError::FileTooLarge {
            path: path.to_owned(),
            len: meta.len(),
            max: limits.max_file_bytes,
        }
        .into());
    }
    // read at most one byte past the limit, in case the file grew after the metadata call
    let mut buf = Vec::new();
    fs::File::open(&resolved)
        .and_then(|f| f.take(limits.max_file_bytes + 1).read_to_end(&mut buf))
        .wrap_err_with(|| format!("reading {}", path.display()))?;
    let len = buf.len() as u64;
    if len > limits.max_file_bytes {
        return Err(BundleError::FileTooLarge {
            path: path.to_owned(),
            len,
            max: limits.max_file_bytes,
        }
        .into());
    }
    *total += len;
    if *total > limits.max_total_bytes {
        return Err(BundleError::BundleTooLarge {
            total: *total,
            max: limits.max_total_bytes,
        }
        .into());
    }
    String::from_utf8(buf).map_err(|_| BundleError::NotUtf8(path.to_owned()).into())
}

#[derive(Debug, PartialEq, Eq)]
enum Tok<'a> {
    Ident(&'a str),
    Comma,
    Other,
}

/// The tokens of `src` that matter for module references, skipping comments and strings
fn tokens(src: &str) -> Vec<Tok<'_>> {
    let b = src.as_bytes();
    let at = |i: usize, w: &[u8]| b[i..].starts_with(w);
    let (mut out, mut i, mut depth) = (Vec::new(), 0, 0usize);
    while i < b.len() {
        if depth > 0 {
            if at(i, b"*)") {
                depth -= 1;
                i += 2;
            } else if at(i, b"(*") {
                depth += 1;
                i += 2;
            } else {
                i += 1;
            }
        } else if at(i, b"(*") {
            depth = 1;
            i += 2;
        } else if at(i, b"\\*") {
            i = b[i..]
                .iter()
                .position(|&c| c == b'\n')
                .map_or(b.len(), |n| i + n);
        } else if b[i] == b'"' {
            i += 1;
            while i < b.len() && b[i] != b'"' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i += 1;
            out.push(Tok::Other);
        } else if b[i].is_ascii_alphanumeric() || b[i] == b'_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(&src[start..i]));
        } else if b[i] == b',' {
            out.push(Tok::Comma);
            i += 1;
        } else if b[i].is_ascii_whitespace() {
            i += 1;
        } else {
            out.push(Tok::Other);
            // step over a whole UTF-8 character so slices stay on boundaries
            i += src[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

/// The module names `src` refers to through `EXTENDS A, B` and `INSTANCE C`
pub fn module_refs(src: &str) -> Vec<ModuleName> {
    let toks = tokens(src);
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        match toks[i] {
            Tok::Ident("EXTENDS") => {
                i += 1;
                while let Some(Tok::Ident(name)) = toks.get(i) {
                    out.extend(ModuleName::parse(name).ok());
                    i += 1;
                    if toks.get(i) != Some(&Tok::Comma) {
                        break;
                    }
                    i += 1;
                }
            }
            Tok::Ident("INSTANCE") => {
                if let Some(Tok::Ident(name)) = toks.get(i + 1) {
                    out.extend(ModuleName::parse(name).ok());
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(src: &str) -> Vec<String> {
        module_refs(src)
            .into_iter()
            .map(|m| m.to_string())
            .collect()
    }

    #[test]
    fn refs_skip_comments_and_strings() {
        let src = r#"---- MODULE A ----
EXTENDS Naturals, (* EXTENDS Fake *) Helper , TLC \* EXTENDS AlsoFake
Msg == "INSTANCE Nope"
Inner == INSTANCE Inner2 WITH x <- 1
(* nested (* INSTANCE Deep *) still comment *)
===="#;
        assert_eq!(names(src), ["Naturals", "Helper", "TLC", "Inner2"]);
    }
}

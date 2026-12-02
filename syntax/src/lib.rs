//! A TLA+ front end in Rust, with no Java at run time: a port of SANY, the parser and
//! semantic analyzer of the TLA+ tools
//!
//! [`parse`] turns one module's text into its [`ast::Module`], or returns the first lexical or
//! syntax error. [`check_file`] loads a root module and every module it extends or
//! instantiates, resolves names, checks arities and levels as SANY does, and returns a
//! [`Checked`] spec or the errors SANY would report. [`Checked::dump`] renders the root
//! module's semantic graph in the normalized form the SANY parity harness
//! (`cargo xtask verify sany-parity`) compares against SANY's XML exporter

pub mod ast;
mod diag;
mod dump;
mod lexer;
mod ops;
mod parser;
mod sema;

use std::path::{Path, PathBuf};

pub use diag::{Diagnostic, Phase, Range};

/// Parses the text of one module (and any modules nested in it) into a syntax tree
///
/// `module` names the module in the returned error, usually the file's stem. Text before the
/// module header and after the closing `====` is ignored, as SANY ignores it
pub fn parse(module: &str, src: &str) -> Result<ast::Module, Diagnostic> {
    parser::parse(src)
        .map_err(|err| Diagnostic::new(err.phase, module.to_owned(), err.range, err.message))
}

/// Where modules named by EXTENDS and INSTANCE are looked up, after the root module's own
/// directory and before the standard modules built into this crate
#[derive(Clone, Debug, Default)]
pub struct Library {
    dirs: Vec<PathBuf>,
}

impl Library {
    /// A search path of these directories, tried in order
    pub fn new(dirs: Vec<PathBuf>) -> Self {
        Self { dirs }
    }

    /// The directories, in search order
    pub fn dirs(&self) -> &[PathBuf] {
        &self.dirs
    }
}

/// The result of checking one root module
#[derive(Debug)]
pub struct Checked {
    root: String,
    diagnostics: Vec<Diagnostic>,
    warnings: Vec<Diagnostic>,
    dump: Option<Vec<String>>,
}

impl Checked {
    /// The root module's name: the file's stem
    pub fn root(&self) -> &str {
        &self.root
    }

    /// Whether SANY would accept the spec: no lexical, syntax, semantic or level errors
    pub fn accepted(&self) -> bool {
        self.diagnostics.is_empty()
    }

    /// The errors, in the order they were found
    pub fn errors(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// The warnings, which do not make SANY reject a spec
    pub fn warnings(&self) -> &[Diagnostic] {
        &self.warnings
    }

    /// The root module's semantic graph as sorted entry lines (see the `dump` module for the
    /// format), or `None` when the spec was rejected
    pub fn dump(&self) -> Option<&[String]> {
        self.dump.as_deref()
    }
}

/// Parses and checks the module in `path` and every module it extends or instantiates
pub fn check_file(path: &Path, library: &Library) -> Checked {
    sema::check(path, library)
}

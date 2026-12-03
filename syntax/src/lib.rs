//! A TLA+ front end in Rust, with no Java at run time: a port of SANY, the parser and
//! semantic analyzer of the TLA+ tools
//!
//! [`parse`] turns one module's text into its [`ast::Module`], or returns the first lexical or
//! syntax error. [`check_file`] loads a root module and every module it extends or
//! instantiates, resolves names, checks arities and levels as SANY does, and returns a
//! [`Checked`] spec or the errors SANY would report. [`Checked::dump`] renders the root
//! module's semantic graph in the normalized form the SANY parity harness
//! (`cargo xtask verify sany-parity`) compares against SANY's XML exporter
//!
//! For a model checker, [`Checked::spec`] reads an accepted spec's resolved modules,
//! definitions, instances and levels ([`resolved`]), [`Checked::sources`] gives the parsed
//! files it loaded, [`lower`] turns a parsed module into the desugared expression tree the
//! generator evaluates, and [`cfg`](mod@cfg) parses TLC's model configs

pub mod ast;
pub mod cfg;
mod diag;
mod dump;
mod lexer;
pub mod lower;
mod ops;
mod parser;
pub mod resolved;
mod sema;

use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub use diag::{Diagnostic, Phase, Range};
pub use sema::load::SourceFile;

/// Parses the text of one module (and any modules nested in it) into a syntax tree
///
/// `module` names the module in the returned error, usually the file's stem. Text before the
/// module header and after the closing `====` is ignored, as SANY ignores it
pub fn parse(module: &str, src: &str) -> Result<ast::Module, Diagnostic> {
    parser::parse(src)
        .map_err(|err| Diagnostic::new(err.phase, module.to_owned(), err.range, err.message))
}

/// Where modules named by EXTENDS and INSTANCE are looked up: the root module's own
/// directory, then the library's directories in order, then its in-memory modules, then the
/// standard modules built into this crate
#[derive(Clone, Debug, Default)]
pub struct Library {
    dirs: Vec<PathBuf>,
    modules: Vec<(String, Cow<'static, str>)>,
}

impl Library {
    /// A search path of these directories, tried in order
    pub fn new(dirs: Vec<PathBuf>) -> Self {
        Self {
            dirs,
            modules: Vec::new(),
        }
    }

    /// This library with the module `name` whose text is `source`, found when no directory
    /// holds `name.tla`, ahead of a standard module of the same name; a module added twice
    /// keeps its first text
    pub fn with_module(
        mut self,
        name: impl Into<String>,
        source: impl Into<Cow<'static, str>>,
    ) -> Self {
        self.modules.push((name.into(), source.into()));
        self
    }

    /// The directories, in search order
    pub fn dirs(&self) -> &[PathBuf] {
        &self.dirs
    }

    /// The in-memory modules' names and texts, in the order added
    pub fn modules(&self) -> impl Iterator<Item = (&str, &str)> {
        self.modules
            .iter()
            .map(|(name, src)| (name.as_str(), src.as_ref()))
    }
}

/// The result of checking one root module
#[derive(Debug)]
pub struct Checked {
    root: String,
    diagnostics: Vec<Diagnostic>,
    warnings: Vec<Diagnostic>,
    dump: Option<Vec<String>>,
    sources: Vec<SourceFile>,
    /// The semantic graph and each file's module node in analysis order, when accepted
    resolved: Option<(sema::graph::Graph, Vec<sema::graph::NodeId>)>,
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

    /// The resolved spec, or `None` when it was rejected
    pub fn spec(&self) -> Option<resolved::Spec<'_>> {
        self.resolved
            .as_ref()
            .map(|(graph, modules)| resolved::Spec::new(graph, modules))
    }

    /// The parsed files the spec loaded, in the order SANY analyzes them (dependencies first,
    /// the root file last); empty when loading failed
    pub fn sources(&self) -> &[SourceFile] {
        &self.sources
    }
}

/// Parses and checks the module in `path` and every module it extends or instantiates
pub fn check_file(path: &Path, library: &Library) -> Checked {
    sema::check(path, library)
}

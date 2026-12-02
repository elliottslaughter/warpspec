//! A TLA+ front end in Rust, with no Java at run time: a lexer and parser ported from SANY's
//! JavaCC grammar that accept and reject exactly what SANY's parser does
//!
//! [`parse`] turns one module's text into its [`ast::Module`], or returns the first lexical or
//! syntax error. Module loading, name resolution and level checking come in a later layer

pub mod ast;
mod diag;
mod lexer;
mod ops;
mod parser;

pub use diag::{Diagnostic, Phase, Range};

/// Parses the text of one module (and any modules nested in it) into a syntax tree
///
/// `module` names the module in the returned error, usually the file's stem. Text before the
/// module header and after the closing `====` is ignored, as SANY ignores it
pub fn parse(module: &str, src: &str) -> Result<ast::Module, Diagnostic> {
    parser::parse(src)
        .map_err(|err| Diagnostic::new(Phase::Parse, module.to_owned(), err.range, err.message))
}

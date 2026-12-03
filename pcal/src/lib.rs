//! `warpspec-pcal`: a PlusCal translator in Rust, a port of pcal.trans 1.12 (the translator in
//! the TLA+ tools) that needs no Java. It reads the algorithm in a `.tla` file's comment and
//! writes its TLA+ translation between the `\* BEGIN TRANSLATION` and `\* END TRANSLATION`
//! lines, with the same text pcal.trans writes

pub mod ast;
mod builtin_symbols;
mod char_reader;
pub mod checksum;
pub mod error;
pub mod expr;
mod fix_ids;
pub mod params;
mod parse;
mod symtab;
mod tlagen;
pub mod token;
mod tokenize;
mod translate;

pub use error::{ErrorKind, PcalError, PcalResult, Span};
pub use params::{FairnessOption, Params};

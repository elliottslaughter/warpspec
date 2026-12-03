//! Explodes the AST: turns `while`, labeled `if` and `either`, `call` and `return` into plain
//! statements and explicit `pc` and `stack` assignments (pcal.trans's `PcalTranslate`)

use crate::ast::Algorithm;
use crate::error::PcalResult;
use crate::params::ParseFlags;
use crate::symtab::PcalSymTab;

/// `PcalTranslate.Explode`: the exploded AST. pcal.trans also mutates parts of the AST it is
/// given, and the PlusCal checksum covers the AST after that, so `ast` is taken mutably
pub fn explode(
    _ast: &mut Algorithm,
    _st: &PcalSymTab,
    _flags: &ParseFlags,
) -> PcalResult<Algorithm> {
    todo!("port PcalTranslate.Explode")
}

//! Renames every use of a symbol to the name the symbol table chose for it (pcal.trans's
//! `PcalFixIDs`)

use crate::ast::Algorithm;
use crate::error::PcalResult;
use crate::symtab::PcalSymTab;

/// `PcalFixIDs.Fix`: rewrites `ast` in place, then re-syncs the symbol table's procedure and
/// process entries with the rewritten AST, which pcal.trans's entries share by reference
pub fn fix(_ast: &mut Algorithm, _st: &mut PcalSymTab) -> PcalResult<()> {
    todo!("port PcalFixIDs.Fix")
}

//! Generates the TLA+ translation from the exploded AST (pcal.trans's `PcalTLAGen`)

use crate::ast::Algorithm;
use crate::error::PcalResult;
use crate::params::{Params, ParseFlags};
use crate::symtab::PcalSymTab;

/// `PcalTLAGen.generate`: the translation's lines, after the lines of `report`
pub fn generate(
    _xast: &Algorithm,
    _st: &PcalSymTab,
    _report: Vec<String>,
    _params: &Params,
    _flags: &ParseFlags,
) -> PcalResult<Vec<String>> {
    todo!("port PcalTLAGen.generate")
}

//! The symbol table: every variable, label, procedure and process, and the renaming that keeps
//! their translated names apart (pcal.trans's `PcalSymTab`)

use crate::ast::{Algorithm, PVarDecl, Procedure, Process, VarDecl};
use crate::error::PcalResult;
use crate::expr::TLAExpr;

/// What a symbol names (`PcalSymTab.GLOBAL` .. `PARAMETER`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymType {
    Global = 0,
    Label = 1,
    Procedure = 2,
    Process = 3,
    ProcessVar = 4,
    ProcedureVar = 5,
    Parameter = 6,
}

/// `PcalSymTab.SymTabEntry`
#[derive(Clone, Debug)]
pub struct SymTabEntry {
    pub ty: SymType,
    /// The name as written
    pub id: String,
    /// The procedure or process it is declared in, or empty
    pub context: String,
    /// `"procedure"`, `"process"` or empty
    pub c_type: String,
    pub line: i32,
    pub col: i32,
    /// The name the translation uses
    pub use_this: String,
}

/// `PcalSymTab.ProcedureEntry`. pcal.trans's entry shares the procedure's AST, so the port
/// re-syncs these fields after the AST is rewritten in place (`PcalFixIDs`)
#[derive(Clone, Debug)]
pub struct ProcedureEntry {
    pub name: String,
    pub params: Vec<PVarDecl>,
    pub decls: Vec<PVarDecl>,
    /// The procedure's first label, if its body is not empty
    pub i_pc: Option<String>,
    pub ast: Procedure,
}

/// `PcalSymTab.ProcessEntry`, kept in sync with the AST as `ProcedureEntry` is
#[derive(Clone, Debug)]
pub struct ProcessEntry {
    pub name: String,
    pub is_eq: bool,
    pub id: TLAExpr,
    pub decls: Vec<VarDecl>,
    pub i_pc: Option<String>,
    pub ast: Process,
}

/// `PcalSymTab`
#[derive(Clone, Debug, Default)]
pub struct PcalSymTab {
    pub symtab: Vec<SymTabEntry>,
    pub procs: Vec<ProcedureEntry>,
    pub processes: Vec<ProcessEntry>,
    /// Comments listing the renamed symbols, which head the translation
    pub disambiguate_report: Vec<String>,
    pub error_report: String,
    /// The initial `pc` of a uniprocess algorithm
    pub i_pc: Option<String>,
}

impl PcalSymTab {
    /// `new PcalSymTab(ast)`
    pub fn new(_ast: &Algorithm) -> PcalResult<Self> {
        todo!("port PcalSymTab(AST)")
    }

    /// `FindProc`: the index of procedure `name` in `procs`, or `procs.len()` if none
    pub fn find_proc(&self, _name: &str) -> usize {
        todo!("port PcalSymTab.FindProc")
    }

    /// `FindProcess`: the index of process `name` in `processes`, or `processes.len()` if none
    pub fn find_process(&self, _name: &str) -> usize {
        todo!("port PcalSymTab.FindProcess")
    }

    /// `UseThis(type, id, context)`: the name the translation uses for a symbol
    pub fn use_this(&self, _ty: SymType, _id: &str, _context: &str) -> String {
        todo!("port PcalSymTab.UseThis")
    }

    /// `Disambiguate`: renames symbols whose translated names would clash
    pub fn disambiguate(&mut self) {
        todo!("port PcalSymTab.Disambiguate")
    }

    /// `CheckForDefaultInitValue`: fails if the algorithm itself uses the name
    /// `defaultInitValue`
    pub fn check_for_default_init_value(&self) -> PcalResult<()> {
        todo!("port PcalSymTab.CheckForDefaultInitValue")
    }
}

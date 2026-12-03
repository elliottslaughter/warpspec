//! Parses an algorithm into its AST, adding labels, expanding macros and checking the label
//! rules (pcal.trans's `ParseAlgorithm`)

use crate::ast::Algorithm;
use crate::char_reader::PcalCharReader;
use crate::error::PcalResult;
use crate::params::{Params, ParseFlags};
use crate::token::IntPair;

/// What parsing an algorithm gives
#[derive(Debug)]
pub struct ParseOutput {
    pub ast: Algorithm,
    pub flags: ParseFlags,
    /// Messages pcal.trans prints with `PcalDebug.reportInfo` or `reportWarning` while parsing,
    /// such as the labels `-reportLabels` added, in order
    pub messages: Vec<String>,
}

/// `ParseAlgorithm.getAlgorithm`: parses the algorithm the reader starts in, just after
/// `--algorithm` or `--fair`
pub fn get_algorithm(
    _reader: PcalCharReader,
    _fair_algorithm: bool,
    _params: &mut Params,
) -> PcalResult<ParseOutput> {
    todo!("port ParseAlgorithm.getAlgorithm")
}

/// `ParseAlgorithm.uncomment`: blanks out the comments inside the algorithm, from
/// (`alg_line`, `alg_col`) to the `*)` that closes the comment the algorithm is in
pub fn uncomment(_lines: &mut [String], _alg_line: usize, _alg_col: usize) -> PcalResult<()> {
    todo!("port ParseAlgorithm.uncomment")
}

/// `ParseAlgorithm.FindToken`: moves `cur_loc` to the next occurrence of `tok` as a whole token
/// outside comments and strings, or fails with `msg`
pub fn find_token(
    _lines: &[String],
    _cur_loc: &mut IntPair,
    _tok: &str,
    _msg: &str,
) -> PcalResult<()> {
    todo!("port ParseAlgorithm.FindToken")
}

/// `ParseAlgorithm.GotoNextNonSpace`: moves `cur_loc` to the next non-space character and
/// returns its line, or an empty string past the end
pub fn goto_next_non_space(_lines: &[String], _cur_loc: &mut IntPair) -> String {
    todo!("port ParseAlgorithm.GotoNextNonSpace")
}

/// `ParseAlgorithm.NextNonIdChar`: the index of the first character at or after `col` that
/// cannot be in an identifier
pub fn next_non_id_char(_s: &str, _col: usize) -> usize {
    todo!("port ParseAlgorithm.NextNonIdChar")
}

/// `ParseAlgorithm.ProcessOptions`: reads a `PlusCal options (...)` statement at `cur_loc` and
/// applies it with `Params::apply_file_options`
pub fn process_options(
    _lines: &[String],
    _cur_loc: &mut IntPair,
    _params: &mut Params,
) -> PcalResult<()> {
    todo!("port ParseAlgorithm.ProcessOptions")
}

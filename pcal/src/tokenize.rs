//! Splits the algorithm's text into PlusCal tokens and TLA+ expressions (pcal.trans's
//! `Tokenize`)

use crate::char_reader::PcalCharReader;
use crate::error::PcalResult;
use crate::expr::TLAExpr;

/// The tokenizer's state, which pcal.trans keeps in `Tokenize`'s statics
#[derive(Debug, Default)]
pub struct Tokenizer {
    /// The token that ended the last expression (`Tokenize.Delimiter`)
    pub delimiter: String,
    /// Its 0-based line (`Tokenize.DelimiterLine`)
    pub delimiter_line: i32,
    /// Its 0-based column (`Tokenize.DelimiterCol`)
    pub delimiter_col: i32,
}

impl Tokenizer {
    pub fn new() -> Self {
        Self::default()
    }

    /// `Tokenize.TokenizeExpr`: the TLA+ expression starting at the reader, up to the token
    /// that ends it, which `delimiter` then holds
    pub fn tokenize_expr(&mut self, _reader: &mut PcalCharReader) -> PcalResult<TLAExpr> {
        todo!("port Tokenize.TokenizeExpr")
    }

    /// `Tokenize.TokenizeDefineBlock`: the definitions of a `define` block
    pub fn tokenize_define_block(&mut self, _reader: &mut PcalCharReader) -> PcalResult<TLAExpr> {
        todo!("port Tokenize.TokenizeDefineBlock")
    }

    /// `Tokenize.GetAlgorithmToken`: the next PlusCal token
    pub fn get_algorithm_token(&mut self, _reader: &mut PcalCharReader) -> PcalResult<String> {
        todo!("port Tokenize.GetAlgorithmToken")
    }
}

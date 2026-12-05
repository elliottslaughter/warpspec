//! A lowered safety model as a file holds it: the generator writes the module it lowered the
//! model to for the CPU (`--emit-lir`, `model.lir`), and the CPU JIT loads it rather than
//! parsing the generated Rust again, which took most of a small spec's check
//!
//! The file names the IR it holds by [`format`], a hash of the source that defines the IR's
//! types, so a file another build of this crate wrote reads only when its IR is this one's, and
//! the generated Rust it was lowered from by that source's SHA-256, so a file beside another
//! model's Rust never stands in for it; a reader that gets an error lowers the Rust model instead.
//! A model whose values are interned carries its arena's seed ([`Intern`]) with the code, so
//! the JIT seeds the same handles without reading the Rust model's tables

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ir::{Const, Func, Intern, Liveness, Meta, Module};

/// The source the IR's types are defined in, which `format` hashes
const IR_SOURCE: &str = include_str!("ir.rs");

/// What names this build's IR: FNV-1a over the IR's source, as 16 hex digits
pub fn format() -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in IR_SOURCE.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The SHA-256 of the generated Rust `src`, as hex
fn source_digest(src: &str) -> String {
    Sha256::digest(src.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Serialize)]
struct Out<'a> {
    format: String,
    source: String,
    consts: &'a [Const],
    funcs: &'a [Func],
    meta: &'a Meta,
    intern: Option<&'a Intern>,
}

#[derive(Deserialize)]
struct In {
    format: String,
    source: String,
    consts: Vec<Const>,
    funcs: Vec<Func>,
    meta: Meta,
    intern: Option<Intern>,
}

/// The file's text for `module`, lowered from the generated Rust `src`, or `None` for a module
/// with a liveness pass, which the file does not hold: only safety models run on the backends
/// that read it
pub fn to_string(module: &Module, src: &str) -> Option<String> {
    // the file holds neither the liveness atoms nor the pruned states' decoders
    if module.live != Liveness::Off || module.pruned_trace.is_some() {
        return None;
    }
    let out = Out {
        format: format(),
        source: source_digest(src),
        consts: &module.consts,
        funcs: &module.funcs,
        meta: &module.meta,
        intern: module.intern.as_ref(),
    };
    serde_json::to_string(&out).ok()
}

/// The module a file's `text` holds for the generated Rust `src`, or why it cannot be read:
/// another build's IR, a lowering of other Rust, or text that is not such a file. The file
/// nests as deeply as the model's expressions, past serde_json's default limit of 128 levels
/// on a chain of 64 `|` terms, so it is read with no limit, on a stack that holds that depth:
/// the JIT reads it on the thread it compiles the model on, whose recursion is as deep
pub fn from_str(text: &str, src: &str) -> Result<Module, String> {
    let read = || -> serde_json::Result<In> {
        let mut de = serde_json::Deserializer::from_str(text);
        de.disable_recursion_limit();
        let wire = In::deserialize(&mut de)?;
        de.end()?;
        Ok(wire)
    };
    let wire = read().map_err(|e| format!("read the lowered model: {e}"))?;
    if wire.format != format() {
        return Err(format!(
            "the lowered model is of IR {}, and this build reads IR {}",
            wire.format,
            format()
        ));
    }
    if wire.source != source_digest(src) {
        return Err("the lowered model is of other generated Rust".into());
    }
    Ok(Module {
        consts: wire.consts,
        funcs: wire.funcs,
        meta: wire.meta,
        live: Liveness::Off,
        pruned_trace: None,
        intern: wire.intern,
    })
}

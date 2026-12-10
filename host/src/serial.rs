//! proto-ser-frontier: a frontier of self-contained serialized states. A model whose states
//! hold handles into an interned arena, and whose fingerprints read their values' content, may
//! give the plain CPU search a [`StateSerial`]: the search then keeps each level as records
//! (`packed::Packer::records`), each a state written out with its values, and a worker reads a
//! block's states back into its nursery, expands them there, and writes the new successors out
//! again, so the shared arena holds only what the model seeded. A search that reaches its
//! budget hands the records to the spill tier, which keeps them as records too
//! (`spill::Records`). `WARPSPEC_SER_FRONTIER=0` keeps the frontier as states of handles

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Writes a model's states out with their values and reads them back
pub trait StateSerial: Sync {
    /// Appends state `s`, its values included, to `out`
    fn encode(&self, s: &[u64], out: &mut Vec<u8>);
    /// Reads a state `encode` wrote into `s`, its values interned into this thread's nursery
    fn decode(&self, rec: &[u8], s: &mut [u64]);
}

/// The model's, set by the runner that installs it
pub static SERIAL: OnceLock<&'static dyn StateSerial> = OnceLock::new();

/// Whether the running plain search keeps a serialized frontier
static ON: AtomicBool = AtomicBool::new(false);

/// The serializer, while the plain search keeps a serialized frontier
pub(crate) fn active() -> Option<&'static dyn StateSerial> {
    if ON.load(Ordering::Relaxed) { SERIAL.get().copied() } else { None }
}

/// Turns the serialized frontier on for the search this guard lives through, when the model
/// has a serializer and `WARPSPEC_SER_FRONTIER` is not 0
pub(crate) struct On;

impl On {
    pub(crate) fn start(allowed: bool) -> On {
        let has = SERIAL.get().is_some();
        let off = std::env::var("WARPSPEC_SER_FRONTIER").is_ok_and(|v| v == "0");
        ON.store(allowed && has && !off, Ordering::Relaxed);
        path(match (has, allowed, off) {
            (false, ..) => "plain search; the model has no serializer, so its frontier holds handles",
            (_, false, _) => "plain search; a checkpointed search keeps its frontier as handles",
            (_, _, true) => "plain search; WARPSPEC_SER_FRONTIER=0 keeps its frontier as handles",
            _ => "plain search with a serialized frontier",
        });
        On
    }
}

impl Drop for On {
    fn drop(&mut self) {
        ON.store(false, Ordering::Relaxed);
    }
}

/// Under `WARPSPEC_ARENA_PATH`, a line saying how a search keeps the model's interned values
pub(crate) fn path(what: &str) {
    if std::env::var_os("WARPSPEC_ARENA_PATH").is_some_and(|v| !v.is_empty() && v != "0") {
        eprintln!("arena path: {what}");
    }
}

//! proto-ser-frontier: a frontier of self-contained serialized states. A model whose states
//! hold handles into an interned arena, and whose fingerprints read their values' content, may
//! give the plain CPU search a [`StateSerial`]: the search then keeps each level as records
//! (`packed::Packer::records`), each a state written out with its values, and a worker reads a
//! block's states back into its nursery, expands them there, and writes the new successors out
//! again, so the shared arena holds only what the model seeded. `WARPSPEC_SER_FRONTIER=0` keeps
//! the frontier as states of handles

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Writes a model's states out with their values and reads them back
pub trait StateSerial: Sync {
    /// Appends state `s`, its values included, to `out`
    fn encode(&self, s: &[u64], out: &mut Vec<u8>);
    /// Reads a state `encode` wrote into `s`, its values interned into this thread's nursery
    fn decode(&self, rec: &[u8], s: &mut [u64]);
    /// [`StateSerial::decode`] into the shared arena
    fn decode_shared(&self, rec: &[u8], s: &mut [u64]);
    /// Rewrites the nursery handles in `s` to shared ones
    fn promote(&self, s: &mut [u64]);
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
        let want = allowed && SERIAL.get().is_some() && !std::env::var("WARPSPEC_SER_FRONTIER").is_ok_and(|v| v == "0");
        ON.store(want, Ordering::Relaxed);
        On
    }

    /// The frontier stops being serialized, as the search hands it to the spill tier
    pub(crate) fn stop(&self) {
        ON.store(false, Ordering::Relaxed);
    }
}

impl Drop for On {
    fn drop(&mut self) {
        ON.store(false, Ordering::Relaxed);
    }
}

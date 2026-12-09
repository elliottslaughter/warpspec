//! proto measurement, not for upstream: what the shared arena takes in memory, read with every
//! shard locked

use std::ffi::c_void;

use crate::arena::InternArena;
use crate::value::ArenaVal;

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn malloc_usable_size(p: *mut c_void) -> usize;
}

/// What a boxed slice takes in glibc's heap: its usable size plus the chunk's size word
fn heap<T>(b: &[T]) -> u64 {
    if b.is_empty() || std::mem::size_of::<T>() == 0 {
        return 0;
    }
    #[cfg(target_os = "linux")]
    // SAFETY: a nonempty boxed slice's pointer is the start of its malloc'd block
    return unsafe { malloc_usable_size(b.as_ptr() as *mut c_void) as u64 + 8 };
    #[cfg(not(target_os = "linux"))]
    return std::mem::size_of_val(b) as u64 + 8;
}

/// The value table's memory
#[derive(Debug, Default, Clone, Copy)]
pub struct Mem {
    pub values: u64,
    /// Bytes of the allocated buckets (entries in use and the unused tail of each shard's
    /// newest bucket)
    pub bucket_bytes: u64,
    /// Bytes of the entries in use
    pub entry_bytes: u64,
    /// Heap bytes of the payloads
    pub payload_bytes: u64,
    /// Bytes of the live and retired indexes
    pub index_bytes: u64,
}

impl Mem {
    pub fn total(&self) -> u64 {
        self.bucket_bytes + self.payload_bytes + self.index_bytes
    }
}

impl InternArena {
    /// The value table's memory, every shard locked while it is read
    pub fn mem(&self) -> Mem {
        let mut payload = 0u64;
        let (len, bucket_slots, entry_size, index_slots) = self.vals.mem(|e| {
            payload += match &e.value.val {
                ArenaVal::Set(xs) | ArenaVal::Seq(xs) => heap(xs),
                ArenaVal::Record(fs) => heap(fs),
                ArenaVal::Func(kv) => heap(kv),
                _ => 0,
            }
        });
        Mem {
            values: len,
            bucket_bytes: bucket_slots * entry_size,
            entry_bytes: len * entry_size,
            payload_bytes: payload,
            index_bytes: index_slots * 8,
        }
    }
}

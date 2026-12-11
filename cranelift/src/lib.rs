//! warpspec-cranelift: a CPU backend that compiles a lowered model ([`warpspec_lir::ir::Module`])
//! to native code in-process with Cranelift, with no rustc and no C compiler
//!
//! [`CompiledModel::compile`] translates the model's three entry points, `successors`,
//! `invariants_hold` and `fingerprint`, to Cranelift IR (see `lower.rs` for how) and JIT-compiles
//! them for the host. Each is exposed as an `extern "C"` function over a state's packed words,
//! so a host can call them through plain function pointers ([`EntryPoints`]):
//!
//! - `successors(s: *const u64, sink: *mut Sink) -> u32` appends each successor that satisfies
//!   the CONSTRAINT to the [`Sink`]'s buffer and returns the successors Next generated
//! - `invariants_hold(s: *const u64) -> u32` is 0 when every invariant holds, else the code of
//!   the first that fails
//! - `fingerprint(s: *const u64) -> u64` is the state's fingerprint
//! - `invariant_failed(s: *const u64, k: u32) -> u32`, for a model without the checker's
//!   runtime, is the `invariants_hold` code of the invariant at the 1-based index `k` alone, so
//!   a host can report every invariant a state violates, as TLC's `-continue` does
//!
//! Before translation, warpspec-lir's optimizer (`warpspec_lir::opt`) folds and forwards
//! what it can and replaces each boolean the model computes from a few small bit-fields with
//! a lookup in its truth table, the factoring LLVM's known-bits reasoning does for rustc and
//! Cranelift's optimizer does not
//!
//! [`TracedModel`] compiles `traced_successors` apart, for counterexample traces only, and
//! [`LiveModel`] the liveness pass's atoms `live_state` and `live_step`, for a model whose
//! PROPERTIES need that pass.
//!
//! A model that runs TLC's `TLCGet`, `TLCSet`, `Print` or `PrintT` calls the checker's runtime
//! ([`warpspec_lir::ir::HostFn`]); it is compiled against the addresses of the runtime's
//! functions ([`Runtime`]), which it calls indirectly, and has a fourth entry point,
//! `rt_start() -> u64`, which replays what Init printed and set
//!
//! A model whose values have no packed shape calls its interned-value arena
//! ([`warpspec_lir::ir::ArenaFn`]); it is compiled against an [`Arena`] in this process,
//! seeded as the generated model seeds its own, which every compilation of the model shares
//! through [`Hosts`] so the handles in its states mean the same values to each
//!
//! [`bfs`] is a small single-threaded breadth-first search over these entry points with TLC's
//! counts, the reference the tests and the benchmark (`examples/bench.rs`) run

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use cranelift_codegen::Context;
use cranelift_codegen::control::ControlPlane;
use cranelift_codegen::ir::{AbiParam, Function, Signature, UserFuncName, types};
use cranelift_codegen::isa::{CallConv, OwnedTargetIsa, TargetIsa};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{
    DataDescription, FuncId, Linkage, Module as _, ModuleReloc, default_libcall_names,
};
use warpspec_lir::ir::{ConstVal, Func, HostFn, Int, Meta, Module, Pass, Ty};

pub mod bfs;
mod intern;
mod live;
mod lower;
mod traced;

pub use intern::Arena;
pub use live::{LiveModel, LiveStateFn, LiveStepFn};
pub use traced::TracedModel;

/// The addresses of the checker's runtime functions, in [`HostFn::ALL`]'s order, which compiled
/// code calls
#[derive(Clone, Copy, Debug)]
pub struct Runtime([usize; HostFn::ALL.len()]);

impl Runtime {
    /// A runtime of these function addresses, in [`HostFn::ALL`]'s order
    ///
    /// # Safety
    ///
    /// Each address must be that of an `extern "C"` function of the signature [`HostFn::sig`]
    /// gives for its [`HostFn`], which lives as long as any model compiled against it and may
    /// be called from any thread that runs the model; compiled code calls it with no further
    /// check
    pub unsafe fn new(addrs: [usize; HostFn::ALL.len()]) -> Self {
        Runtime(addrs)
    }

    pub(crate) fn addr(&self, f: HostFn) -> usize {
        let i = HostFn::ALL
            .iter()
            .position(|&g| g == f)
            .expect("every HostFn is in ALL");
        self.0[i]
    }
}

/// What compiled code calls outside itself: the checker's runtime and the model's arena
#[derive(Clone, Default)]
pub struct Hosts {
    /// For a model that calls the checker's runtime
    pub runtime: Option<Runtime>,
    /// For a model that calls its arena; every compilation of one model (its search, traced
    /// successors and liveness atoms) must share it
    pub arena: Option<Arc<Arena>>,
}

impl Hosts {
    /// The runtime `runtime` and a new arena for a model `m` that calls one
    pub fn new(m: &Module, runtime: Option<Runtime>) -> Hosts {
        Hosts {
            runtime,
            arena: m.intern.as_ref().map(Arena::new),
        }
    }
}

/// `rt_start() -> u64`
pub type RtStartFn = unsafe extern "C" fn() -> u64;

/// Why a model could not be compiled: the item (function or constant) and the reason
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The model function or constant the error is in, or `module` for the model as a whole
    pub item: String,
    pub reason: String,
}

impl Error {
    fn new(item: impl Into<String>, reason: impl Into<String>) -> Self {
        Error {
            item: item.into(),
            reason: reason.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.item, self.reason)
    }
}

impl std::error::Error for Error {}

/// Where `successors` puts what it produces, shared with the compiled code by layout
///
/// The compiled code appends each emitted state's `words` words at `states + len * words`,
/// calling `grow` first whenever `len == cap`; `grow` must leave `cap > len` (it may move
/// `states`). Code compiled with a [`Runtime`] also calls `grow` after each append, and reads
/// `len` again after each call, so its `grow` may take the states out and set `len` to 0. It
/// adds one to `generated` per successor Next generates, and one to `overflow` per successor
/// whose value leaves the range its encoding holds, setting `overflow_at` to `len` at the first
/// of those, so a host can place it among the states. It calls `pruned` with the code of each
/// failed check on a successor the CONSTRAINT or ACTION_CONSTRAINT pruned, which only code
/// lowered with its pruned checks reports. [`StateBuf`] is a safe owner of one
#[repr(C)]
#[derive(Debug)]
pub struct Sink {
    pub states: *mut u64,
    /// States in `states`
    pub len: u64,
    /// States `states` has room for
    pub cap: u64,
    pub generated: u64,
    pub overflow: u64,
    pub grow: unsafe extern "C" fn(*mut Sink),
    /// The states emitted before the first overflow; meaningful once `overflow` is nonzero
    pub overflow_at: u64,
    pub pruned: unsafe extern "C" fn(*mut Sink, u32),
}

/// Byte offsets of [`Sink`]'s fields, as the compiled code addresses them
pub(crate) mod sink_layout {
    pub const STATES: i32 = 0;
    pub const LEN: i32 = 8;
    pub const CAP: i32 = 16;
    pub const GENERATED: i32 = 24;
    pub const OVERFLOW: i32 = 32;
    pub const GROW: i32 = 40;
    pub const OVERFLOW_AT: i32 = 48;
    pub const PRUNED: i32 = 56;
}

const _: () = {
    assert!(std::mem::offset_of!(Sink, states) == sink_layout::STATES as usize);
    assert!(std::mem::offset_of!(Sink, len) == sink_layout::LEN as usize);
    assert!(std::mem::offset_of!(Sink, cap) == sink_layout::CAP as usize);
    assert!(std::mem::offset_of!(Sink, generated) == sink_layout::GENERATED as usize);
    assert!(std::mem::offset_of!(Sink, overflow) == sink_layout::OVERFLOW as usize);
    assert!(std::mem::offset_of!(Sink, grow) == sink_layout::GROW as usize);
    assert!(std::mem::offset_of!(Sink, overflow_at) == sink_layout::OVERFLOW_AT as usize);
    assert!(std::mem::offset_of!(Sink, pruned) == sink_layout::PRUNED as usize);
};

/// A growable buffer of states behind a [`Sink`], for one `successors` call at a time
#[repr(C)]
pub struct StateBuf {
    // first, so `grow` can reach the buffer from the sink pointer the compiled code passes
    sink: Sink,
    words: usize,
    store: Vec<u64>,
    /// Where `grow` hands what it takes out, during [`StateBuf::forward`]
    forward: Option<Forward>,
    /// The overflows `forward` has handed on
    forwarded_overflows: u64,
    /// The failed checks on pruned successors since the last clear, in order
    pruned: Vec<PrunedAt>,
}

/// A failed check on a successor the CONSTRAINT or ACTION_CONSTRAINT pruned, placed among the
/// kept states and overflows the compiled code met before it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrunedAt {
    /// The states emitted before it
    pub at: usize,
    /// The overflows met before it
    pub overflows: u64,
    /// The failure's code, as `Sink::pruned` takes it
    pub code: u32,
}

/// What [`StateBuf::forward`] hands on, in the order the compiled code met it
#[derive(Clone, Copy, Debug)]
pub enum Forwarded<'a> {
    /// A successor whose value left the range its encoding holds
    Overflow,
    /// A successor the CONSTRAINT kept
    State(&'a [u64]),
    /// A successor the CONSTRAINT or ACTION_CONSTRAINT pruned failed a check TLC still makes
    /// on it, with this code
    Pruned(u32),
}

/// A callback for each item, by a context pointer and a function of it
#[derive(Clone, Copy)]
struct Forward {
    ctx: *mut std::ffi::c_void,
    each: unsafe fn(*mut std::ffi::c_void, Forwarded<'_>),
}

impl StateBuf {
    /// An empty buffer of `words`-word states
    pub fn new(words: usize) -> Self {
        assert!(words > 0, "a state has at least one word");
        let mut store = Vec::with_capacity(words * 64);
        StateBuf {
            sink: Sink {
                states: store.as_mut_ptr(),
                len: 0,
                cap: (store.capacity() / words) as u64,
                generated: 0,
                overflow: 0,
                grow: grow_state_buf,
                overflow_at: 0,
                pruned: pruned_state_buf,
            },
            words,
            store,
            forward: None,
            forwarded_overflows: 0,
            pruned: Vec::new(),
        }
    }

    /// Empties the buffer and its counts
    pub fn clear(&mut self) {
        self.store.clear();
        self.sync();
        self.sink.generated = 0;
        self.sink.overflow = 0;
        self.sink.overflow_at = 0;
        self.pruned.clear();
    }

    /// Points the sink at the store as it is now
    fn sync(&mut self) {
        self.sink.states = self.store.as_mut_ptr();
        self.sink.len = (self.store.len() / self.words) as u64;
        self.sink.cap = (self.store.capacity() / self.words) as u64;
    }

    /// The sink for compiled code; [`StateBuf::finish`] must follow the call before the buffer
    /// is read
    pub fn sink(&mut self) -> *mut Sink {
        self.sync();
        // derived from the whole buffer, not the field, so grow_state_buf may reach the rest
        // of the StateBuf through it; the sink is the first field of the repr(C) struct
        std::ptr::from_mut(self).cast::<Sink>()
    }

    /// Takes in what compiled code appended through [`StateBuf::sink`]
    ///
    /// # Safety
    /// Only the compiled code, following the [`Sink`] contract, may have written the sink since
    /// [`StateBuf::sink`]
    pub unsafe fn finish(&mut self) {
        debug_assert!(self.sink.len <= self.sink.cap);
        // the compiled code wrote `len` whole states below `cap`
        unsafe { self.store.set_len(self.sink.len as usize * self.words) };
    }

    /// Runs `run` on an empty buffer's sink, handing `each` every state the compiled code
    /// appends and every overflow it meets, in order, as soon as a model compiled with a
    /// [`Runtime`] has appended the state after it, and the rest once `run` returns; the
    /// buffer holds no states afterwards, and its counts are the call's
    ///
    /// # Safety
    /// `run` may only call compiled code on the sink, which keeps the [`Sink`] contract
    pub unsafe fn forward<F: FnMut(Forwarded<'_>)>(
        &mut self,
        each: &mut F,
        run: impl FnOnce(*mut Sink),
    ) {
        /// # Safety
        /// `ctx` is the `F` `forward` borrowed
        unsafe fn call<F: FnMut(Forwarded<'_>)>(ctx: *mut std::ffi::c_void, x: Forwarded<'_>) {
            // SAFETY: the caller's contract
            unsafe { (*ctx.cast::<F>())(x) }
        }
        self.clear();
        self.forwarded_overflows = 0;
        self.forward = Some(Forward {
            ctx: std::ptr::from_mut(each).cast(),
            each: call::<F>,
        });
        run(self.sink());
        self.forward = None;
        // SAFETY: the caller's contract
        unsafe { self.finish() };
        // code compiled without a runtime hands nothing on during the call, so its first
        // overflow goes where it met it among the states
        let pending = self.sink.overflow - self.forwarded_overflows;
        let at = match pending {
            0 => usize::MAX,
            _ => (self.sink.overflow_at as usize).min(self.len()),
        };
        for (i, s) in self.store.chunks_exact(self.words).enumerate() {
            if i == at {
                (0..pending).for_each(|_| each(Forwarded::Overflow));
            }
            each(Forwarded::State(s));
        }
        if at == self.len() {
            (0..pending).for_each(|_| each(Forwarded::Overflow));
        }
        self.forwarded_overflows = self.sink.overflow;
        self.store.clear();
    }

    /// Appends one state, as a Rust sink does
    pub fn push(&mut self, s: &[u64]) {
        debug_assert_eq!(s.len(), self.words);
        self.store.extend_from_slice(s);
    }

    pub fn generated(&mut self) {
        self.sink.generated += 1;
    }

    pub fn overflow(&mut self) {
        if self.sink.overflow == 0 {
            self.sink.overflow_at = self.len() as u64;
        }
        self.sink.overflow += 1;
    }

    /// Successors generated since the last clear
    pub fn generated_count(&self) -> u64 {
        self.sink.generated
    }

    pub fn overflowed(&self) -> bool {
        self.sink.overflow != 0
    }

    /// Successors that overflowed since the last clear
    pub fn overflow_count(&self) -> u64 {
        self.sink.overflow
    }

    /// The failed checks on pruned successors since the last clear, in the order the compiled
    /// code met them; [`StateBuf::forward`] hands them on instead
    pub fn pruned(&self) -> &[PrunedAt] {
        &self.pruned
    }

    /// The states emitted before the first overflow, or None without one
    pub fn overflow_at(&self) -> Option<usize> {
        self.overflowed().then_some(self.sink.overflow_at as usize)
    }

    pub fn len(&self) -> usize {
        self.store.len() / self.words
    }

    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    /// The emitted states, `words` words each
    pub fn states(&self) -> std::slice::ChunksExact<'_, u64> {
        self.store.chunks_exact(self.words)
    }

    /// The emitted states' words, back to back
    pub fn words(&self) -> &[u64] {
        &self.store
    }

    /// The states' words, to rewrite in place (proto-arena-nursery promotes their handles)
    pub fn words_mut(&mut self) -> &mut [u64] {
        &mut self.store
    }

    /// Drops the states from the `i`th on and counts them as overflows met there, as if the
    /// compiled code had overflowed on each in turn (proto-arena-nursery: the successors whose
    /// values a full shared arena cannot take)
    pub fn overflow_from(&mut self, i: usize) {
        let n = self.len();
        if i >= n {
            return;
        }
        if self.sink.overflow == 0 || self.sink.overflow_at as usize > i {
            self.sink.overflow_at = i as u64;
        }
        self.sink.overflow += (n - i) as u64;
        self.store.truncate(i * self.words);
    }
}

unsafe extern "C" fn pruned_state_buf(sink: *mut Sink, code: u32) {
    // SAFETY: as in grow_state_buf
    let buf = unsafe { &mut *(sink as *mut StateBuf) };
    match buf.forward {
        Some(f) => {
            // what came before it goes first
            // SAFETY: the compiled code calls this only on the sink StateBuf::sink handed out
            unsafe { hand_on(buf, f) };
            // SAFETY: `forward` set `f` from the callback it holds borrowed for the call
            unsafe { (f.each)(f.ctx, Forwarded::Pruned(code)) };
        }
        None => buf.pruned.push(PrunedAt {
            at: buf.sink.len as usize,
            overflows: buf.sink.overflow,
            code,
        }),
    }
}

/// Hands on, through `f`, the overflows and states the compiled code met since the last time,
/// leaving the sink's buffer empty
///
/// # Safety
/// The compiled code wrote `len` whole states from the sink's `states`
unsafe fn hand_on(buf: &mut StateBuf, f: Forward) {
    let words = buf.words;
    // every state before this call was handed on, so the overflows since came before the
    // states appended since
    for _ in buf.forwarded_overflows..buf.sink.overflow {
        // SAFETY: `forward` set `f` from the callback it holds borrowed for the call
        unsafe { (f.each)(f.ctx, Forwarded::Overflow) };
    }
    buf.forwarded_overflows = buf.sink.overflow;
    for k in 0..buf.sink.len as usize {
        // SAFETY: the caller's contract
        let s = unsafe { std::slice::from_raw_parts(buf.sink.states.add(k * words), words) };
        // SAFETY: as above
        unsafe { (f.each)(f.ctx, Forwarded::State(s)) };
    }
    buf.sink.len = 0;
}

unsafe extern "C" fn grow_state_buf(sink: *mut Sink) {
    // SAFETY: the sink is the first field of a repr(C) StateBuf, and compiled code calls grow
    // only on the sink StateBuf::sink handed out
    let buf = unsafe { &mut *(sink as *mut StateBuf) };
    let words = buf.words;
    if let Some(f) = buf.forward {
        // SAFETY: the compiled code wrote `len` whole states from `states`
        unsafe { hand_on(buf, f) };
    }
    unsafe { buf.store.set_len(buf.sink.len as usize * words) };
    let want = buf.store.len().max(words * 64);
    buf.store.reserve(want);
    buf.sync();
}

/// `successors(s, sink)`
pub type SuccessorsFn = unsafe extern "C" fn(*const u64, *mut Sink) -> u32;
/// `invariants_hold(s)`
pub type InvariantsFn = unsafe extern "C" fn(*const u64) -> u32;
/// `fingerprint(s)`
pub type FingerprintFn = unsafe extern "C" fn(*const u64) -> u64;
/// `invariant_failed(s, k)`
pub type InvariantFailedFn = unsafe extern "C" fn(*const u64, u32) -> u32;

/// The compiled entry points, for a host's function table
///
/// Each takes a pointer to one state's `words` words, which must not alias the sink's buffer.
/// They stay valid while the [`CompiledModel`] that gave them lives
#[derive(Clone, Copy, Debug)]
pub struct EntryPoints {
    pub successors: SuccessorsFn,
    pub invariants_hold: InvariantsFn,
    pub fingerprint: FingerprintFn,
    /// For a model without the checker's runtime that has `invariant_failed`: a model with it
    /// runs each invariant's effects only as `invariants_hold` checks them in order
    pub invariant_failed: Option<InvariantFailedFn>,
    /// For a model that calls the checker's runtime
    pub rt_start: Option<RtStartFn>,
}

/// A model compiled to native code
pub struct CompiledModel {
    code: Code,
    entry: EntryPoints,
    meta: Meta,
    compile_time: Duration,
}

/// The JIT's code and data, with the arena the code calls, which must outlive it
struct Code(Option<JITModule>, Option<Arc<Arena>>);

// SAFETY: after finalize_definitions the module's code and data are immutable and the module is
// not touched again until drop
unsafe impl Send for Code {}
unsafe impl Sync for Code {}

impl Drop for Code {
    fn drop(&mut self) {
        if let Some(m) = self.0.take() {
            // SAFETY: the compiled functions are reachable only through the owner this drops,
            // or through nothing when a compilation failed part way
            unsafe { m.free_memory() };
        }
    }
}

fn lower(src: &str) -> Result<Module, Error> {
    warpspec_lir::lower(src).map_err(|e| Error::new("module", e.to_string()))
}

fn lower_checking_pruned(src: &str) -> Result<Module, Error> {
    warpspec_lir::rust::lower_checking_pruned(src).map_err(|e| Error::new("module", e.to_string()))
}

impl CompiledModel {
    /// Lowers the generated model `src` (model/gen/*.rs) with the checks TLC makes on the
    /// states CONSTRAINT or ACTION_CONSTRAINT prunes, and compiles it
    pub fn from_source(src: &str) -> Result<Self, Error> {
        Self::compile(&lower_checking_pruned(src)?)
    }

    /// [`Self::from_source`] for a model that may check pruned states, leaving those checks out,
    /// as [`Self::compile_skipping_pruned_checks`] does
    pub fn from_source_skipping_pruned_checks(src: &str) -> Result<Self, Error> {
        Self::compile_skipping_pruned_checks(&lower(src)?)
    }

    /// Compiles `m`'s entry points. A model that checks the states CONSTRAINT or
    /// ACTION_CONSTRAINT prunes (`Meta::pruned_checks`) is refused unless it was lowered with
    /// those checks (`Meta::pruned_lowered`): without them a search on the code would pass a
    /// violation only a pruned state shows
    pub fn compile(m: &Module) -> Result<Self, Error> {
        Self::compile_with(m, None)
    }

    /// [`Self::compile`] against the checker's runtime, which a model that calls it needs, and
    /// a new arena for a model that calls one
    pub fn compile_with(m: &Module, runtime: Option<Runtime>) -> Result<Self, Error> {
        Self::compile_in(m, &Hosts::new(m, runtime))
    }

    /// [`Self::compile`] against `hosts`
    pub fn compile_in(m: &Module, hosts: &Hosts) -> Result<Self, Error> {
        if m.meta.pruned_checks && !m.meta.pruned_lowered {
            return Err(Error::new(
                "module",
                "the module was lowered without the checks TLC makes on the states CONSTRAINT or \
                 ACTION_CONSTRAINT prunes; lower it with warpspec_lir::rust::lower_checking_pruned",
            ));
        }
        Self::compile_skipping_pruned_checks_with(m, hosts)
    }

    /// [`Self::compile`] for a model that may check pruned states, leaving those checks out: for
    /// a caller that counts kept states or compares entry points and reports no verdict
    pub fn compile_skipping_pruned_checks(m: &Module) -> Result<Self, Error> {
        Self::compile_skipping_pruned_checks_with(m, &Hosts::new(m, None))
    }

    /// [`Self::compile_skipping_pruned_checks`] against the checker's runtime
    fn compile_skipping_pruned_checks_with(m: &Module, hosts: &Hosts) -> Result<Self, Error> {
        let start = Instant::now();
        check_entry_points(m)?;
        let optimized = warpspec_lir::opt::optimize(m);
        let m = &optimized;
        let mut exports = vec!["successors", "invariants_hold", "fingerprint"];
        if m.meta.runtime {
            exports.push("rt_start");
        }
        let one_by_one = !m.meta.runtime && m.func("invariant_failed").is_some();
        if one_by_one {
            exports.push("invariant_failed");
        }
        let jit = Jit::new(m, &exports, hosts)?;
        let succ = jit.ptr("successors");
        let inv = jit.ptr("invariants_hold");
        let fp = jit.ptr("fingerprint");
        // SAFETY: check_entry_points fixed these signatures, rt_start's included, which Jit::new
        // compiled them with
        let entry = unsafe {
            EntryPoints {
                successors: std::mem::transmute::<*const u8, SuccessorsFn>(succ),
                invariants_hold: std::mem::transmute::<*const u8, InvariantsFn>(inv),
                fingerprint: std::mem::transmute::<*const u8, FingerprintFn>(fp),
                invariant_failed: one_by_one.then(|| {
                    std::mem::transmute::<*const u8, InvariantFailedFn>(jit.ptr("invariant_failed"))
                }),
                rt_start: m
                    .meta
                    .runtime
                    .then(|| std::mem::transmute::<*const u8, RtStartFn>(jit.ptr("rt_start"))),
            }
        };
        Ok(CompiledModel {
            code: jit.code,
            entry,
            meta: m.meta.clone(),
            compile_time: start.elapsed(),
        })
    }

    /// u64 words per state
    pub fn words(&self) -> usize {
        self.meta.words as usize
    }

    /// What the host needs besides the code: Init's states, the invariants' names, ...
    pub fn meta(&self) -> &Meta {
        &self.meta
    }

    /// The arena the code calls, for a model that has one: its handles name the values in
    /// the states the code produces
    pub fn arena(&self) -> Option<&Arc<Arena>> {
        self.code.1.as_ref()
    }

    /// The time `compile` took, Cranelift's code generation included
    pub fn compile_time(&self) -> Duration {
        self.compile_time
    }

    /// The raw entry points, valid while `self` lives
    pub fn entry_points(&self) -> EntryPoints {
        let _ = &self.code;
        self.entry
    }

    /// Appends `s`'s successors that satisfy the CONSTRAINT to `out`, counting what Next
    /// generated there too; returns the successors generated (0 is a deadlock)
    pub fn successors(&self, s: &[u64], out: &mut StateBuf) -> u32 {
        assert_eq!(s.len(), self.words(), "a state of the model's width");
        assert_eq!(out.words, self.words(), "a buffer of the model's width");
        let sink = out.sink();
        // SAFETY: `s` holds one state and is not `out`'s buffer, and the code keeps the Sink
        // contract
        unsafe {
            let n = (self.entry.successors)(s.as_ptr(), sink);
            out.finish();
            n
        }
    }

    /// 0 when every invariant holds in `s`, else the code of the first that fails
    pub fn invariants_hold(&self, s: &[u64]) -> u32 {
        assert_eq!(s.len(), self.words(), "a state of the model's width");
        // SAFETY: `s` holds one state
        unsafe { (self.entry.invariants_hold)(s.as_ptr()) }
    }

    pub fn fingerprint(&self, s: &[u64]) -> u64 {
        assert_eq!(s.len(), self.words(), "a state of the model's width");
        // SAFETY: `s` holds one state
        unsafe { (self.entry.fingerprint)(s.as_ptr()) }
    }

    /// The code of the invariant at the 1-based index `k` alone, 0 when it holds; `None` for a
    /// model that checks its invariants only in order (see [`EntryPoints::invariant_failed`])
    pub fn invariant_failed(&self, s: &[u64], k: u32) -> Option<u32> {
        assert_eq!(s.len(), self.words(), "a state of the model's width");
        let f = self.entry.invariant_failed?;
        // SAFETY: `s` holds one state
        Some(unsafe { f(s.as_ptr(), k) })
    }
}

impl bfs::Model for CompiledModel {
    fn words(&self) -> usize {
        self.words()
    }

    fn init(&self) -> &[u64] {
        &self.meta.init
    }

    fn init_generated(&self) -> u64 {
        self.meta.init_generated
    }

    fn check_deadlock(&self) -> bool {
        self.meta.check_deadlock
    }

    fn init_pruned(&self) -> &[u32] {
        &self.meta.init_pruned
    }

    #[inline]
    fn successors(&self, s: &[u64], out: &mut StateBuf) -> u32 {
        CompiledModel::successors(self, s, out)
    }

    #[inline]
    fn invariants_hold(&self, s: &[u64]) -> u32 {
        CompiledModel::invariants_hold(self, s)
    }

    #[inline]
    fn fingerprint(&self, s: &[u64]) -> u64 {
        CompiledModel::fingerprint(self, s)
    }
}

/// Checks that the entry points have the signatures [`EntryPoints`] calls them with
fn check_entry_points(m: &Module) -> Result<(), Error> {
    let state = Ty::Array(Box::new(Ty::Int(Int::U64)), m.meta.words);
    if m.meta.words == 0 {
        return Err(Error::new("module", "a model of zero-word states"));
    }
    for (name, sink, ret) in [
        ("successors", true, Int::U32),
        ("invariants_hold", false, Int::U32),
        ("fingerprint", false, Int::U64),
    ] {
        let f = m
            .func(name)
            .ok_or_else(|| Error::new(name, "the model has no such function"))?;
        let ok = f.sink == sink
            && f.ret == Ty::Int(ret)
            && matches!(f.params.as_slice(), [p] if p.pass == Pass::Ref
                && f.locals.get(p.local.0 as usize).is_some_and(|d| d.ty == state));
        if !ok {
            return Err(Error::new(
                name,
                format!(
                    "not the signature the host calls (fn(&State{}) -> {ret:?})",
                    if sink { ", sink" } else { "" }
                ),
            ));
        }
    }
    // optional, as a module the generator did not write may lack it
    if let Some(f) = m.func("invariant_failed") {
        let ok = !f.sink
            && f.ret == Ty::Int(Int::U32)
            && matches!(f.params.as_slice(), [s, k] if s.pass == Pass::Ref
                && f.locals.get(s.local.0 as usize).is_some_and(|d| d.ty == state)
                && k.pass == Pass::Value
                && f.locals.get(k.local.0 as usize).is_some_and(|d| d.ty == Ty::Int(Int::U32)));
        if !ok {
            return Err(Error::new(
                "invariant_failed",
                "not the signature the host calls (fn(&State, U32) -> U32)",
            ));
        }
    }
    if m.meta.runtime {
        let f = m
            .func("rt_start")
            .ok_or_else(|| Error::new("rt_start", "the model has no such function"))?;
        if f.sink || !f.params.is_empty() || f.ret != Ty::Int(Int::U64) {
            return Err(Error::new(
                "rt_start",
                "not the signature the host calls (fn() -> U64)",
            ));
        }
    }
    Ok(())
}

/// A finished JIT module and where its exported functions are
pub(crate) struct Jit {
    pub(crate) code: Code,
    ptrs: HashMap<String, *const u8>,
}

impl Jit {
    /// Compiles the functions `exports` of `m` (each with every call inlined), as functions
    /// whose by-value parameters are scalars, references are pointers and the sink is a
    /// [`Sink`] pointer last
    pub(crate) fn new(m: &Module, exports: &[&str], hosts: &Hosts) -> Result<Self, Error> {
        Self::with_apart(m, exports, &[], hosts)
    }

    /// [`Jit::new`], with the functions `apart` compiled as functions of their own, local to
    /// the code and called as exports are, where every other call is inlined, so a large
    /// function's parts compile in parallel. The functions are translated one by one on this
    /// thread and compiled on up to [`COMPILE_THREADS`] others as they come, each to the code
    /// it would compile to alone
    pub(crate) fn with_apart(
        m: &Module,
        exports: &[&str],
        apart: &[&str],
        hosts: &Hosts,
    ) -> Result<Self, Error> {
        if m.intern.is_some() && hosts.arena.is_none() {
            return Err(Error::new(
                "module",
                "the model calls its interned-value arena, and was compiled without one",
            ));
        }
        let isa = host_isa()?;
        let call_conv = isa.default_call_conv();
        // owned by a Code from the start, so a failure part way frees what was mapped
        let mut code = Code(
            Some(JITModule::new(JITBuilder::with_isa(
                isa.clone(),
                default_libcall_names(),
            ))),
            hosts.arena.clone(),
        );
        let module = code.0.as_mut().expect("a module just made");
        let data = define_consts(module, m)?;

        // every function is declared before any is translated, so a call can name one apart
        let mut fns = Vec::new();
        let linked = exports
            .iter()
            .map(|n| (*n, Linkage::Export))
            .chain(apart.iter().map(|n| (*n, Linkage::Local)));
        for (name, linkage) in linked {
            let f = m
                .func(name)
                .ok_or_else(|| Error::new(name, "the model has no such function"))?;
            let sig = signature(f, call_conv).map_err(|e| Error::new(name, e))?;
            let id = module
                .declare_function(name, linkage, &sig)
                .map_err(|e| Error::new(name, e.to_string()))?;
            fns.push((name, f, sig, id));
        }
        let apart_ids = fns[exports.len()..]
            .iter()
            .map(|(n, _, _, id)| (n.to_string(), *id))
            .collect();
        let cx = lower::ModuleCx::new(m, data, hosts, apart_ids)
            .map_err(|(item, e)| Error::new(item, e))?;

        let threads = std::thread::available_parallelism()
            .map_or(1, |n| n.get())
            .clamp(1, COMPILE_THREADS)
            .min(fns.len());
        let (todo, jobs) = mpsc::channel::<(usize, Function)>();
        let jobs = Mutex::new(jobs);
        let (done, results) = mpsc::channel::<(usize, Result<Compiled, String>)>();
        let ids: Vec<FuncId> = fns.iter().map(|f| f.3).collect();
        std::thread::scope(|scope| -> Result<(), Error> {
            // dropped on every return, so the compiling threads finish what they have and stop
            let todo = todo;
            for _ in 0..threads {
                let (jobs, done, isa, ids) = (&jobs, done.clone(), &isa, &ids);
                std::thread::Builder::new()
                    .name("cranelift-compile".into())
                    .stack_size(COMPILE_STACK)
                    .spawn_scoped(scope, move || {
                        let mut ctx = Context::new();
                        loop {
                            let job = jobs.lock().expect("no compiling thread panics").recv();
                            let Ok((k, func)) = job else { break };
                            ctx.func = func;
                            let r = compile(&mut ctx, &**isa, ids[k]);
                            ctx.clear();
                            if done.send((k, r)).is_err() {
                                break;
                            }
                        }
                    })
                    .map_err(|e| Error::new("module", format!("start a compiling thread: {e}")))?;
            }
            let mut fctx = FunctionBuilderContext::new();
            for (k, (name, f, sig, id)) in fns.iter().enumerate() {
                let mut func =
                    Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig.clone());
                {
                    let b = FunctionBuilder::new(&mut func, &mut fctx);
                    lower::translate(&cx, module, b, f).map_err(|e| Error::new(*name, e))?;
                }
                if todo.send((k, func)).is_err() {
                    break;
                }
            }
            Ok(())
        })?;
        drop(done);
        let mut compiled: Vec<Option<Compiled>> = (0..fns.len()).map(|_| None).collect();
        for (k, r) in results {
            compiled[k] = Some(r.map_err(|e| Error::new(fns[k].0, e))?);
        }
        for ((name, _, _, id), c) in fns.iter().zip(compiled) {
            let c = c.ok_or_else(|| Error::new(*name, "a compiling thread stopped"))?;
            module
                .define_function_bytes(*id, c.align, &c.bytes, &c.relocs)
                .map_err(|e| Error::new(*name, e.to_string()))?;
        }
        module
            .finalize_definitions()
            .map_err(|e| Error::new("module", e.to_string()))?;
        let ptrs = fns[..exports.len()]
            .iter()
            .map(|(n, _, _, id)| (n.to_string(), module.get_finalized_function(*id)))
            .collect();
        Ok(Jit { code, ptrs })
    }

    pub(crate) fn ptr(&self, name: &str) -> *const u8 {
        self.ptrs[name]
    }
}

/// Threads at most that compile a module's functions
const COMPILE_THREADS: usize = 16;

/// The stack of a compiling thread, the size of the one the CLI translates on
/// (cli/src/zero_rustc/jit.rs): only what Cranelift touches of it is mapped
const COMPILE_STACK: usize = 256 << 20;

/// A function compiled to machine code, to be defined in the module at `align`
struct Compiled {
    bytes: Vec<u8>,
    align: u64,
    relocs: Vec<ModuleReloc>,
}

/// Compiles `ctx`'s function, declared as `id`, as `JITModule::define_function` would before
/// defining it
fn compile(ctx: &mut Context, isa: &dyn TargetIsa, id: FuncId) -> Result<Compiled, String> {
    let mut ctrl = ControlPlane::default();
    let res = ctx
        .compile(isa, &mut ctrl)
        .map_err(|e| codegen_error(&e.inner, e.func))?;
    let align = u64::from(res.buffer.min_alignment);
    let bytes = res.code_buffer().to_vec();
    let compiled = ctx.compiled_code().expect("a function just compiled");
    let relocs = compiled
        .buffer
        .relocs()
        .iter()
        .map(|r| ModuleReloc::from_mach_reloc(r, &ctx.func, id))
        .collect();
    Ok(Compiled {
        bytes,
        align,
        relocs,
    })
}

fn codegen_error(e: &cranelift_codegen::CodegenError, func: &Function) -> String {
    match e {
        cranelift_codegen::CodegenError::Verifier(errs) => format!(
            "Cranelift rejected the IR: {}",
            cranelift_codegen::print_errors::pretty_verifier_error(func, None, errs.clone())
        ),
        e => format!("Cranelift: {e}"),
    }
}

/// The host target Cranelift compiles models for, such as `aarch64-apple-darwin`, or why it
/// cannot compile for this host
pub fn host_target() -> Result<String, Error> {
    host_isa().map(|isa| isa.triple().to_string())
}

/// The host's ISA, optimizing for speed
fn host_isa() -> Result<OwnedTargetIsa, Error> {
    let err = |e: String| Error::new("module", format!("set up Cranelift for the host: {e}"));
    let mut flags = settings::builder();
    for (k, v) in [
        ("opt_level", "speed"),
        // as cranelift-jit's own default: x86_64 reaches symbols through a GOT, since the
        // JIT maps code and data wherever it can, possibly over 2 GiB apart, beyond a
        // RIP-relative reach
        (
            "is_pic",
            if cfg!(target_arch = "x86_64") {
                "true"
            } else {
                "false"
            },
        ),
        (
            "enable_verifier",
            if cfg!(debug_assertions) {
                "true"
            } else {
                "false"
            },
        ),
    ] {
        flags.set(k, v).map_err(|e| err(e.to_string()))?;
    }
    let isa = cranelift_native::builder()
        .map_err(|e| err(e.to_string()))?
        .finish(settings::Flags::new(flags))
        .map_err(|e| err(e.to_string()))?;
    if isa.pointer_type() != types::I64 {
        return Err(err("a 64-bit host is required".into()));
    }
    Ok(isa)
}

/// The native signature of an exported function
fn signature(f: &Func, call_conv: CallConv) -> Result<Signature, String> {
    let mut sig = Signature::new(call_conv);
    for p in &f.params {
        let ty = &f
            .locals
            .get(p.local.0 as usize)
            .ok_or_else(|| format!("parameter local {} undeclared", p.local.0))?
            .ty;
        let t = match p.pass {
            Pass::Value => lower::scalar_type(ty)
                .ok_or_else(|| format!("an exported function's parameter of type {ty:?}"))?,
            Pass::Ref | Pass::RefMut => types::I64,
        };
        sig.params.push(AbiParam::new(t));
    }
    if f.sink {
        sig.params.push(AbiParam::new(types::I64));
    }
    match &f.ret {
        Ty::Unit => {}
        t => {
            let t = lower::scalar_type(t)
                .ok_or_else(|| format!("an exported function's return of type {t:?}"))?;
            sig.returns.push(AbiParam::new(t));
        }
    }
    Ok(sig)
}

/// Puts each aggregate constant in read-only data, laid out as the compiled code reads memory,
/// for the indexing a constant index cannot fold
fn define_consts(
    module: &mut JITModule,
    m: &Module,
) -> Result<HashMap<String, cranelift_module::DataId>, Error> {
    let mut out = HashMap::new();
    for c in &m.consts {
        if !matches!(c.ty, Ty::Array(..) | Ty::Tuple(_)) {
            continue;
        }
        let (size, align) = lower::size_align(&c.ty).map_err(|e| Error::new(&c.name, e))?;
        let mut bytes = vec![0u8; size as usize];
        write_const(&c.value, &c.ty, &mut bytes, 0).map_err(|e| Error::new(&c.name, e))?;
        let id = module
            .declare_data(
                &format!("ws_const_{}", c.name),
                Linkage::Local,
                false,
                false,
            )
            .map_err(|e| Error::new(&c.name, e.to_string()))?;
        let mut d = DataDescription::new();
        d.define(bytes.into_boxed_slice());
        d.set_align(u64::from(align.max(8)));
        module
            .define_data(id, &d)
            .map_err(|e| Error::new(&c.name, e.to_string()))?;
        out.insert(c.name.clone(), id);
    }
    Ok(out)
}

/// Writes `v`, of type `t`, at `off` in `out`, little-endian as on every supported host
fn write_const(v: &ConstVal, t: &Ty, out: &mut [u8], off: u32) -> Result<(), String> {
    match (v, t) {
        (ConstVal::Int(x), Ty::Int(i)) => {
            let n = (i.bits() / 8) as usize;
            let o = off as usize;
            out[o..o + n].copy_from_slice(&x.to_le_bytes()[..n]);
        }
        (ConstVal::Bool(b), Ty::Bool) => out[off as usize] = u8::from(*b),
        (ConstVal::Array(vs), Ty::Array(e, n)) if vs.len() as u64 == *n => {
            let (stride, _) = lower::size_align(e)?;
            for (k, v) in vs.iter().enumerate() {
                write_const(v, e, out, off + stride * k as u32)?;
            }
        }
        (ConstVal::Tuple(vs), Ty::Tuple(ts)) if vs.len() == ts.len() => {
            for (j, (v, t)) in vs.iter().zip(ts).enumerate() {
                write_const(v, t, out, off + lower::field_offset(ts, j)?)?;
            }
        }
        _ => return Err(format!("a constant value that is not a {t:?}")),
    }
    Ok(())
}

#[doc(hidden)]
/// Compiles `exports` of `m` as standalone functions and gives their addresses, for tests that
/// compare single functions with rustc
pub fn compile_functions(m: &Module, exports: &[&str]) -> Result<CompiledFunctions, Error> {
    let jit = Jit::new(
        &warpspec_lir::opt::optimize(m),
        exports,
        &Hosts::new(m, None),
    )?;
    Ok(CompiledFunctions {
        ptrs: jit.ptrs,
        _code: jit.code,
    })
}

#[doc(hidden)]
/// Functions [`compile_functions`] compiled
pub struct CompiledFunctions {
    ptrs: HashMap<String, *const u8>,
    _code: Code,
}

impl CompiledFunctions {
    /// The address of `name`, valid while `self` lives
    pub fn ptr(&self, name: &str) -> Option<*const u8> {
        self.ptrs.get(name).copied()
    }
}

// a compiled model is shared across search threads
const _: () = {
    const fn is<T: Send + Sync>() {}
    is::<CompiledModel>();
};

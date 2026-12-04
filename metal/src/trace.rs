//! Counterexample traces on the GPU: the successor function `warpspec_trace::reconstruct`
//! searches with, run by msl/trace.metal over a lowered model, so a trace needs no rustc
//!
//! A run of states expands in two dispatches: ws_tr_count counts each state's successors,
//! the host turns the counts into offsets, and ws_tr_emit writes each state's successors at
//! its offset with their fingerprints, invariant codes and slots. The successors therefore
//! come back grouped by parent in the run's order and in Next's order within a parent, the
//! order the CPU runner expands a level in, so the search keeps the same states it does

use std::time::Instant;

use eyre::{Result, eyre};
use warpspec_trace::{Expand, Expansion, States};

use crate::Model;
use crate::runtime::{Arg, Buffer, Gpu, Kernel};

/// The most states one expansion takes
pub const MAX_RUN: usize = 1 << 18;
/// The most bytes of successors one expansion holds; a run whose successors need more is
/// expanded in parts
const KIDS_BYTES: u64 = 256 << 20;

/// msl/trace.metal's `TrArgs`
#[repr(C)]
#[derive(Clone, Copy)]
struct TrArgs {
    n: u64,
}

fn bytes_of<T: Copy>(v: &T) -> &[u8] {
    // SAFETY: T is plain data passed by value to a kernel
    unsafe { std::slice::from_raw_parts((v as *const T).cast(), size_of::<T>()) }
}

/// A lowered model's trace kernels, compiled
pub struct Tracer {
    gpu: Gpu,
    count: Kernel,
    emit: Kernel,
    eval: Kernel,
    overflow: Kernel,
    words: usize,
    init: Vec<u64>,
    check_deadlock: bool,
    max_run: usize,
    /// MSL compile and pipeline creation
    pub compile_s: f64,
    /// GPU time over every expansion so far
    pub gpu_s: f64,
}

impl Tracer {
    /// Compiles `model` with the trace kernels
    pub fn new(model: &Model) -> Result<Self> {
        Self::with_run(model, MAX_RUN)
    }

    /// `new`, expanding at most `max_run` states at once
    pub fn with_run(model: &Model, max_run: usize) -> Result<Self> {
        let gpu = Gpu::new()?;
        let t = Instant::now();
        let lib = gpu.compile_cached(&model.trace_source(), model.pipeline_cache.as_deref())?;
        let count = gpu.kernel(&lib, "ws_tr_count")?;
        let emit = gpu.kernel(&lib, "ws_tr_emit")?;
        let eval = gpu.kernel(&lib, "ws_tr_eval")?;
        let overflow = gpu.kernel(&lib, "ws_tr_overflow")?;
        Ok(Self {
            gpu,
            count,
            emit,
            eval,
            overflow,
            words: model.meta.words,
            init: model.meta.init.clone(),
            check_deadlock: model.meta.check_deadlock,
            max_run: max_run.clamp(1, MAX_RUN),
            compile_s: t.elapsed().as_secs_f64(),
            gpu_s: 0.0,
        })
    }

    /// The first slot of Next whose build from `state` overflows the encoding, as the CPU
    /// runner's `overflow_action` names it, or None when none does
    pub fn overflow_slot(&mut self, state: &[u64]) -> Result<Option<u32>> {
        if state.len() != self.words.max(1) {
            return Err(eyre!(
                "a state of {} words, not {}",
                state.len(),
                self.words
            ));
        }
        let cur = self.upload(state, "overflowing state")?;
        let slot = self.gpu.buffer(4, "overflowing slot")?;
        let args = TrArgs { n: 1 };
        self.gpu_s += run(
            &self.gpu,
            &self.overflow,
            &[Arg::Buf(&cur), Arg::Buf(&slot), Arg::Bytes(bytes_of(&args))],
            1,
        )?;
        // SAFETY: the dispatch finished
        let k: u32 = unsafe { read(&slot, 1) }[0];
        Ok((k != u32::MAX).then_some(k))
    }

    /// A buffer holding `words`
    fn upload(&self, words: &[u64], what: &str) -> Result<Buffer> {
        let b = self.gpu.buffer(words.len() * 8, what)?;
        // SAFETY: a new buffer no command uses yet, `words.len()` u64s long
        unsafe { b.slice_mut::<u64>(words.len()).copy_from_slice(words) };
        Ok(b)
    }
}

/// Runs `k` over `n` threads with `args` and waits for it; the GPU time it took
fn run(gpu: &Gpu, k: &Kernel, args: &[Arg], n: usize) -> Result<f64> {
    let mut b = gpu.batch()?;
    b.dispatch(k, args, n as u64, k.max_threads().min(256));
    Ok(b.finish()?.gpu_s)
}

/// `n` values of `T` copied out of `b`
///
/// # Safety
/// No queued command may write `b`, which holds at least `n` values
unsafe fn read<T: Copy>(b: &Buffer, n: usize) -> Vec<T> {
    // SAFETY: the caller's contract
    unsafe { b.slice::<T>(n) }.to_vec()
}

impl Expand for Tracer {
    type Error = eyre::Report;

    fn words(&self) -> usize {
        self.words
    }

    fn max_run(&self) -> usize {
        self.max_run
    }

    fn init(&mut self) -> Result<States> {
        let n = self.init.len() / self.words.max(1);
        let cur = self.upload(&self.init, "Init's states")?;
        let fp = self.gpu.buffer(n * 8, "fingerprints")?;
        let code = self.gpu.buffer(n * 4, "invariant codes")?;
        let args = TrArgs { n: n as u64 };
        if n > 0 {
            self.gpu_s += run(
                &self.gpu,
                &self.eval,
                &[
                    Arg::Buf(&cur),
                    Arg::Buf(&fp),
                    Arg::Buf(&code),
                    Arg::Bytes(bytes_of(&args)),
                ],
                n,
            )?;
        }
        // SAFETY: the dispatch finished
        let (fingerprints, codes) = unsafe { (read(&fp, n), read(&code, n)) };
        Ok(States {
            words: self.init.clone(),
            fingerprints,
            codes,
        })
    }

    fn expand(&mut self, states: &[u64]) -> Result<Expansion> {
        let w = self.words.max(1);
        let n = states.len() / w;
        if n == 0 || n > self.max_run {
            return Err(eyre!("a trace expansion of {n} states"));
        }
        let cur = self.upload(states, "trace level")?;
        let kids = self.gpu.buffer(n * 4, "successor counts")?;
        let generated = self.gpu.buffer(n * 4, "generated counts")?;
        let args = TrArgs { n: n as u64 };
        self.gpu_s += run(
            &self.gpu,
            &self.count,
            &[
                Arg::Buf(&cur),
                Arg::Buf(&kids),
                Arg::Buf(&generated),
                Arg::Bytes(bytes_of(&args)),
            ],
            n,
        )?;
        // SAFETY: the dispatch finished
        let (counts, gens): (Vec<u32>, Vec<u32>) = unsafe { (read(&kids, n), read(&generated, n)) };

        // the longest prefix whose successors fit, and at least one state
        let per_kid = (w as u64) * 8 + 16;
        let mut first = Vec::with_capacity(n);
        let mut total = 0u64;
        for &c in &counts {
            let more = total + u64::from(c);
            if !first.is_empty() && more * per_kid > KIDS_BYTES {
                break;
            }
            first.push(total);
            total = more;
        }
        let done = first.len();
        let dead = if self.check_deadlock {
            gens[..done].iter().position(|&g| g == 0)
        } else {
            None
        };

        let total_n = usize::try_from(total)?;
        let mut out = Expansion {
            done,
            dead,
            ..Expansion::default()
        };
        if total_n > 0 {
            let starts = self.upload(&first, "successor offsets")?;
            let words = self.gpu.buffer(total_n * w * 8, "successors")?;
            let fp = self.gpu.buffer(total_n * 8, "fingerprints")?;
            let code = self.gpu.buffer(total_n * 4, "invariant codes")?;
            let slot = self.gpu.buffer(total_n * 4, "slots")?;
            let args = TrArgs { n: done as u64 };
            self.gpu_s += run(
                &self.gpu,
                &self.emit,
                &[
                    Arg::Buf(&cur),
                    Arg::Buf(&starts),
                    Arg::Buf(&words),
                    Arg::Buf(&fp),
                    Arg::Buf(&code),
                    Arg::Buf(&slot),
                    Arg::Bytes(bytes_of(&args)),
                ],
                done,
            )?;
            // SAFETY: the dispatch finished
            unsafe {
                out.kids = States {
                    words: read(&words, total_n * w),
                    fingerprints: read(&fp, total_n),
                    codes: read(&code, total_n),
                };
                out.slots = read(&slot, total_n);
            }
            out.parents = counts[..done]
                .iter()
                .enumerate()
                .flat_map(|(i, &c)| std::iter::repeat_n(i as u32, c as usize))
                .collect();
        }
        Ok(out)
    }
}

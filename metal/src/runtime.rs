//! A thin Metal layer: the system GPU and one command queue, MSL compiled from source at run
//! time, shared-storage buffers and command buffers whose status is checked before their
//! results are read
//!
//! Apple silicon memory is unified, so every buffer uses shared storage: the host reads and
//! writes a buffer's contents directly, and only ever while no queued command can touch it

use std::ptr::NonNull;
use std::time::Instant;

use eyre::{Result, bail, eyre};
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSOperatingSystemVersion, NSProcessInfo, NSString};
use objc2_metal::{
    MTLBuffer, MTLCommandBuffer, MTLCommandBufferStatus, MTLCommandEncoder, MTLCommandQueue,
    MTLCompileOptions, MTLComputeCommandEncoder, MTLComputePipelineState,
    MTLCreateSystemDefaultDevice, MTLDevice, MTLGPUFamily, MTLLanguageVersion, MTLLibrary,
    MTLMathMode, MTLResourceOptions, MTLSize,
};

/// Metal refused to compile the MSL or to build a kernel's pipeline from it, a failure of
/// the lowering or of Metal's compiler rather than of the search, which a caller can route to
/// the CPU
#[derive(Debug)]
pub struct CompileError(pub String);

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CompileError {}

/// A buffer Metal could not give: past its one-buffer limit, or more than the device would
/// allocate. A limit of the machine rather than of the model, which a caller can route to
/// the CPU
#[derive(Debug)]
pub struct AllocError(pub String);

impl std::fmt::Display for AllocError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AllocError {}

/// The system GPU and the queue every command buffer goes through
pub struct Gpu {
    pub device: Retained<ProtocolObject<dyn MTLDevice>>,
    queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
}

/// A compiled MSL library and how long compiling it took
pub struct Library {
    lib: Retained<ProtocolObject<dyn MTLLibrary>>,
    pub compile_s: f64,
}

/// A compute pipeline for one kernel function
pub struct Kernel {
    pso: Retained<ProtocolObject<dyn MTLComputePipelineState>>,
    pub name: String,
}

impl Kernel {
    /// The most threads a threadgroup of this kernel may have, given its register use
    pub fn max_threads(&self) -> usize {
        self.pso.maxTotalThreadsPerThreadgroup()
    }

    /// The SIMD-group width
    pub fn simd_width(&self) -> usize {
        self.pso.threadExecutionWidth()
    }
}

/// A shared-storage buffer of `bytes` bytes
pub struct Buffer {
    raw: Retained<ProtocolObject<dyn MTLBuffer>>,
    pub bytes: usize,
}

impl Buffer {
    /// The contents as `T`s; the caller makes sure no queued command uses the buffer
    pub fn ptr<T>(&self) -> *mut T {
        self.raw.contents().as_ptr().cast()
    }

    /// The contents as a slice of `len` `T`s
    ///
    /// # Safety
    /// No command that writes the buffer may be queued or running, and `len * size_of::<T>()`
    /// must fit in the buffer
    pub unsafe fn slice<T>(&self, len: usize) -> &[T] {
        debug_assert!(len * size_of::<T>() <= self.bytes);
        // SAFETY: the caller's contract, and shared storage is host-visible
        unsafe { std::slice::from_raw_parts(self.ptr::<T>(), len) }
    }

    /// The contents as a mutable slice of `len` `T`s
    ///
    /// # Safety
    /// As for `slice`, and no command may read the buffer either
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn slice_mut<T>(&self, len: usize) -> &mut [T] {
        debug_assert!(len * size_of::<T>() <= self.bytes);
        // SAFETY: the caller's contract
        unsafe { std::slice::from_raw_parts_mut(self.ptr::<T>(), len) }
    }
}

/// One argument of a dispatch, bound at its index in order
pub enum Arg<'a> {
    Buf(&'a Buffer),
    /// Bytes copied into the command (`setBytes`), at most 4 KiB
    Bytes(&'a [u8]),
}

impl Gpu {
    /// The system default GPU. Fails before macOS 15, whose Metal first has MSL 3.2 and
    /// `MTLMathMode`, so a caller can fall back to the CPU instead of aborting on a missing
    /// selector, and on a GPU that is not Apple silicon's
    pub fn new() -> Result<Self> {
        let at_least = NSOperatingSystemVersion {
            majorVersion: 15,
            minorVersion: 0,
            patchVersion: 0,
        };
        if !NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(at_least) {
            bail!(
                "the Metal backend needs macOS 15 or later, not {}",
                NSProcessInfo::processInfo().operatingSystemVersionString()
            );
        }
        let device = MTLCreateSystemDefaultDevice().ok_or_else(|| eyre!("no Metal device"))?;
        // the kernels are verified on Apple silicon (Apple7 and newer) only, so an Intel Mac's
        // Intel or AMD GPU is refused rather than trusted with a search nobody has checked on it
        if !device.supportsFamily(MTLGPUFamily::Apple7) {
            bail!(
                "the Metal backend runs on Apple silicon GPUs only, not {}",
                device.name()
            );
        }
        let queue = device
            .newCommandQueue()
            .ok_or_else(|| eyre!("Metal could not create a command queue"))?;
        Ok(Self { device, queue })
    }

    /// The GPU's name, such as `Apple M4 Pro`
    pub fn name(&self) -> String {
        self.device.name().to_string()
    }

    /// The most bytes one buffer may hold
    pub fn max_buffer(&self) -> usize {
        self.device.maxBufferLength()
    }

    /// The device memory Metal recommends a process keeps resident
    pub fn working_set(&self) -> u64 {
        self.device.recommendedMaxWorkingSetSize()
    }

    /// Compiles `source` as MSL 3.2 with IEEE-safe math. The OS caches compiled shaders per
    /// source, so a repeat compile of the same text is much cheaper than the first
    pub fn compile(&self, source: &str) -> Result<Library> {
        let start = Instant::now();
        let opts = MTLCompileOptions::new();
        opts.setLanguageVersion(MTLLanguageVersion::Version3_2);
        opts.setMathMode(MTLMathMode::Safe);
        let lib = self
            .device
            .newLibraryWithSource_options_error(&NSString::from_str(source), Some(&opts))
            .map_err(|e| {
                let text = e.localizedDescription().to_string();
                let errors: Vec<&str> = text
                    .lines()
                    .filter(|l| l.contains("error"))
                    .take(12)
                    .collect();
                eyre::Report::new(CompileError(format!(
                    "MSL compile failed:\n{}",
                    if errors.is_empty() {
                        text.clone()
                    } else {
                        errors.join("\n")
                    }
                )))
            })?;
        Ok(Library {
            lib,
            compile_s: start.elapsed().as_secs_f64(),
        })
    }

    /// The pipeline for kernel `name` of `lib`
    pub fn kernel(&self, lib: &Library, name: &str) -> Result<Kernel> {
        let f = lib
            .lib
            .newFunctionWithName(&NSString::from_str(name))
            .ok_or_else(|| eyre!("the MSL library has no kernel {name}"))?;
        let pso = self
            .device
            .newComputePipelineStateWithFunction_error(&f)
            .map_err(|e| {
                eyre::Report::new(CompileError(format!(
                    "pipeline for {name}: {}",
                    e.localizedDescription()
                )))
            })?;
        Ok(Kernel {
            pso,
            name: name.to_string(),
        })
    }

    /// A shared buffer of `bytes` bytes (at least one), zeroed
    pub fn buffer(&self, bytes: usize, what: &str) -> Result<Buffer> {
        let bytes = bytes.max(16);
        if bytes > self.max_buffer() {
            return Err(AllocError(format!(
                "{what}: {bytes} bytes exceeds Metal's {}-byte buffer limit",
                self.max_buffer()
            ))
            .into());
        }
        let raw = self
            .device
            .newBufferWithLength_options(bytes, MTLResourceOptions::StorageModeShared)
            .ok_or_else(|| AllocError(format!("{what}: Metal could not allocate {bytes} bytes")))?;
        Ok(Buffer { raw, bytes })
    }

    /// A command buffer to encode dispatches into
    pub fn batch(&self) -> Result<Batch> {
        let cb = self
            .queue
            .commandBuffer()
            .ok_or_else(|| eyre!("Metal could not create a command buffer"))?;
        let enc = cb
            .computeCommandEncoder()
            .ok_or_else(|| eyre!("Metal could not create a compute encoder"))?;
        Ok(Batch { cb, enc: Some(enc) })
    }
}

/// An open command buffer with one serial compute encoder: each dispatch sees the writes of
/// the ones encoded before it
pub struct Batch {
    cb: Retained<ProtocolObject<dyn MTLCommandBuffer>>,
    enc: Option<Retained<ProtocolObject<dyn MTLComputeCommandEncoder>>>,
}

/// GPU time a finished command buffer took
pub struct Done {
    pub gpu_s: f64,
}

impl Batch {
    /// Encodes `k` over `threads` threads in threadgroups of `group`, with `args` bound at
    /// indices 0, 1, ...
    pub fn dispatch(&mut self, k: &Kernel, args: &[Arg], threads: u64, group: usize) {
        let enc = self.bind(k, args);
        let groups = threads.div_ceil(group as u64).max(1) as usize;
        enc.dispatchThreadgroups_threadsPerThreadgroup(
            MTLSize {
                width: groups,
                height: 1,
                depth: 1,
            },
            MTLSize {
                width: group,
                height: 1,
                depth: 1,
            },
        );
    }

    /// Encodes `k` in threadgroups of `group`, as many as the three uints at byte `offset` of
    /// `grid` say when the dispatch runs (an earlier dispatch of this batch may write them)
    pub fn dispatch_indirect(
        &mut self,
        k: &Kernel,
        args: &[Arg],
        grid: &Buffer,
        offset: usize,
        group: usize,
    ) {
        let enc = self.bind(k, args);
        // SAFETY: the grid buffer outlives the command buffer, which retains it, and holds
        // three uints at `offset`
        unsafe {
            enc.dispatchThreadgroupsWithIndirectBuffer_indirectBufferOffset_threadsPerThreadgroup(
                &grid.raw,
                offset,
                MTLSize {
                    width: group,
                    height: 1,
                    depth: 1,
                },
            )
        };
    }

    fn bind(
        &self,
        k: &Kernel,
        args: &[Arg],
    ) -> &Retained<ProtocolObject<dyn MTLComputeCommandEncoder>> {
        let enc = self.enc.as_ref().expect("encoder open until commit");
        enc.setComputePipelineState(&k.pso);
        for (i, a) in args.iter().enumerate() {
            match a {
                // SAFETY: the buffer outlives the command buffer, which retains it
                Arg::Buf(b) => unsafe { enc.setBuffer_offset_atIndex(Some(&b.raw), 0, i) },
                // SAFETY: Metal copies the bytes while encoding
                Arg::Bytes(v) => unsafe {
                    enc.setBytes_length_atIndex(
                        NonNull::new_unchecked(v.as_ptr() as *mut _),
                        v.len(),
                        i,
                    )
                },
            }
        }
        enc
    }

    /// Commits, waits, and fails if the GPU reported an error
    pub fn finish(self) -> Result<Done> {
        self.commit().wait()
    }

    /// Commits without waiting, so the host can encode the next batch meanwhile
    pub fn commit(mut self) -> InFlight {
        if let Some(enc) = self.enc.take() {
            enc.endEncoding();
        }
        self.cb.commit();
        InFlight { cb: self.cb }
    }
}

/// A committed command buffer
pub struct InFlight {
    cb: Retained<ProtocolObject<dyn MTLCommandBuffer>>,
}

impl InFlight {
    /// Waits for the GPU, and fails if it reported an error
    pub fn wait(self) -> Result<Done> {
        self.cb.waitUntilCompleted();
        match self.cb.status() {
            MTLCommandBufferStatus::Completed => Ok(Done {
                gpu_s: self.cb.GPUEndTime() - self.cb.GPUStartTime(),
            }),
            s => {
                let why = self.cb.error().map_or_else(
                    || "unknown error".to_string(),
                    |e| e.localizedDescription().to_string(),
                );
                bail!("Metal command buffer failed ({s:?}): {why}")
            }
        }
    }
}

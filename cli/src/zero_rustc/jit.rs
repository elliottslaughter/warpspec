//! A model Cranelift compiles in this process, installed into the host drivers through the
//! model ABI's table (`tla_gpu_host::model_abi`) as a C compiler's model library would be
//!
//! The code is the generated Rust model lowered to warpspec-lir and compiled by
//! warpspec-cranelift; the names, Init's states and the state decoder come from the
//! description the generator wrote beside its C lowering ([`Description`]). Every table and
//! the compiled code are leaked: the process runs this one model until it exits

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;

use color_eyre::eyre::{Result, WrapErr, eyre};
use tla_gpu_host::generated::ModelCode;
use tla_gpu_host::model_abi::{
    self, ABI_VERSION, EmitState, EmitSuccessor, EmitTraced, KIND_FUN, KIND_REC, KIND_SEQ,
    KIND_SET, ModelAbiMeta, ModelVTable, SUCC_CONSTRAINED, SUCC_KEPT, SUCC_OVERFLOW, StrRef,
    ValueVisitor,
};
use warpspec_cranelift::{CompiledModel, EntryPoints, StateBuf, TracedModel};
use warpspec_lir::Blocker;
use warpspec_lir::ir::Module;
use warpspec_trace::{Layout, Val};

use super::Description;

/// What the callbacks reach through the table's `ctx`
struct JitModel {
    words: usize,
    entry: EntryPoints,
    /// Keeps `entry` valid
    _compiled: CompiledModel,
    /// For `traced_successors`, compiled the first time a trace asks
    module: Module,
    traced: OnceLock<Option<TracedModel>>,
    layout: Layout,
    init: Vec<u64>,
}

fn model<'a>(ctx: *mut c_void) -> &'a JitModel {
    // SAFETY: `ctx` is the leaked JitModel `install` put in the table
    unsafe { &*ctx.cast::<JitModel>() }
}

/// The `words` words at `s`
///
/// # Safety
/// `s` must point at a state of the model, as the ABI's callbacks are passed
unsafe fn state<'a>(m: &JitModel, s: *const u64) -> &'a [u64] {
    // SAFETY: the caller's contract
    unsafe { std::slice::from_raw_parts(s, m.words) }
}

fn leak_str(s: &str) -> StrRef {
    let s: &'static str = String::leak(s.to_owned());
    StrRef {
        ptr: s.as_ptr(),
        len: s.len(),
    }
}

/// A table of `names`, leaked; its pointer and length
fn leak_names<'a>(names: impl Iterator<Item = &'a str>) -> (*const StrRef, usize) {
    let v: &'static [StrRef] = Vec::leak(names.map(leak_str).collect());
    (v.as_ptr(), v.len())
}

/// The generated model `src` lowered for Cranelift. A model that checks the states CONSTRAINT
/// or ACTION_CONSTRAINT prunes is refused: the lowering drops those checks, so the JIT would
/// pass a violation only a pruned state shows. The generator refuses it before any lowering is
/// recorded, so this only guards a lowering that reached the JIT another way
fn lower(src: &str) -> Result<Module> {
    let module = warpspec_lir::lower(src).map_err(|b| eyre!("lower the model: {b}"))?;
    if module.meta.pruned_checks {
        return Err(eyre!(
            "lower the model: {}",
            Blocker::pruned_checks("Cranelift")
        ));
    }
    Ok(module)
}

/// Lowers and compiles the generated model at `model_rs`, described by the generator's
/// `description`, and installs it as the model the drivers run
pub fn install(model_rs: &Path, description: &Path) -> Result<()> {
    let src = std::fs::read_to_string(model_rs)
        .wrap_err_with(|| format!("read the generated model {}", model_rs.display()))?;
    let desc = Description::read(description)?;
    let module = lower(&src)?;
    let compiled = CompiledModel::compile(&module)
        .map_err(|e| eyre!("compile the model with Cranelift: {e}"))?;
    let meta = &desc.meta;
    if compiled.words() != meta.words {
        return Err(eyre!(
            "the model has {}-word states and its description {}",
            compiled.words(),
            meta.words
        ));
    }
    let (var_names, n_vars) = leak_names(desc.layout.var_names());
    let (slot_names, n_slots) = leak_names(desc.layout.slot_names().iter().map(String::as_str));
    let (invariant_names, n_invariants) =
        leak_names(meta.invariant_names.iter().map(String::as_str));
    let abi_meta: &'static ModelAbiMeta = Box::leak(Box::new(ModelAbiMeta {
        words: meta.words,
        name: leak_str(&meta.name),
        check_deadlock: meta.check_deadlock,
        has_symmetry: meta.symmetry,
        has_view: false,
        init_generated: meta.init_generated,
        var_names,
        n_vars,
        slot_names,
        n_slots,
        invariant_names,
        n_invariants,
        liveness: std::ptr::null(),
    }));
    let jit: &'static JitModel = Box::leak(Box::new(JitModel {
        words: meta.words,
        entry: compiled.entry_points(),
        _compiled: compiled,
        module,
        traced: OnceLock::new(),
        layout: desc.layout,
        init: desc.meta.init.clone(),
    }));
    let vt: &'static ModelVTable = Box::leak(Box::new(ModelVTable {
        abi_version: ABI_VERSION,
        meta: abi_meta,
        ctx: std::ptr::from_ref(jit).cast_mut().cast(),
        init: Some(init),
        successors: Some(successors),
        traced_successors: Some(traced_successors),
        invariants_hold: Some(invariants_hold),
        decode_var: Some(decode_var),
        fingerprint: Some(fingerprint),
        canonicalize: None,
        live_state: None,
        live_step: None,
        overflow_slot: Some(overflow_slot),
    }));
    // a checkpoint is the generated model's, whichever backend compiled it
    let code = ModelCode::Generated(String::leak(src).as_bytes());
    // SAFETY: the table, its names and the code it points at are leaked, so they live as long
    // as the process, and the callbacks below keep the ABI's contract
    unsafe { model_abi::install(vt, None, code) }
}

unsafe extern "C" fn init(ctx: *mut c_void, emit: EmitState, user: *mut c_void) -> u32 {
    let m = model(ctx);
    for s in m.init.chunks_exact(m.words) {
        // SAFETY: the ABI's emit contract; `s` is one aligned state
        unsafe { emit(user, s.as_ptr()) };
    }
    0
}

thread_local! {
    /// Each search thread's successor buffer, reused between calls
    static BUF: RefCell<Option<StateBuf>> = const { RefCell::new(None) };
}

unsafe extern "C" fn successors(
    ctx: *mut c_void,
    s: *const u64,
    emit: EmitSuccessor,
    user: *mut c_void,
) -> u32 {
    let m = model(ctx);
    BUF.with_borrow_mut(|buf| {
        let buf = match buf {
            Some(b) => {
                b.clear();
                b
            }
            None => buf.insert(StateBuf::new(m.words)),
        };
        // SAFETY: the ABI passes one state, which is not the buffer's; the compiled code
        // keeps the sink's contract, and `finish` follows the call
        unsafe {
            (m.entry.successors)(s, buf.sink());
            buf.finish();
        }
        // one event per successor Next generated: the kept ones, an overflow, and the ones
        // the CONSTRAINT pruned
        for t in buf.states() {
            // SAFETY: the ABI's emit contract; `t` is one aligned state
            unsafe { emit(user, SUCC_KEPT, t.as_ptr()) };
        }
        let mut rest = buf.generated_count().saturating_sub(buf.len() as u64);
        if buf.overflowed() {
            // SAFETY: as above; an overflow carries no state
            unsafe { emit(user, SUCC_OVERFLOW, std::ptr::null()) };
            rest = rest.saturating_sub(1);
        }
        for _ in 0..rest {
            // SAFETY: as above
            unsafe { emit(user, SUCC_CONSTRAINED, std::ptr::null()) };
        }
    });
    0
}

unsafe extern "C" fn traced_successors(
    ctx: *mut c_void,
    s: *const u64,
    emit: EmitTraced,
    user: *mut c_void,
) -> u32 {
    let m = model(ctx);
    // a model without the slot functions, which no generator writes, fails the trace
    let Some(traced) = m
        .traced
        .get_or_init(|| TracedModel::compile(&m.module).ok())
        .as_ref()
    else {
        return 1;
    };
    // SAFETY: the ABI passes one state
    let st = unsafe { state(m, s) };
    traced.traced_successors(st, &mut |slot, t| {
        // SAFETY: the ABI's emit contract
        unsafe { emit(user, slot, t.as_ptr()) }
    });
    0
}

unsafe extern "C" fn overflow_slot(ctx: *mut c_void, s: *const u64) -> u32 {
    let m = model(ctx);
    // without the slot functions the overflow goes unnamed, as the ABI allows
    let Some(traced) = m
        .traced
        .get_or_init(|| TracedModel::compile(&m.module).ok())
        .as_ref()
    else {
        return 0;
    };
    // SAFETY: the ABI passes one state
    let st = unsafe { state(m, s) };
    traced.overflow_slot(st).map_or(0, |k| k + 1)
}

unsafe extern "C" fn invariants_hold(ctx: *mut c_void, s: *const u64) -> u32 {
    // SAFETY: the ABI passes one state
    unsafe { (model(ctx).entry.invariants_hold)(s) }
}

unsafe extern "C" fn fingerprint(ctx: *mut c_void, s: *const u64) -> u64 {
    // SAFETY: the ABI passes one state
    unsafe { (model(ctx).entry.fingerprint)(s) }
}

unsafe extern "C" fn decode_var(
    ctx: *mut c_void,
    s: *const u64,
    var: usize,
    v: *const ValueVisitor,
    user: *mut c_void,
) -> u32 {
    let m = model(ctx);
    // SAFETY: the ABI passes one state and a valid visitor
    let (st, v) = unsafe { (state(m, s), &*v) };
    match m.layout.decode_var(st, var) {
        Some(val) => {
            // SAFETY: the visitor's callbacks take what the ABI says
            unsafe { visit(&val, v, user) };
            0
        }
        None => 1,
    }
}

fn str_ref(s: &str) -> StrRef {
    StrRef {
        ptr: s.as_ptr(),
        len: s.len(),
    }
}

/// Visits `val` depth first, as the ABI's `decode_var` does
///
/// # Safety
/// `v`'s callbacks must accept `user`
unsafe fn visit(val: &Val, v: &ValueVisitor, user: *mut c_void) {
    // SAFETY: the caller's contract, for every call below
    unsafe {
        match val {
            Val::Int(i) => (v.int)(user, *i),
            Val::Bool(b) => (v.boolean)(user, *b),
            Val::Str(s) => (v.string)(user, str_ref(s)),
            Val::Model(s) => (v.model_value)(user, str_ref(s)),
            Val::Set(xs) | Val::Seq(xs) => {
                (v.open)(
                    user,
                    if matches!(val, Val::Set(_)) {
                        KIND_SET
                    } else {
                        KIND_SEQ
                    },
                );
                for x in xs {
                    visit(x, v, user);
                }
                (v.close)(user);
            }
            Val::Rec(fs) => {
                (v.open)(user, KIND_REC);
                for (n, x) in fs {
                    (v.field)(user, str_ref(n));
                    visit(x, v, user);
                }
                (v.close)(user);
            }
            Val::Fun(ps) => {
                (v.open)(user, KIND_FUN);
                for (k, x) in ps {
                    visit(k, v, user);
                    visit(x, v, user);
                }
                (v.close)(user);
            }
        }
    }
}

/// What checking that Cranelift compiles a model took
pub struct Verified {
    /// An earlier check by this same `warpspec` compiled it, so this one compiled nothing
    pub cached: bool,
    pub seconds: f64,
}

/// What identifies the running `warpspec` build, whose Cranelift a verification vouches for
fn exe_stamp() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let meta = std::fs::metadata(&exe).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some(format!(
        "{} {} {}\n",
        exe.display(),
        meta.len(),
        modified.as_nanos()
    ))
}

/// Checks, once per model and `warpspec` build, that the model in `dir` lowers and compiles
/// and that its description reads, so a model Cranelift refuses can go to another backend
/// before the check runs; the runner process compiles it again to run it
pub fn verify(dir: &Path, files: &super::ModelFiles) -> Result<Verified> {
    let marker = dir.join("jit-verified");
    let stamp = exe_stamp();
    if let Some(stamp) = &stamp
        && std::fs::read_to_string(&marker).is_ok_and(|m| &m == stamp)
    {
        return Ok(Verified {
            cached: true,
            seconds: 0.0,
        });
    }
    let start = std::time::Instant::now();
    Description::read(&files.description)?;
    let src = std::fs::read_to_string(&files.rust)
        .wrap_err_with(|| format!("read the generated model {}", files.rust.display()))?;
    let module = lower(&src)?;
    CompiledModel::compile(&module).map_err(|e| eyre!("{e}"))?;
    if let Some(stamp) = stamp {
        // only spares the next check this compile, so failing to write it fails nothing
        let _ = std::fs::write(&marker, stamp);
    }
    Ok(Verified {
        cached: false,
        seconds: start.elapsed().as_secs_f64(),
    })
}

#[cfg(test)]
mod tests {
    use super::lower;

    /// The JIT refuses a model whose pruned states are checked, naming why, and lowers one
    /// with no such checks
    #[test]
    fn jit_lowering_refuses_pruned_state_checks() {
        let model = |name: &str| {
            let path = format!("{}/../model/gen/{name}.rs", env!("CARGO_MANIFEST_DIR"));
            std::fs::read_to_string(&path).expect("a checked-in model")
        };
        let err = lower(&model("trace_pruned")).expect_err("pruned checks refused");
        assert!(
            err.to_string()
                .contains("which the Cranelift lowering skips"),
            "{err}"
        );
        let module = lower(&model("trace_diehard")).expect("lowered");
        assert!(!module.meta.pruned_checks);
    }
}

//! A model Cranelift compiles in this process, installed into the host drivers through the
//! model ABI's table (`tla_gpu_host::model_abi`) as a C compiler's model library would be
//!
//! The code is the generated Rust model lowered to warpspec-lir and compiled by
//! warpspec-cranelift; the names, Init's states and the state decoder come from the
//! description the generator wrote beside its C lowering ([`Description`]). The liveness
//! pass's tables, when the PROPERTIES need one, come from the generated model's `live` module
//! with the atoms `live_state` and `live_step` Cranelift compiles, and the description's must
//! match them. Every table and the compiled code are leaked: the process runs
//! this one model until it exits

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;

use color_eyre::eyre::{Result, WrapErr, eyre};
use tla_gpu_host::generated::ModelCode;
use tla_gpu_host::model_abi::{
    self, ABI_VERSION, EmitState, EmitSuccessor, EmitTraced, Fairness, KIND_FUN, KIND_REC,
    KIND_SEQ, KIND_SET, LivenessCheck, LivenessTables, ModelAbiMeta, ModelRuntime, ModelVTable,
    PropertyAtom, SUCC_CONSTRAINED, SUCC_KEPT, SUCC_OVERFLOW, StrRef, TableauNode, U32Slice,
    ValueVisitor,
};
use tla_gpu_host::rt::{HOOKS, Hooks};
use warpspec_cranelift::{
    CompiledModel, EntryPoints, Forwarded, LiveModel, LiveStateFn, LiveStepFn, Runtime, StateBuf,
    TracedModel,
};
use warpspec_lir::ir::{HostFn, Module};
use warpspec_lir::meta::{LiveMeta, Liveness};
use warpspec_trace::{Layout, Val};

use super::Description;

/// What the callbacks reach through the table's `ctx`
struct JitModel {
    words: usize,
    entry: EntryPoints,
    /// Keeps `entry` valid
    _compiled: CompiledModel,
    /// The liveness atoms, for a model whose PROPERTIES need the pass
    live: Option<(LiveStateFn, LiveStepFn)>,
    /// Keeps `live` valid
    _live: Option<LiveModel>,
    /// For `traced_successors`, compiled the first time a trace asks
    module: Module,
    traced: OnceLock<Option<TracedModel>>,
    layout: Layout,
    init: Vec<u64>,
    /// The checker's runtime, for a model that calls it
    runtime: Option<Runtime>,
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

/// The IR of the generated model `src`: the generator's, from the `.lir` beside its
/// `description` when this build reads it and it was lowered from `src`, else lowered here
fn module(src: &str, description: &Path) -> Result<Module> {
    let lir = super::ModelFiles::lir_of(description);
    if let Ok(text) = std::fs::read_to_string(&lir)
        && let Ok(m) = warpspec_lir::wire::from_str(&text, src)
    {
        return Ok(m);
    }
    warpspec_lir::lower(src).map_err(|b| eyre!("lower the model: {b}"))
}

fn leak_u32s(xs: &[u32]) -> U32Slice {
    let v: &'static [u32] = Vec::leak(xs.to_vec());
    U32Slice {
        ptr: v.as_ptr(),
        len: v.len(),
    }
}

/// The liveness pass's tables as the model ABI reads them, leaked
fn leak_liveness(l: &LiveMeta) -> &'static LivenessTables {
    let props = |ps: &[(String, u32)]| -> &'static [PropertyAtom] {
        Vec::leak(
            ps.iter()
                .map(|(p, atom)| PropertyAtom {
                    property: leak_str(p),
                    atom: *atom,
                })
                .collect(),
        )
    };
    let fairness: &'static [Fairness] = Vec::leak(
        l.fair
            .iter()
            .map(|f| Fairness {
                strong: f.strong,
                enabled_atom: f.enabled,
                step_atom: f.step,
            })
            .collect(),
    );
    let checks: &'static [LivenessCheck] = Vec::leak(
        l.checks
            .iter()
            .map(|c| {
                let nodes: &'static [TableauNode] = Vec::leak(
                    c.nodes
                        .iter()
                        .map(|n| TableauNode {
                            initial: n.init,
                            literals: leak_u32s(&n.lits),
                            successors: leak_u32s(&n.succ),
                        })
                        .collect(),
                );
                let accepting: &'static [U32Slice] =
                    Vec::leak(c.accept.iter().map(|a| leak_u32s(a)).collect());
                LivenessCheck {
                    property: leak_str(&c.property),
                    nodes: nodes.as_ptr(),
                    n_nodes: nodes.len(),
                    accepting: accepting.as_ptr(),
                    n_accepting: accepting.len(),
                }
            })
            .collect(),
    );
    let (atom_names, _) = leak_names(l.atom_names.iter().map(String::as_str));
    let (init, action) = (props(&l.init), props(&l.action));
    Box::leak(Box::new(LivenessTables {
        n_state_atoms: l.state_atoms as usize,
        n_step_atoms: l.step_atoms as usize,
        atom_names,
        fairness: fairness.as_ptr(),
        n_fairness: fairness.len(),
        init: init.as_ptr(),
        n_init: init.len(),
        action: action.as_ptr(),
        n_action: action.len(),
        checks: checks.as_ptr(),
        n_checks: checks.len(),
    }))
}

/// The liveness atoms of `module`, compiled, with the pass's tables, both from the generated
/// model itself: `None` for a model without a pass, and an error, never a model without its
/// checks, when the atoms do not compile or the description's tables are not the model's
fn compile_live(
    module: &Module,
    liveness: Option<&Liveness>,
) -> Result<Option<(LiveModel, LiveMeta)>> {
    let live = LiveModel::compile(module)
        .map_err(|e| eyre!("compile the liveness atoms with Cranelift: {e}"))?;
    let tables = match &module.live {
        warpspec_lir::ir::Liveness::Lowered(l) => Some(
            l.meta()
                .map_err(|e| eyre!("the model's liveness atoms: {e}"))?,
        ),
        _ => None,
    };
    match (liveness, live, tables) {
        (None, None, None) => Ok(None),
        // the description is only a cross-check: a cached one edited or from another
        // generator must not drop or change a check the model has
        (Some(Liveness::Lowered(d)), Some(live), Some(t)) if *d == t => Ok(Some((live, t))),
        (Some(Liveness::Unsupported(why)), ..) => {
            Err(eyre!("the model's liveness atoms did not lower: {why}"))
        }
        _ => Err(eyre!(
            "the model's liveness atoms and its description's liveness tables disagree"
        )),
    }
}

/// Lowers and compiles the generated model at `model_rs`, described by the generator's
/// `description`, and installs it as the model the drivers run
pub fn install(model_rs: &Path, description: &Path) -> Result<()> {
    let src = std::fs::read_to_string(model_rs)
        .wrap_err_with(|| format!("read the generated model {}", model_rs.display()))?;
    let desc = Description::read(description)?;
    let module = module(&src, description)?;
    let runtime = module.meta.runtime.then(runtime);
    let compiled = CompiledModel::compile_with(&module, runtime)
        .map_err(|e| eyre!("compile the model with Cranelift: {e}"))?;
    let meta = &desc.meta;
    let (live, liveness): (Option<LiveModel>, *const LivenessTables) =
        match compile_live(&module, meta.liveness.as_ref())? {
            Some((live, tables)) => (Some(live), leak_liveness(&tables)),
            None => (None, std::ptr::null()),
        };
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
        liveness,
    }));
    let jit: &'static JitModel = Box::leak(Box::new(JitModel {
        words: meta.words,
        entry: compiled.entry_points(),
        _compiled: compiled,
        live: live.as_ref().map(LiveModel::entry_points),
        _live: live,
        module,
        traced: OnceLock::new(),
        layout: desc.layout,
        init: desc.meta.init.clone(),
        runtime,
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
        live_state: jit.live.is_some().then_some(live_state as LiveStateAbi),
        live_step: jit.live.is_some().then_some(live_step as LiveStepAbi),
        overflow_slot: Some(overflow_slot),
        runtime: match &meta.runtime {
            Some(rt) => Box::leak(Box::new(ModelRuntime {
                install: Some(rt_install),
                start: Some(rt_start),
                one_worker: rt.one_worker,
            })),
            None => std::ptr::null(),
        },
    }));
    // a checkpoint is the generated model's, whichever backend compiled it
    let code = ModelCode::Generated(String::leak(src).as_bytes());
    // SAFETY: the table, its names and the code it points at are leaked, so they live as long
    // as the process, and the callbacks below keep the ABI's contract
    unsafe { model_abi::install(vt, None, code) }
}

/// The runner's runtime functions, which the compiled code calls by address
fn runtime() -> Runtime {
    let h: &Hooks = &HOOKS;
    let addrs = HostFn::ALL.map(|f| match f {
        HostFn::Level => h.level as usize,
        HostFn::RegHas => h.reg_has as usize,
        HostFn::RegGet => h.reg_get as usize,
        HostFn::RegSet => h.reg_set as usize,
        HostFn::PrBegin => h.pr_begin as usize,
        HostFn::PrText => h.pr_text as usize,
        HostFn::PrInt => h.pr_int as usize,
        HostFn::PrNext => h.pr_next as usize,
        HostFn::PrEnd => h.pr_end as usize,
        HostFn::ExpandBegin => h.expand_begin as usize,
    });
    // SAFETY: each hook is a static `extern "C"` function whose signature `Hooks` fixes to the
    // one `HostFn::sig` gives, and the runtime it calls is thread safe
    unsafe { Runtime::new(addrs) }
}

/// The code was compiled against the runner's own runtime, so there is nothing to install
unsafe extern "C" fn rt_install(_ctx: *mut c_void, _runtime: *const Hooks) {}

unsafe extern "C" fn rt_start(ctx: *mut c_void) {
    if let Some(start) = model(ctx).entry.rt_start {
        // SAFETY: the compiled `rt_start` takes nothing and calls only the runtime
        unsafe { start() };
    }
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
        if m.entry.rt_start.is_some() {
            // a model that calls the runtime hands each successor on as it builds it, so the
            // runner checks it before the next one prints or sets anything, as TLC does
            let mut met = 0u64;
            let mut each = |x: Forwarded<'_>| {
                met += 1;
                match x {
                    // SAFETY: the ABI's emit contract; an overflow carries no state
                    Forwarded::Overflow => unsafe { emit(user, SUCC_OVERFLOW, std::ptr::null()) },
                    // SAFETY: the ABI's emit contract; `t` is one aligned state
                    Forwarded::State(t) => unsafe { emit(user, SUCC_KEPT, t.as_ptr()) },
                }
            };
            // SAFETY: the ABI passes one state, which is not the buffer's, and the compiled
            // code keeps the sink's contract
            unsafe {
                buf.forward(&mut each, |sink| {
                    (m.entry.successors)(s, sink);
                })
            };
            // the ones the CONSTRAINT pruned
            for _ in 0..buf.generated_count().saturating_sub(met) {
                // SAFETY: as above
                unsafe { emit(user, SUCC_CONSTRAINED, std::ptr::null()) };
            }
            return;
        }
        // SAFETY: the ABI passes one state, which is not the buffer's; the compiled code
        // keeps the sink's contract, and `finish` follows the call
        unsafe {
            (m.entry.successors)(s, buf.sink());
            buf.finish();
        }
        // one event per successor Next generated: the kept ones with the overflows where the
        // first came among them (the sink places only the first), then the ones the
        // CONSTRAINT pruned
        let at = buf.overflow_at().unwrap_or(usize::MAX);
        for (i, t) in buf.states().enumerate() {
            if i == at {
                emit_overflows(emit, user, buf.overflow_count());
            }
            // SAFETY: the ABI's emit contract; `t` is one aligned state
            unsafe { emit(user, SUCC_KEPT, t.as_ptr()) };
        }
        if at >= buf.len() && buf.overflowed() {
            emit_overflows(emit, user, buf.overflow_count());
        }
        let rest = buf
            .generated_count()
            .saturating_sub(buf.len() as u64 + buf.overflow_count());
        for _ in 0..rest {
            // SAFETY: as above
            unsafe { emit(user, SUCC_CONSTRAINED, std::ptr::null()) };
        }
    });
    0
}

/// `n` overflow events, which carry no state
fn emit_overflows(emit: EmitSuccessor, user: *mut c_void, n: u64) {
    for _ in 0..n {
        // SAFETY: the ABI's emit contract; an overflow carries no state
        unsafe { emit(user, SUCC_OVERFLOW, std::ptr::null()) };
    }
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
        .get_or_init(|| TracedModel::compile_with(&m.module, m.runtime).ok())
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
        .get_or_init(|| TracedModel::compile_with(&m.module, m.runtime).ok())
        .as_ref()
    else {
        return 0;
    };
    // SAFETY: the ABI passes one state
    let st = unsafe { state(m, s) };
    traced.overflow_slot(st).map_or(0, |k| k + 1)
}

type LiveStateAbi = unsafe extern "C" fn(*mut c_void, *const u64, bool, *mut u64) -> u32;
type LiveStepAbi = unsafe extern "C" fn(*mut c_void, *const u64, *const u64, bool, *mut u64) -> u32;

unsafe extern "C" fn live_state(ctx: *mut c_void, s: *const u64, init: bool, out: *mut u64) -> u32 {
    let (state, _) = model(ctx)
        .live
        .expect("the table has live_state only with the atoms");
    // SAFETY: the ABI passes one state and the words of every state atom's bit
    unsafe { state(s, init, out) }
}

unsafe extern "C" fn live_step(
    ctx: *mut c_void,
    s: *const u64,
    t: *const u64,
    real: bool,
    out: *mut u64,
) -> u32 {
    let (_, step) = model(ctx)
        .live
        .expect("the table has live_step only with the atoms");
    // SAFETY: the ABI passes two states and the words of every step atom's bit
    unsafe { step(s, t, real, out) }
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
    let src = std::fs::read_to_string(&files.rust)
        .wrap_err_with(|| format!("read the generated model {}", files.rust.display()))?;
    let desc = Description::read(&files.description)?;
    let module = module(&src, &files.description)?;
    let runtime = module.meta.runtime.then(runtime);
    CompiledModel::compile_with(&module, runtime).map_err(|e| eyre!("{e}"))?;
    compile_live(&module, desc.meta.liveness.as_ref())?;
    if let Some(stamp) = stamp {
        // only spares the next check this compile, so failing to write it fails nothing
        let _ = std::fs::write(&marker, stamp);
    }
    Ok(Verified {
        cached: false,
        seconds: start.elapsed().as_secs_f64(),
    })
}

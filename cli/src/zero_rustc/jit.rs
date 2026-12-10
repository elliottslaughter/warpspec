//! A model Cranelift compiles in this process, installed into the host drivers through the
//! model ABI's table (`tla_gpu_host::model_abi`)
//!
//! The code is the generated Rust model lowered to warpspec-lir and compiled by
//! warpspec-cranelift; the names, Init's states and the state decoder come from the
//! description the generator wrote beside its CPU lowering ([`Description`]). The liveness
//! pass's tables, when the PROPERTIES need one, come from the generated model's `live` module
//! with the atoms `live_state` and `live_step` Cranelift compiles, and the description's must
//! match them. Every table and the compiled code are leaked: the process runs
//! this one model until it exits
//!
//! A model whose states hold handles into an interned-value arena gets one arena
//! (`warpspec_cranelift::Arena`), which its search, traced successors and liveness atoms all
//! call, its states' decoder reads and a checkpoint saves through the table's `intern`

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;

use color_eyre::eyre::{Result, WrapErr, eyre};
use tla_gpu_host::generated::ModelCode;
use tla_gpu_host::model_abi::{
    self, ABI_VERSION, EmitPruned, EmitState, EmitSuccessor, EmitTraced, Fairness, INV_EVAL_ERROR,
    INV_OVERFLOW, KIND_FUN, KIND_REC, KIND_SEQ, KIND_SET, LivenessCheck, LivenessTables,
    ModelAbiMeta, ModelIntern, ModelPruned, ModelRuntime, ModelVTable, PRUNED_PROPERTY,
    PRUNED_TRUNCATED, PropertyAtom, SUCC_CONSTRAINED, SUCC_KEPT, SUCC_OVERFLOW, SUCC_PRUNED,
    StrRef, TableauNode, U32Slice, ValueVisitor, WriteBytes,
};
use tla_gpu_host::rt::{HOOKS, Hooks};
use warpspec_cranelift::{
    Arena, CompiledModel, EntryPoints, Forwarded, Hosts, LiveModel, LiveStateFn, LiveStepFn,
    Runtime, StateBuf, TracedModel,
};
use warpspec_intern::{ArenaVal, InternArena, gm};
use warpspec_lir::interp;
use warpspec_lir::ir::{ArenaFn, HostFn, Module, VisitOp};
use warpspec_lir::meta::{LiveMeta, Liveness};
use warpspec_lir::pruned::{ArenaHost, Decoder};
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
    /// Keeps `live` valid, and tells apart the errors of the `[][A]_v` conjuncts
    _live: Option<LiveModel>,
    /// For `traced_successors`, compiled the first time a trace asks
    module: Module,
    traced: OnceLock<Option<TracedModel>>,
    layout: Layout,
    init: Vec<u64>,
    /// The checker's runtime, for a model that calls it, and the arena, for a model whose
    /// states hold handles into one
    hosts: Hosts,
    /// The decoders of the states CONSTRAINT or ACTION_CONSTRAINT prunes, which the
    /// interpreter runs, or why the model has none
    pruned_trace: Result<Decoder, String>,
    /// proto-arena-nursery: where a state's handles may sit, (word, bit), when `successors`
    /// runs Next in a nursery and promotes what each successor holds
    nursery: Option<Vec<(usize, u32)>>,
    /// proto-content-fp: the model fingerprints its handles' content hashes, so its
    /// fingerprints and invariants run in a scratch nursery whose values they drop
    scratch: bool,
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
/// `description` when this build reads it, it was lowered from `src` and the model checks no
/// pruned state (the generator's lowering leaves those checks out), else lowered here with them
fn module(src: &str, description: &Path) -> Result<Module> {
    let lir = super::ModelFiles::lir_of(description);
    if let Ok(text) = std::fs::read_to_string(&lir)
        && let Ok(m) = warpspec_lir::wire::from_str(&text, src)
        && !m.meta.pruned_checks
    {
        return Ok(m);
    }
    warpspec_lir::rust::lower_checking_pruned(src).map_err(|b| eyre!("lower the model: {b}"))
}

/// The stack lowering, compiling, cloning and dropping a model's IR run on: they recurse as
/// deeply as the model's expressions nest, which a large model takes past a main thread's stack
/// (8 MiB on Linux by default, 1 MiB on Windows)
const COMPILE_STACK: usize = 256 << 20;

/// Runs `f` on a thread with `COMPILE_STACK` bytes of stack
fn on_big_stack<T: Send>(f: impl FnOnce() -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(COMPILE_STACK)
            .spawn_scoped(s, f)
            .wrap_err("start the thread the model compiles on")?
            .join()
            .unwrap_or_else(|p| std::panic::resume_unwind(p))
    })
}

/// The model's lowered IR, compiled, with its liveness atoms when the PROPERTIES need them
/// and what the code calls outside itself
struct Built {
    module: Module,
    compiled: CompiledModel,
    live: Option<(LiveModel, LiveMeta)>,
    hosts: Hosts,
}

/// Lowers and compiles the generated model `src`; callers run it under `on_big_stack`
fn build(src: &str, description: &Path, desc: &Description) -> Result<Built> {
    let module = module(src, description)?;
    let hosts = Hosts::new(&module, module.meta.runtime.then(runtime));
    let compiled = CompiledModel::compile_in(&module, &hosts).map_err(|e| eyre!("{e}"))?;
    let live = compile_live(&module, desc.meta.liveness.as_ref(), &hosts)?;
    Ok(Built {
        module,
        compiled,
        live,
        hosts,
    })
}

/// The codes `module` reports a pruned state's failure with must be the model ABI's
fn check_codes(module: &Module) -> Result<()> {
    let m = &module.meta;
    if m.inv_eval_error != INV_EVAL_ERROR || m.inv_overflow != INV_OVERFLOW {
        return Err(eyre!("the model's invariant codes are not the model ABI's"));
    }
    if m.pruned_lowered
        && (m.pruned_property != PRUNED_PROPERTY || m.pruned_truncated != PRUNED_TRUNCATED)
    {
        return Err(eyre!(
            "the model's pruned-state codes are not the model ABI's"
        ));
    }
    Ok(())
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
    hosts: &Hosts,
) -> Result<Option<(LiveModel, LiveMeta)>> {
    let live = LiveModel::compile_with(module, hosts)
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
    // the decoders clone the module's functions, which recurses as deeply as compiling them
    let (
        Built {
            module,
            compiled,
            live,
            hosts,
        },
        pruned_trace,
    ) = on_big_stack(|| {
        let built = build(&src, description, &desc)?;
        let pruned_trace = Decoder::new(&built.module);
        Ok((built, pruned_trace))
    })
    .wrap_err("compile the model with Cranelift")?;
    check_codes(&module)?;
    let meta = &desc.meta;
    let (live, liveness): (Option<LiveModel>, *const LivenessTables) = match live {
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
    let nursery = nursery_sites(&desc.layout, hosts.arena.is_some(), meta.runtime.is_some());
    // the generator's content fingerprint (`gen/src/sym.rs`, `content_fp_src`)
    let content = src.contains("\nconst CFP_N: usize");
    // the fingerprint's sites, which the generator found in its own layout, are the nursery's,
    // or a serialized state would leave out a handle the fingerprint reads; Next then runs
    // outside a nursery
    let nursery = match (nursery, cfp_sites(&src)) {
        (Some(n), Some(c)) if !same_sites(&n, &c) => {
            debug_assert!(
                false,
                "the content fingerprint's handle sites {c:?} are not the nursery's {n:?}"
            );
            if std::env::var_os("WARPSPEC_ARENA_PATH").is_some_and(|v| !v.is_empty() && v != "0") {
                eprintln!(
                    "arena path: the content fingerprint's handle sites are not the nursery's"
                );
            }
            None
        }
        (n, _) => n,
    };
    let scratch = nursery.is_some() && content;
    let pruned_checks = module.meta.pruned_checks;
    let init_error = leak_str(&module.meta.init_error);
    let init_codes = leak_u32s(&module.meta.init_pruned);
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
        hosts,
        pruned_trace,
        nursery,
        scratch,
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
        overflow_fault: Some(overflow_fault),
        action_fault: jit.live.is_some().then_some(action_fault as ActionFaultAbi),
        init_error,
        runtime: match &meta.runtime {
            Some(rt) => Box::leak(Box::new(ModelRuntime {
                install: Some(rt_install),
                start: Some(rt_start),
                one_worker: rt.one_worker,
            })),
            None => std::ptr::null(),
        },
        pruned: if pruned_checks {
            Box::leak(Box::new(ModelPruned {
                init_codes,
                traced: Some(traced_pruned),
                decode_var: Some(decode_pruned_var),
                decode_init_var: Some(decode_init_pruned_var),
            }))
        } else {
            std::ptr::null()
        },
        // the compiled model leaves it out under the checker's runtime, as the ABI asks
        invariant_failed: jit
            .entry
            .invariant_failed
            .is_some()
            .then_some(invariant_failed as InvariantFailedAbi),
        intern: if jit.hosts.arena.is_some() {
            Box::leak(Box::new(ModelIntern {
                export: Some(intern_export),
                install: Some(intern_install),
            }))
        } else {
            std::ptr::null()
        },
    }));
    serial_setup(jit);
    arena_path(jit, meta.runtime.is_some(), content);
    meas_glue::setup(jit.hosts.arena.as_deref());
    // a checkpoint is the generated model's, whichever backend compiled it
    let code = ModelCode::Generated(String::leak(src).as_bytes());
    // the compile's temporaries are dropped, but glibc keeps the heap it grew to: for a large
    // model, tens of GB the search would hold to its end (15 GB of a 50 GB compile peak for 242
    // MB of generated Rust), so give the free part back before the search starts
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim only returns free memory to the system
    unsafe {
        libc::malloc_trim(0);
    }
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
        HostFn::VisitInt
        | HostFn::VisitBool
        | HostFn::VisitString
        | HostFn::VisitModelValue
        | HostFn::VisitOpen
        | HostFn::VisitField
        | HostFn::VisitClose
        | HostFn::VisitHandle => unreachable!("HostFn::ALL lists only the runtime's functions"),
    });
    // SAFETY: each hook is a static `extern "C"` function whose signature `Hooks` fixes to the
    // one `HostFn::sig` gives, and the runtime it calls is thread safe
    unsafe { Runtime::new(addrs) }
}

/// The model's arena, which the ABI asks for only when the table has `intern`
fn arena_of(ctx: *mut c_void) -> &'static Arena {
    let m: &'static JitModel = model(ctx);
    m.hosts
        .arena
        .as_deref()
        .expect("the table has intern only with an arena")
}

unsafe extern "C" fn intern_export(ctx: *mut c_void, write: WriteBytes, user: *mut c_void) -> u32 {
    let bytes = arena_of(ctx).export();
    // SAFETY: the ABI's export contract; `bytes` outlives the call
    unsafe { write(user, bytes.as_ptr(), bytes.len()) };
    0
}

unsafe extern "C" fn intern_install(ctx: *mut c_void, bytes: *const u8, len: usize) -> u32 {
    let bytes = if len == 0 {
        &[][..]
    } else {
        // SAFETY: the ABI's install contract: `len` readable bytes
        unsafe { std::slice::from_raw_parts(bytes, len) }
    };
    match arena_of(ctx).install(bytes) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// The value handle `x` names in arena `a`, as the generated model's `dyn_visit` decodes it
fn arena_val(a: &InternArena, x: u32) -> Val {
    let each = |xs: &[warpspec_intern::Handle]| xs.iter().map(|x| arena_val(a, x.raw())).collect();
    match gm::get(a, x) {
        ArenaVal::Bool(b) => Val::Bool(*b),
        ArenaVal::Int(i) => Val::Int(i64::from(*i)),
        ArenaVal::Str(s) => Val::Str(gm::str_of(a, *s).to_string()),
        ArenaVal::Model(m) => Val::Model(gm::model_name(a, *m).to_string()),
        ArenaVal::Set(xs) => Val::Set(each(xs)),
        ArenaVal::Seq(xs) => Val::Seq(each(xs)),
        ArenaVal::Record(fs) => Val::Rec(
            fs.iter()
                .map(|(n, x)| (gm::str_of(a, *n).to_string(), arena_val(a, x.raw())))
                .collect(),
        ),
        ArenaVal::Func(kv) => Val::Fun(
            kv.iter()
                .map(|(k, x)| (arena_val(a, k.raw()), arena_val(a, x.raw())))
                .collect(),
        ),
    }
}

/// The search's arena, as a pruned state's decoders reach it
struct JitArena<'a>(&'a Arena);

impl ArenaHost for JitArena<'_> {
    fn call(&self, f: ArenaFn, args: &[interp::Value]) -> Result<interp::Value, String> {
        self.0.eval(f, args)
    }

    fn visit(&self, h: u32, out: &mut Vec<VisitOp>) -> Result<(), String> {
        val_ops(&arena_val(self.0.get(), h), out);
        Ok(())
    }
}

/// The visitor calls that decode `val`, in the order [`visit`] makes them
fn val_ops(val: &Val, out: &mut Vec<VisitOp>) {
    match val {
        Val::Int(i) => out.push(VisitOp::Int(*i)),
        Val::Bool(b) => out.push(VisitOp::Bool(*b)),
        Val::Str(s) => out.push(VisitOp::String(s.clone())),
        Val::Model(s) => out.push(VisitOp::ModelValue(s.clone())),
        Val::Set(xs) | Val::Seq(xs) => {
            out.push(VisitOp::Open(if matches!(val, Val::Set(_)) {
                KIND_SET
            } else {
                KIND_SEQ
            }));
            xs.iter().for_each(|x| val_ops(x, out));
            out.push(VisitOp::Close);
        }
        Val::Rec(fs) => {
            out.push(VisitOp::Open(KIND_REC));
            for (n, x) in fs {
                out.push(VisitOp::Field(n.clone()));
                val_ops(x, out);
            }
            out.push(VisitOp::Close);
        }
        Val::Fun(ps) => {
            out.push(VisitOp::Open(KIND_FUN));
            for (k, x) in ps {
                val_ops(k, out);
                val_ops(x, out);
            }
            out.push(VisitOp::Close);
        }
    }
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
                    Forwarded::Pruned(code) => {
                        // a failed check is no successor
                        met -= 1;
                        let word = u64::from(code);
                        // SAFETY: the ABI's emit contract; the event's state is one word
                        unsafe { emit(user, SUCC_PRUNED, &word) }
                    }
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
        // Next runs in this thread's nursery, and each successor's handles are promoted to the
        // shared arena before the host sees it
        let nursery = m.nursery.as_deref().map(|sites| {
            let a = m
                .hosts
                .arena
                .as_deref()
                .expect("a nursery only with an arena")
                .get();
            warpspec_intern::nursery::enter(a);
            (a, sites)
        });
        // SAFETY: the ABI passes one state, which is not the buffer's; the compiled code
        // keeps the sink's contract, and `finish` follows the call
        unsafe {
            (m.entry.successors)(s, buf.sink());
            buf.finish();
        }
        if let Some((a, sites)) = nursery {
            warpspec_intern::nursery::leave();
            // a chunk of a serialized frontier writes its successors out from the nursery. A
            // successor whose values the full shared arena cannot take overflows, with those
            // after it, as Next's own interning overflowed when the arena was full before the
            // nursery, and the run stops on the encoding overflow
            if !warpspec_intern::nursery::in_serial_chunk()
                && let Err(i) = promote_all(a, sites, m.words, buf.words_mut())
            {
                buf.overflow_from(i);
            }
        }
        // one event per successor Next generated: the kept ones with the overflows where the
        // first came among them (the sink places only the first) and the failed checks on
        // pruned successors where they came, then the ones the CONSTRAINT pruned
        let at = buf.overflow_at().unwrap_or(usize::MAX);
        let mut pruned = buf.pruned().iter().peekable();
        let mut pruned_until = |i: usize, after_overflow: bool| {
            while let Some(p) =
                pruned.next_if(|p| p.at < i || (p.at == i && (p.overflows == 0 || after_overflow)))
            {
                let word = u64::from(p.code);
                // SAFETY: the ABI's emit contract; the event's state is one word
                unsafe { emit(user, SUCC_PRUNED, &word) };
            }
        };
        let mut overflowed = false;
        for (i, t) in buf.states().enumerate() {
            pruned_until(i, overflowed);
            if i == at {
                emit_overflows(emit, user, buf.overflow_count());
                overflowed = true;
                pruned_until(i, true);
            }
            // SAFETY: the ABI's emit contract; `t` is one aligned state
            unsafe { emit(user, SUCC_KEPT, t.as_ptr()) };
        }
        pruned_until(buf.len(), overflowed);
        if at >= buf.len() && buf.overflowed() {
            emit_overflows(emit, user, buf.overflow_count());
        }
        pruned_until(usize::MAX, true);
        let rest = buf
            .generated_count()
            .saturating_sub(buf.len() as u64 + buf.overflow_count());
        for _ in 0..rest {
            // SAFETY: as above
            unsafe { emit(user, SUCC_CONSTRAINED, std::ptr::null()) };
        }
    });
    if m.nursery.is_some() {
        warpspec_intern::nursery::parent_done();
    }
    0
}

/// proto-ser-frontier: a state written out as its words without their handle bits, then the
/// value at each handle site (`InternArena::encode_value`), and read back into the reading
/// thread's nursery, or into the shared arena
struct JitSerial {
    arena: &'static warpspec_cranelift::Arena,
    sites: &'static [(usize, u32)],
    words: usize,
    /// Each word's bits outside the handle sites
    keep: Vec<u64>,
}

impl JitSerial {
    fn read(&self, rec: &[u8], s: &mut [u64]) {
        let a = self.arena.get();
        for (w, x) in s.iter_mut().enumerate().take(self.words) {
            *x = u64::from_le_bytes(rec[w * 8..w * 8 + 8].try_into().expect("a word"));
        }
        let mut at = self.words * 8;
        for &(w, off) in self.sites {
            let h = a
                .decode_value(rec, &mut at)
                .unwrap_or_else(|e| panic!("reading a frontier state: {e}"));
            s[w] |= u64::from(h.raw()) << off;
        }
        debug_assert_eq!(at, rec.len());
    }
}

impl tla_gpu_host::serial::StateSerial for JitSerial {
    fn encode(&self, s: &[u64], out: &mut Vec<u8>) {
        let a = self.arena.get();
        for (w, &x) in s.iter().enumerate().take(self.words) {
            out.extend_from_slice(&(x & self.keep[w]).to_le_bytes());
        }
        for &(w, off) in self.sites {
            a.encode_value(warpspec_intern::Handle::from_raw((s[w] >> off) as u32), out);
        }
    }

    fn decode(&self, rec: &[u8], s: &mut [u64]) {
        warpspec_intern::nursery::enter(self.arena.get());
        self.read(rec, s);
        warpspec_intern::nursery::leave();
    }
}

/// Under `WARPSPEC_ARENA_PATH`, a line saying how the model keeps its interned values: Next in
/// a nursery or not (and why not), fingerprints of content or of handles, and whether the plain
/// search may keep its frontier serialized
fn arena_path(jit: &JitModel, runtime: bool, content: bool) {
    if !std::env::var_os("WARPSPEC_ARENA_PATH").is_some_and(|v| !v.is_empty() && v != "0") {
        return;
    }
    if jit.hosts.arena.is_none() {
        eprintln!("arena path: the model interns no values");
        return;
    }
    let nursery = if jit.nursery.is_some() {
        "Next in a nursery"
    } else if runtime {
        "no nursery (the model calls the checker's runtime)"
    } else if std::env::var("WARPSPEC_NURSERY").is_ok_and(|v| v == "0") {
        "no nursery (WARPSPEC_NURSERY=0)"
    } else {
        "no nursery (no handle in the state, or one the walk cannot place)"
    };
    let fp = if content {
        "content fingerprints"
    } else {
        "fingerprints of handles"
    };
    let ser = if tla_gpu_host::serial::SERIAL.get().is_some() {
        "a serializer the plain search may keep its frontier with"
    } else {
        "no serializer"
    };
    eprintln!("arena path: {nursery}, {fp}, {ser}");
}

/// Gives the plain search the model's serializer, for a model whose Next runs in a nursery and
/// whose fingerprints read content hashes
fn serial_setup(jit: &'static JitModel) {
    let (Some(sites), true, Some(arena)) = (
        jit.nursery.as_deref(),
        jit.scratch,
        jit.hosts.arena.as_deref(),
    ) else {
        return;
    };
    let mut keep = vec![u64::MAX; jit.words];
    for &(w, off) in sites {
        keep[w] &= !(0xffff_ffffu64 << off);
    }
    let z: &'static JitSerial = Box::leak(Box::new(JitSerial {
        arena,
        sites,
        words: jit.words,
        keep,
    }));
    let _ = tla_gpu_host::serial::SERIAL.set(z);
}

/// The (word, bit) of each handle site in a generated model's content fingerprint table,
/// `CFP_SITE`, or `None` for a model without one
fn cfp_sites(src: &str) -> Option<Vec<(usize, u32)>> {
    let n: usize = src
        .split_once("\nconst CFP_N: usize = ")?
        .1
        .split_once(';')?
        .0
        .parse()
        .ok()?;
    let rows = src
        .split_once("\nconst CFP_SITE: ")?
        .1
        .split_once("= [")?
        .1
        .split_once("];")?
        .0;
    let mut out = Vec::with_capacity(n);
    for row in rows.split("), ").take(n) {
        let mut f = row.trim_matches(|c| c == '(' || c == ')').split(", ");
        out.push((f.next()?.parse().ok()?, f.next()?.parse().ok()?));
    }
    (out.len() == n).then_some(out)
}

/// Whether two lists of handle sites hold the same sites
fn same_sites(a: &[(usize, u32)], b: &[(usize, u32)]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

/// Rewrites every nursery handle in `states` (states of `words` words, handles at `sites`) to
/// its promoted shared handle; the index of the first state whose values the shared arena has
/// no room for, when it is full, the states before it promoted
fn promote_all(
    a: &InternArena,
    sites: &[(usize, u32)],
    words: usize,
    states: &mut [u64],
) -> Result<(), usize> {
    for (i, st) in states.chunks_exact_mut(words).enumerate() {
        for &(w, off) in sites {
            let h = (st[w] >> off) as u32;
            if h & warpspec_intern::nursery::TAG != 0 {
                let p = a
                    .promote(warpspec_intern::Handle::from_raw(h))
                    .map_err(|_| i)?
                    .raw();
                st[w] = (st[w] & !(0xffff_ffffu64 << off)) | (u64::from(p) << off);
            }
        }
    }
    Ok(())
}

/// proto-arena-nursery: the places a state's handles may sit, (word, bit), or `None` when Next
/// does not run in a nursery: no arena, a model that calls the checker's runtime (which hands on
/// successors while Next runs, and can keep values in registers), `WARPSPEC_NURSERY=0`, or a
/// handle this walk cannot place (in a sparse set, or across two words). A place holds zero bits
/// when its value is absent (a sequence past its length, a field another record kind lacks), and
/// zero is no nursery handle
fn nursery_sites(layout: &Layout, arena: bool, runtime: bool) -> Option<Vec<(usize, u32)>> {
    use warpspec_trace::layout::{Lay, Map, Ty};
    if !arena || runtime || std::env::var("WARPSPEC_NURSERY").is_ok_and(|v| v == "0") {
        return None;
    }
    fn has(t: &Ty) -> bool {
        match t {
            Ty::Handle => true,
            Ty::Seq { elem, .. } => has(elem),
            Ty::Var { fields, .. } => fields.iter().any(|f| has(&f.ty)),
            Ty::Map(m) => items(m).iter().any(|f| has(&f.ty)),
            Ty::Dom(d) => has(&d.val.ty),
            _ => false,
        }
    }
    fn items<T>(m: &Map<T>) -> Vec<&T> {
        match m {
            Map::Seq(xs) => xs.iter().collect(),
            Map::Rec(xs) => xs.iter().map(|(_, x)| x).collect(),
            Map::Fun(xs) => xs.iter().map(|(_, x)| x).collect(),
        }
    }
    // the handles inside a value of type `t` at bits `off..off + width` of word `w`
    fn ty(t: &Ty, w: usize, off: u32, width: u32, out: &mut Vec<(usize, u32)>) -> Option<()> {
        if !has(t) {
            return Some(());
        }
        match t {
            Ty::Handle => {
                (width == 32 && off + 32 <= 64).then(|| out.push((w, off)))?;
            }
            Ty::Seq {
                elem,
                cap,
                len_bits,
                elem_bits,
            } => {
                for i in 0..u32::try_from(*cap).ok()? {
                    ty(elem, w, off + len_bits + i * elem_bits, *elem_bits, out)?;
                }
            }
            Ty::Var {
                tag_bits, fields, ..
            } => {
                let mut o = *tag_bits;
                for f in fields {
                    ty(&f.ty, w, off + o, f.bits, out)?;
                    o += f.bits;
                }
            }
            Ty::Map(m) => {
                let mut o = 0;
                for f in items(m) {
                    ty(&f.ty, w, off + o, f.bits, out)?;
                    o += f.bits;
                }
            }
            // the domain's bitset width is the universe's size, which the layout keeps
            Ty::Dom(_) => return None,
            _ => {}
        }
        Some(())
    }
    fn lay(l: &Lay, out: &mut Vec<(usize, u32)>) -> Option<()> {
        match l {
            Lay::Leaf { at, ty: t } => ty(t, at.word, at.off, at.width, out),
            Lay::Wide { ty: t, .. } | Lay::Sparse { ty: t, .. } => (!has(t)).then_some(()),
            Lay::Set { .. } => Some(()),
            Lay::Map(m) => items(m).into_iter().try_for_each(|x| lay(x, out)),
            Lay::Dom { dom, vals, .. } => {
                if has(&dom.val) {
                    for p in vals {
                        ty(&dom.val, p.word, p.off, p.width, out)?;
                    }
                }
                Some(())
            }
        }
    }
    let mut out = Vec::new();
    for v in layout.vars() {
        if lay(&v.lay, &mut out).is_none() {
            if std::env::var_os("WARPSPEC_ARENA_PATH").is_some_and(|v| !v.is_empty() && v != "0") {
                eprintln!("arena path: the handles inside {} are not placed", v.name);
            }
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// `n` overflow events, which carry no state
fn emit_overflows(emit: EmitSuccessor, user: *mut c_void, n: u64) {
    for _ in 0..n {
        // SAFETY: the ABI's emit contract; an overflow carries no state
        unsafe { emit(user, SUCC_OVERFLOW, std::ptr::null()) };
    }
}

/// The model's slot functions, compiled on the first call, or `None` when the model has none
fn traced(m: &JitModel) -> Option<&TracedModel> {
    m.traced
        .get_or_init(|| {
            // the first trace asks from a search or trace thread, whose stack a large model
            // overflows as it would the main thread's
            on_big_stack(|| {
                TracedModel::compile_with(&m.module, &m.hosts).map_err(|e| eyre!("{e}"))
            })
            .ok()
        })
        .as_ref()
}

unsafe extern "C" fn traced_successors(
    ctx: *mut c_void,
    s: *const u64,
    emit: EmitTraced,
    user: *mut c_void,
) -> u32 {
    let m = model(ctx);
    // a model without the slot functions, which no generator writes, fails the trace
    let Some(traced) = traced(m) else {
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
    let Some(traced) = traced(m) else {
        return 0;
    };
    // SAFETY: the ABI passes one state
    let st = unsafe { state(m, s) };
    // a sequence a pruned successor's slot cut short leaves the encoding too, as the search
    // counts it
    let slot = traced.overflow_slot(st).or_else(|| {
        let mut first = None;
        traced.traced_pruned(st, &mut |k, code, _| {
            if code == PRUNED_TRUNCATED {
                first.get_or_insert(k);
            }
        });
        first
    });
    slot.map_or(0, |k| k + 1)
}

unsafe extern "C" fn overflow_fault(ctx: *mut c_void, s: *const u64) -> u32 {
    let m = model(ctx);
    // without `fault` the overflow's kind goes untold, as the ABI allows
    let Some(traced) = traced(m) else {
        return 0;
    };
    // SAFETY: the ABI passes one state
    let st = unsafe { state(m, s) };
    traced.overflow_fault(st).unwrap_or(0)
}

unsafe extern "C" fn traced_pruned(
    ctx: *mut c_void,
    s: *const u64,
    emit: EmitPruned,
    user: *mut c_void,
) -> u32 {
    let m = model(ctx);
    let Some(traced) = traced(m) else {
        return 1;
    };
    // SAFETY: the ABI passes one state
    let st = unsafe { state(m, s) };
    traced.traced_pruned(st, &mut |slot, code, it| {
        // SAFETY: the ABI's emit contract
        unsafe { emit(user, slot, code, it.as_ptr(), it.len()) }
    });
    0
}

/// Hands a trace decoder's visitor calls to the ABI's visitor
struct VisitSink<'a> {
    v: &'a ValueVisitor,
    user: *mut c_void,
}

impl VisitSink<'_> {
    fn op(&self, op: &VisitOp) {
        // SAFETY: the visitor's callbacks take what the ABI says
        unsafe {
            match op {
                VisitOp::Int(i) => (self.v.int)(self.user, *i),
                VisitOp::Bool(b) => (self.v.boolean)(self.user, *b),
                VisitOp::String(s) => (self.v.string)(self.user, str_ref(s)),
                VisitOp::ModelValue(s) => (self.v.model_value)(self.user, str_ref(s)),
                VisitOp::Open(k) => (self.v.open)(self.user, *k),
                VisitOp::Field(s) => (self.v.field)(self.user, str_ref(s)),
                VisitOp::Close => (self.v.close)(self.user),
            }
        }
    }
}

unsafe extern "C" fn decode_pruned_var(
    ctx: *mut c_void,
    s: *const u64,
    slot: u32,
    it: *const u64,
    it_len: usize,
    var: usize,
    v: *const ValueVisitor,
    user: *mut c_void,
) -> u32 {
    let m = model(ctx);
    let Ok(decoder) = &m.pruned_trace else {
        return 1;
    };
    // SAFETY: the ABI passes one state, `it_len` cursor words and a valid visitor
    let (st, it, v) = unsafe {
        (
            state(m, s),
            if it_len == 0 {
                &[][..]
            } else {
                std::slice::from_raw_parts(it, it_len)
            },
            &*v,
        )
    };
    let arena = m.hosts.arena.as_deref().map(JitArena);
    let host = arena.as_ref().map(|a| a as &dyn ArenaHost);
    match decoder.successor_var_in(st, slot, it, var, host) {
        Ok(ops) => {
            let sink = VisitSink { v, user };
            ops.iter().for_each(|op| sink.op(op));
            0
        }
        Err(_) => 1,
    }
}

unsafe extern "C" fn decode_init_pruned_var(
    ctx: *mut c_void,
    j: usize,
    var: usize,
    v: *const ValueVisitor,
    user: *mut c_void,
) -> u32 {
    let m = model(ctx);
    let Ok(decoder) = &m.pruned_trace else {
        return 1;
    };
    // SAFETY: the ABI passes a valid visitor
    let sink = VisitSink {
        v: unsafe { &*v },
        user,
    };
    // a variable the generator could not print visits nothing, as its Rust decoder does
    decoder.init_var(j, var).iter().for_each(|op| sink.op(op));
    0
}

type LiveStateAbi = unsafe extern "C" fn(*mut c_void, *const u64, bool, *mut u64) -> u32;
type LiveStepAbi = unsafe extern "C" fn(*mut c_void, *const u64, *const u64, bool, *mut u64) -> u32;
type InvariantFailedAbi = unsafe extern "C" fn(*mut c_void, *const u64, u32) -> u32;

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

type ActionFaultAbi = unsafe extern "C" fn(*mut c_void, *const u64, *const u64) -> u32;

unsafe extern "C" fn action_fault(ctx: *mut c_void, s: *const u64, t: *const u64) -> u32 {
    let m = model(ctx);
    let Some(live) = m._live.as_ref() else {
        return 0;
    };
    // SAFETY: the ABI passes two states of the model's width
    let (s, t) = unsafe { (state(m, s), state(m, t)) };
    live.step_fault(s, t)
}

/// Values a chunk's nursery holds past which its states' fingerprint images and invariant
/// temporaries are dropped after each evaluation rather than kept for the chunk's later states
const CHUNK_KEEPS: u32 = 1 << 16;

/// `f`, its interned temporaries in a scratch nursery when the model's fingerprints read
/// content hashes, so they never reach the shared arena
fn scratch<T>(m: &JitModel, f: impl FnOnce() -> T) -> T {
    if !m.scratch {
        return f();
    }
    let a = m
        .hosts
        .arena
        .as_deref()
        .expect("scratch only with an arena")
        .get();
    // in a chunk of a serialized frontier the state holds the chunk nursery's handles, so the
    // fingerprint's images and the invariants' temporaries go in that nursery as Next's do, and
    // the chunk's later states find them there, until the nursery holds `CHUNK_KEEPS` values:
    // under a large SYMMETRY group each state's images would take far more than its own, so
    // past that they go in a scratch nursery on top, which still finds the chunk's values
    if warpspec_intern::nursery::in_serial_chunk()
        && warpspec_intern::nursery::len() < meas_chunk_keeps()
    {
        warpspec_intern::nursery::enter(a);
        let r = f();
        warpspec_intern::nursery::leave();
        return r;
    }
    let tok = warpspec_intern::nursery::scratch_begin(a);
    let r = f();
    warpspec_intern::nursery::scratch_end(tok);
    r
}

unsafe extern "C" fn invariants_hold(ctx: *mut c_void, s: *const u64) -> u32 {
    let m = model(ctx);
    // SAFETY: the ABI passes one state
    scratch(m, || unsafe { (m.entry.invariants_hold)(s) })
}

unsafe extern "C" fn invariant_failed(ctx: *mut c_void, s: *const u64, k: u32) -> u32 {
    let f = model(ctx)
        .entry
        .invariant_failed
        .expect("the table has invariant_failed only with the entry point");
    // SAFETY: the ABI passes one state
    unsafe { f(s, k) }
}

unsafe extern "C" fn fingerprint(ctx: *mut c_void, s: *const u64) -> u64 {
    let m = model(ctx);
    // SAFETY: the ABI passes one state
    scratch(m, || unsafe { (m.entry.fingerprint)(s) })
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
    let decoded = match m.hosts.arena.as_deref() {
        Some(a) => m
            .layout
            .decode_var_with(st, var, &|x| arena_val(a.get(), x)),
        None => m.layout.decode_var(st, var),
    };
    match decoded {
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
    on_big_stack(|| {
        let built = build(&src, &files.description, &desc)?;
        check_codes(&built.module)
        // `built` drops here, where dropping its module recurses as deeply as building it did
    })?;
    // everything the compile built is dropped, but glibc keeps the heap it grew to, which for a
    // large model is tens of GB this process would hold while the runner it waits on checks
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim only returns free memory to the system
    unsafe {
        libc::malloc_trim(0);
    }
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
    use warpspec_trace::layout::{Dom, Field, Lay, Layout, Map, Pos, Ty, Var, VarField};
    use warpspec_trace::value::Val;

    use super::nursery_sites;

    fn at(word: usize, off: u32, width: u32) -> Pos {
        Pos { word, off, width }
    }

    fn layout(words: usize, vars: Vec<(&str, Lay)>, univs: Vec<Vec<Val>>) -> Layout {
        let vars = vars
            .into_iter()
            .map(|(n, lay)| Var {
                name: n.into(),
                lay,
            })
            .collect();
        Layout::new(words, vars, Vec::new(), univs).expect("a valid layout")
    }

    fn leaf(word: usize, off: u32, width: u32, ty: Ty) -> Lay {
        Lay::Leaf {
            at: at(word, off, width),
            ty,
        }
    }

    fn sites(l: &Layout) -> Option<Vec<(usize, u32)>> {
        nursery_sites(l, true, false)
    }

    /// `[kind |-> 0, n |-> 0..7]` or `[kind |-> 1, v |-> a handle]`: a 1-bit kind, then n's 3
    /// bits, then v's 32, so v is a site only in kind 1, zero bits in kind 0
    fn kinds() -> Ty {
        Ty::Var {
            tag_bits: 1,
            fields: vec![
                VarField {
                    name: "n".into(),
                    shapes: vec![0],
                    bits: 3,
                    ty: Ty::Int { lo: 0 },
                },
                VarField {
                    name: "v".into(),
                    shapes: vec![1],
                    bits: 32,
                    ty: Ty::Handle,
                },
            ],
            atoms: Vec::new(),
        }
    }

    /// Handles inside values each get a site at the bits the generator packs them in: a
    /// sequence's element (zero bits past its length), a record kind's field the other kind
    /// lacks (zero bits there), a record's member in one leaf and in a leaf of its own, and a
    /// varying-domain function's values (zero bits outside its domain)
    #[test]
    fn sites_are_placed_inside_nested_and_conditional_values() {
        let keys = vec![Val::Model("a".into()), Val::Model("b".into())];
        let l = layout(
            5,
            vec![
                ("h", leaf(0, 32, 32, Ty::Handle)),
                // <<>> or <<h>>: a 1-bit length, then the element
                (
                    "q",
                    leaf(
                        1,
                        0,
                        33,
                        Ty::Seq {
                            elem: Box::new(Ty::Handle),
                            cap: 1,
                            len_bits: 1,
                            elem_bits: 32,
                        },
                    ),
                ),
                ("m", leaf(2, 0, 36, kinds())),
                (
                    "r",
                    Lay::Map(Map::Rec(vec![
                        (
                            "a".into(),
                            leaf(
                                3,
                                0,
                                33,
                                Ty::Map(Map::Rec(vec![
                                    (
                                        "x".into(),
                                        Field {
                                            bits: 1,
                                            ty: Ty::Bool,
                                        },
                                    ),
                                    (
                                        "y".into(),
                                        Field {
                                            bits: 32,
                                            ty: Ty::Handle,
                                        },
                                    ),
                                ])),
                            ),
                        ),
                        ("b".into(), leaf(1, 40, 1, Ty::Bool)),
                    ])),
                ),
                (
                    "f",
                    Lay::Dom {
                        dom: Dom {
                            univ: 0,
                            names: vec![false, false],
                            val: Ty::Handle,
                        },
                        chunks: vec![at(3, 40, 2)],
                        vals: vec![at(4, 0, 32), at(4, 32, 32)],
                    },
                ),
            ],
            vec![keys],
        );
        assert_eq!(
            sites(&l),
            Some(vec![(0, 32), (1, 1), (2, 4), (3, 1), (4, 0), (4, 32)])
        );
    }

    /// The nursery stays off for a handle the walk cannot place, one in a sparse set or in a
    /// varying-domain function inside a leaf, and for a model without handles, without an
    /// arena, or that calls the checker's runtime
    #[test]
    fn sites_refuse_what_the_walk_cannot_place() {
        let univ = vec![vec![Val::Int(1), Val::Int(2)]];
        let sparse = layout(
            2,
            vec![(
                "s",
                Lay::Sparse {
                    count: at(0, 0, 2),
                    slots: vec![at(0, 2, 32), at(1, 0, 32)],
                    key: Vec::new(),
                    ty: Ty::Handle,
                },
            )],
            Vec::new(),
        );
        assert_eq!(sites(&sparse), None);
        let dom = layout(
            1,
            vec![(
                "d",
                leaf(
                    0,
                    0,
                    64,
                    Ty::Dom(Dom {
                        univ: 0,
                        names: vec![false, false],
                        val: Box::new(Field {
                            bits: 32,
                            ty: Ty::Handle,
                        }),
                    }),
                ),
            )],
            univ.clone(),
        );
        assert_eq!(sites(&dom), None);
        let plain = layout(1, vec![("x", leaf(0, 0, 3, Ty::Int { lo: 0 }))], Vec::new());
        assert_eq!(sites(&plain), None);
        let one = layout(1, vec![("h", leaf(0, 0, 32, Ty::Handle))], Vec::new());
        assert_eq!(sites(&one), Some(vec![(0, 0)]));
        assert_eq!(nursery_sites(&one, false, false), None);
        assert_eq!(nursery_sites(&one, true, true), None);
    }

    /// The content fingerprint's site table reads back as the generator writes it, and site
    /// lists compare as sets
    #[test]
    fn the_fingerprint_site_table_reads_back() {
        let src = "x\nconst CFP_N: usize = 3;\nconst CFP_SITE: [(u32, u32, u32, u32); 3] = [(0, 0, 0, 0), (1, 1, 0, 1), (2, 1, 0, 0)];\n";
        let c = super::cfp_sites(src).expect("a table");
        assert_eq!(c, vec![(0, 0), (1, 1), (2, 1)]);
        assert!(super::same_sites(&c, &[(2, 1), (0, 0), (1, 1)]));
        assert!(!super::same_sites(&c, &[(0, 0), (1, 1)]));
        assert_eq!(super::cfp_sites("no table"), None);
    }

    /// A full shared arena stops promotion at the first successor whose values it cannot take,
    /// the successors before it promoted, and the buffer counts that one and those after it as
    /// overflows met there, as Next's own interning overflowed on a full arena before the
    /// nursery
    #[test]
    fn a_full_shared_arena_overflows_the_successors_it_cannot_take() {
        use warpspec_intern::{ArenaConfig, InternArena, nursery};

        // FALSE, TRUE, <<>> and {} take four of the six
        let a = InternArena::with_config(ArenaConfig {
            shard_bits: 0,
            shard_capacity: 6,
        });
        let mut states: Vec<u64> = Vec::new();
        std::thread::scope(|sc| {
            sc.spawn(|| {
                nursery::enter(&a);
                for i in 0..4 {
                    let h = a.intern_int(100 + i).unwrap();
                    assert!(h.raw() & nursery::TAG != 0);
                    states.push(u64::from(h.raw()) << 8 | 0x5a);
                }
                nursery::leave();
                let sites = [(0usize, 8u32)];
                assert_eq!(super::promote_all(&a, &sites, 1, &mut states), Err(2));
                for (i, &s) in states[..2].iter().enumerate() {
                    let h = warpspec_intern::Handle::from_raw((s >> 8) as u32);
                    assert!(h.raw() & nursery::TAG == 0 && s & 0xff == 0x5a);
                    assert_eq!(a.intern_int(100 + i as i64), Ok(h));
                }
            });
        });

        let mut buf = warpspec_cranelift::StateBuf::new(1);
        for s in &states {
            buf.push(&[*s]);
        }
        buf.overflow_from(2);
        assert_eq!(
            (buf.len(), buf.overflow_count(), buf.overflow_at()),
            (2, 2, Some(2))
        );
        // an overflow the compiled code met first stays where it was
        let mut buf = warpspec_cranelift::StateBuf::new(1);
        buf.push(&[1]);
        buf.overflow();
        buf.push(&[2]);
        buf.push(&[3]);
        buf.overflow_from(1);
        assert_eq!(
            (buf.len(), buf.overflow_count(), buf.overflow_at()),
            (1, 3, Some(1))
        );
    }

    /// A state written out and read back on another thread, into its nursery: the bits outside
    /// the handle sites as they were, each site's value the same again (by content, under the
    /// reading nursery's own handle), and an absent site, zero bits as a sequence past its
    /// length leaves it, zero again
    #[test]
    fn a_serialized_state_reads_back_its_nested_and_absent_sites() {
        use tla_gpu_host::serial::StateSerial;
        use warpspec_intern::{DynVal, Handle, nursery};

        let arena: &'static std::sync::Arc<warpspec_cranelift::Arena> = Box::leak(Box::new(
            warpspec_cranelift::Arena::new(&warpspec_lir::ir::Intern::default()),
        ));
        let a = arena.get();
        // word 0: bits 0..32, then a handle; word 1: a 1-bit length, the handle of a sequence's
        // one element when the length is 1, and a bit above it
        let sites: &'static [(usize, u32)] = &[(0, 32), (1, 1)];
        let keep = vec![0xffff_ffff, !(0xffff_ffffu64 << 1)];
        let z = super::JitSerial {
            arena,
            sites,
            words: 2,
            keep,
        };
        nursery::enter(a);
        let v = a
            .intern(&DynVal::Set(vec![
                DynVal::Str("x".into()),
                DynVal::Str("y".into()),
            ]))
            .unwrap();
        let w = a
            .intern(&DynVal::Record(vec![
                ("k".into(), DynVal::Bool(true)),
                ("s".into(), DynVal::Seq(vec![DynVal::Int(-7)])),
            ]))
            .unwrap();
        nursery::leave();
        assert!(v.raw() & nursery::TAG != 0 && w.raw() & nursery::TAG != 0);
        let (dv, dw) = (a.decode(v), a.decode(w));
        let full = [
            0x1234_5678 | u64::from(v.raw()) << 32,
            1 | u64::from(w.raw()) << 1 | 1 << 40,
        ];
        let empty = [u64::from(v.raw()) << 32, 1 << 40];
        let recs: Vec<Vec<u8>> = [full, empty]
            .iter()
            .map(|s| {
                let mut r = Vec::new();
                z.encode(s, &mut r);
                r
            })
            .collect();
        nursery::reset();
        std::thread::spawn(move || {
            nursery::chunk_begin_serial();
            let site = |s: &[u64], k: usize| Handle::from_raw((s[sites[k].0] >> sites[k].1) as u32);
            let mut s = [0u64; 2];
            z.decode(&recs[0], &mut s);
            assert_eq!(s[0] & 0xffff_ffff, 0x1234_5678);
            assert_eq!(s[1] & !(0xffff_ffffu64 << 1), 1 | 1 << 40);
            assert_eq!(a.decode(site(&s, 0)), dv);
            assert_eq!(a.decode(site(&s, 1)), dw);
            let mut e = [0u64; 2];
            z.decode(&recs[1], &mut e);
            assert_eq!(e[1], 1 << 40);
            // the same value is the same handle within the reading nursery
            assert_eq!(site(&e, 0), site(&s, 0));
            nursery::chunk_end();
        })
        .join()
        .expect("the reading thread");
    }
}

/// proto measurement, not for upstream: under `WARPSPEC_ARENA_MEM`, one `arena-mem` line a
/// level with what the shared arena and the nurseries take
mod meas_glue {
    use std::sync::OnceLock;

    use warpspec_cranelift::Arena;

    static ARENA: OnceLock<&'static Arena> = OnceLock::new();

    pub(super) fn setup(arena: Option<&'static Arena>) {
        if std::env::var_os("WARPSPEC_ARENA_MEM").is_none_or(|v| v.is_empty()) {
            return;
        }
        if let Some(a) = arena {
            let _ = ARENA.set(a);
        }
        let _ = tla_gpu_host::meas::HOOK.set(level);
    }

    fn level(l: &tla_gpu_host::meas::Level) {
        let m = ARENA.get().map(|a| a.get().mem()).unwrap_or_default();
        let n = super::nursery_totals();
        eprintln!(
            "arena-mem depth={} distinct={} generated={} width={} rss={} table={} hot={} frontier={} values={} buckets={} entries={} payload={} index={} arena={} nursery_now={} nursery_peak={} nursery_made={} promoted={} resets={} nursery_bytes={}",
            l.depth,
            l.distinct,
            l.generated,
            l.width,
            tla_gpu_host::meas::rss(),
            l.table_bytes,
            l.hot_bytes,
            l.frontier_bytes,
            m.values,
            m.bucket_bytes,
            m.entry_bytes,
            m.payload_bytes,
            m.index_bytes,
            m.total(),
            n.0,
            n.1,
            n.2,
            n.3,
            n.4,
            n.5
        );
    }
}

/// The nurseries' totals, for the measurement
fn nursery_totals() -> (u64, u64, u64, u64, u64, u64) {
    warpspec_intern::nursery::totals()
}

/// proto measurement: `CHUNK_KEEPS`, or `WARPSPEC_CHUNK_KEEPS`
fn meas_chunk_keeps() -> u32 {
    static K: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *K.get_or_init(|| std::env::var("WARPSPEC_CHUNK_KEEPS").ok().and_then(|v| v.parse().ok()).unwrap_or(CHUNK_KEEPS))
}

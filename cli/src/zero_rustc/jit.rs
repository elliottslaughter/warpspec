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
    // proto-arena-stats: on before the arena first interns anything
    let stats_on = std::env::var_os("WARPSPEC_ARENA_STATS").is_some_and(|p| !p.is_empty());
    if stats_on {
        warpspec_intern::stats::enable();
    }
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
    }));
    let stats = stats_on && jit.hosts.arena.is_some() && stats_glue::setup(jit);
    let vt: &'static ModelVTable = Box::leak(Box::new(ModelVTable {
        abi_version: ABI_VERSION,
        meta: abi_meta,
        ctx: std::ptr::from_ref(jit).cast_mut().cast(),
        init: Some(init),
        successors: Some(if stats { stats_glue::successors as SuccessorsAbi } else { successors }),
        traced_successors: Some(traced_successors),
        invariants_hold: Some(if stats { stats_glue::invariants_hold as InvariantsAbi } else { invariants_hold }),
        decode_var: Some(decode_var),
        fingerprint: Some(if stats { stats_glue::fingerprint as FingerprintAbi } else { fingerprint }),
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
        // SAFETY: the ABI passes one state, which is not the buffer's; the compiled code
        // keeps the sink's contract, and `finish` follows the call
        unsafe {
            (m.entry.successors)(s, buf.sink());
            buf.finish();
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
    0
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

unsafe extern "C" fn invariants_hold(ctx: *mut c_void, s: *const u64) -> u32 {
    // SAFETY: the ABI passes one state
    unsafe { (model(ctx).entry.invariants_hold)(s) }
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

type SuccessorsAbi = unsafe extern "C" fn(*mut c_void, *const u64, EmitSuccessor, *mut c_void) -> u32;
type InvariantsAbi = unsafe extern "C" fn(*mut c_void, *const u64) -> u32;
type FingerprintAbi = unsafe extern "C" fn(*mut c_void, *const u64) -> u64;

/// proto-arena-stats, not for upstream: under `WARPSPEC_ARENA_STATS=<file>` the table's
/// successors, fingerprint and invariants are wrapped to tag the arena's inserts with the phase
/// that made them and to mark what each generated successor holds, and the plain CPU search
/// writes one JSON line a level to the file (`warpspec_intern::stats::level`).
/// `WARPSPEC_ARENA_STATS_MAXDEPTH` ends the run after that depth's report, and
/// `WARPSPEC_ARENA_STATS_SAMPLE` caps the states a report serializes (default 131072)
mod stats_glue {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::io::Write as _;
    use std::sync::{Mutex, OnceLock};

    use tla_gpu_host::arena_stats::{HOOK, LevelCtx, zstd_size};
    use tla_gpu_host::model_abi::{EmitSuccessor, SUCC_KEPT};
    use warpspec_intern::stats;
    use warpspec_intern::InternArena;
    use warpspec_trace::Val;
    use warpspec_trace::layout::{Lay, Ty};

    use super::JitModel;

    struct Glue {
        jit: &'static JitModel,
        /// (word, bit offset) of each handle in a state, and its variable
        pos: Vec<(usize, u32)>,
        vars: Vec<String>,
        out: Mutex<std::fs::File>,
        max_depth: u64,
        sample: u64,
    }

    static GLUE: OnceLock<Glue> = OnceLock::new();

    fn arena(g: &Glue) -> &InternArena {
        g.jit.hosts.arena.as_deref().expect("arena stats only with an arena").get()
    }

    fn ty_has(t: &Ty) -> bool {
        match t {
            Ty::Handle => true,
            Ty::Seq { elem, .. } => ty_has(elem),
            Ty::Var { fields, .. } => fields.iter().any(|f| ty_has(&f.ty)),
            Ty::Map(m) => lay_items(m).iter().any(|f| ty_has(&f.ty)),
            Ty::Dom(d) => ty_has(&d.val.ty),
            _ => false,
        }
    }

    fn lay_items<T>(m: &warpspec_trace::layout::Map<T>) -> Vec<&T> {
        use warpspec_trace::layout::Map;
        match m {
            Map::Seq(xs) => xs.iter().collect(),
            Map::Rec(xs) => xs.iter().map(|(_, x)| x).collect(),
            Map::Fun(xs) => xs.iter().map(|(_, x)| x).collect(),
        }
    }

    fn lay_has(l: &Lay) -> bool {
        match l {
            Lay::Leaf { ty, .. } | Lay::Wide { ty, .. } | Lay::Sparse { ty, .. } => ty_has(ty),
            Lay::Set { .. } => false,
            Lay::Map(m) => lay_items(m).iter().any(|x| lay_has(x)),
            Lay::Dom { dom, .. } => ty_has(&dom.val),
        }
    }

    /// Arms the instrumentation for `jit`'s arena; whether it is on
    pub(super) fn setup(jit: &'static JitModel) -> bool {
        let mut pos = Vec::new();
        let mut vars = Vec::new();
        for v in jit.layout.vars() {
            match &v.lay {
                Lay::Leaf { at, ty: Ty::Handle } if at.width == 32 => {
                    pos.push((at.word, at.off));
                    vars.push(v.name.clone());
                }
                l if lay_has(l) => eprintln!("arena stats: the handles inside {} are not tracked", v.name),
                _ => {}
            }
        }
        let path = std::env::var_os("WARPSPEC_ARENA_STATS").expect("set");
        let out = match std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("arena stats: open {}: {e}", path.to_string_lossy());
                return false;
            }
        };
        let num = |k: &str, d: u64| std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(d);
        let a = jit.hosts.arena.as_deref().expect("checked");
        let prev = stats::set_phase(stats::PH_SEED);
        let seeded = a.get();
        stats::set_phase(prev);
        stats::note_seed(seeded);
        eprintln!(
            "arena stats: handles {vars:?} at {pos:?}, seed {} values, {} strings; writing {}",
            seeded.len(),
            seeded.str_count(),
            path.to_string_lossy()
        );
        if GLUE
            .set(Glue {
                jit,
                pos,
                vars,
                out: Mutex::new(out),
                max_depth: num("WARPSPEC_ARENA_STATS_MAXDEPTH", u64::MAX),
                sample: num("WARPSPEC_ARENA_STATS_SAMPLE", 131072),
            })
            .is_err()
        {
            return false;
        }
        HOOK.set(level).is_ok()
    }

    fn handles(g: &Glue, s: &[u64], out: &mut [u32; 16]) -> usize {
        for (j, &(w, off)) in g.pos.iter().enumerate().take(16) {
            out[j] = (s[w] >> off) as u32;
        }
        g.pos.len().min(16)
    }

    struct Wrap {
        emit: EmitSuccessor,
        user: *mut c_void,
        parent: *const u64,
    }

    unsafe extern "C" fn emit(user: *mut c_void, kind: u32, t: *const u64) {
        // SAFETY: `user` is the Wrap `successors` below passes, alive for its call
        let w = unsafe { &*(user as *const Wrap) };
        if kind == SUCC_KEPT
            && !t.is_null()
            && let Some(g) = GLUE.get()
        {
            // SAFETY: the parent and the successor are states of the model
            let (ps, cs) = unsafe {
                (std::slice::from_raw_parts(w.parent, g.jit.words), std::slice::from_raw_parts(t, g.jit.words))
            };
            let (mut hp, mut hc) = ([0u32; 16], [0u32; 16]);
            let n = handles(g, ps, &mut hp);
            handles(g, cs, &mut hc);
            stats::on_successor(arena(g), &hp[..n], &hc[..n]);
        }
        // SAFETY: the host's emit, with the arguments it was given
        unsafe { (w.emit)(w.user, kind, t) }
    }

    pub(super) unsafe extern "C" fn successors(
        ctx: *mut c_void,
        s: *const u64,
        e: EmitSuccessor,
        user: *mut c_void,
    ) -> u32 {
        let w = Wrap { emit: e, user, parent: s };
        let prev = stats::set_phase(stats::PH_SUCC);
        // SAFETY: the ABI's contract, passed on, with our emit around the host's
        let r = unsafe { super::successors(ctx, s, emit, (&w as *const Wrap).cast_mut().cast()) };
        stats::set_phase(prev);
        r
    }

    pub(super) unsafe extern "C" fn fingerprint(ctx: *mut c_void, s: *const u64) -> u64 {
        let prev = stats::set_phase(stats::PH_FP);
        // SAFETY: passed on
        let r = unsafe { super::fingerprint(ctx, s) };
        stats::set_phase(prev);
        r
    }

    pub(super) unsafe extern "C" fn invariants_hold(ctx: *mut c_void, s: *const u64) -> u32 {
        let prev = stats::set_phase(stats::PH_INV);
        // SAFETY: passed on
        let r = unsafe { super::invariants_hold(ctx, s) };
        stats::set_phase(prev);
        r
    }

    fn level(ctx: &LevelCtx<'_>) {
        let Some(g) = GLUE.get() else { return };
        let a = arena(g);
        let pos = &g.pos;
        if ctx.depth == 1 {
            // the handles' places against the layout's own decoder, on the first level
            let (mut ok, mut bad) = (0u64, 0u64);
            (ctx.each_state)(&mut |_, s| {
                let seen = RefCell::new(Vec::new());
                let n = g.jit.layout.vars().len();
                for i in 0..n {
                    g.jit.layout.decode_var_with(s, i, &|h| {
                        seen.borrow_mut().push(h);
                        Val::Bool(false)
                    });
                }
                let mut want = seen.into_inner();
                let mut got: Vec<u32> = pos.iter().map(|&(w, off)| (s[w] >> off) as u32).collect();
                want.sort_unstable();
                got.sort_unstable();
                if want == got { ok += 1 } else { bad += 1 }
            });
            eprintln!("arena stats: handle places checked on {ok} initial states, {bad} disagree");
        }
        let each = |f: &mut dyn FnMut(usize, &[u32], &[u64])| {
            let mut hs: Vec<u32> = Vec::with_capacity(pos.len());
            (ctx.each_state)(&mut |b, s| {
                hs.clear();
                hs.extend(pos.iter().map(|&(w, off)| (s[w] >> off) as u32));
                f(b, &hs, s);
            });
        };
        let line = stats::level(
            a,
            &stats::LevelIn {
                depth: ctx.depth,
                distinct: ctx.distinct,
                generated: ctx.generated,
                width: ctx.width,
                table_bytes: ctx.table_bytes,
                hot_bytes: ctx.hot_bytes,
                frontier_bytes: ctx.frontier_bytes,
                threads: ctx.threads,
                words: g.jit.words,
                vars: &g.vars,
                handle_pos: pos,
                each: &each,
                zstd: &zstd_size,
                sample_states: g.sample,
            },
        );
        {
            let mut f = g.out.lock().unwrap_or_else(|e| e.into_inner());
            let _ = writeln!(f, "{line}");
            let _ = f.flush();
        }
        eprintln!("arena stats: depth {} reported", ctx.depth);
        if ctx.depth >= g.max_depth {
            eprintln!("arena stats: stopping after depth {}", ctx.depth);
            std::process::exit(0);
        }
    }
}

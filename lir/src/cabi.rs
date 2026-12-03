//! A lowered model as a model library: C99 that a C compiler builds into a shared library the
//! CPU runner loads through the model ABI (host/src/model_abi.rs, version 6), so checking it
//! runs no rustc
//!
//! [`lower_library`] writes the ABI's declarations (host/include/model_abi.h), the model in
//! [`Dialect::C`], the state layout's decoder ([`Layout::c_decoder`]) and the glue that
//! exports `warpspec_model_vtable`: the names, Init's states, the liveness pass's tables when
//! the PROPERTIES need one, and a callback per entry point.
//! The model's sink counts what Next generates; the glue turns those counts into one ABI
//! event per generated successor, as the runner counts them

use std::fmt::Write as _;

use warpspec_trace::Layout;

use crate::gpu::{Blocker, Kind};
use crate::meta::{LiveMeta, Liveness};
use crate::{Dialect, Lowered};

/// The widest state, in 64-bit words, the model ABI's drivers run (`MAX_WORDS` there)
const ABI_MAX_WORDS: usize = 64;

/// The model ABI's C declarations, the runner's own header
const ABI_HEADER: &str = include_str!("../../host/include/model_abi.h");

/// The glue after the model, the decoder and the tables: the callbacks and the entry point
const GLUE: &str = r#"
/* the model's sink reports kept successors as they come and counts the rest; an overflow
   the sink counted since the last kept one goes out before the next, so each is in order */
typedef struct {
    ws_emit_successor emit;
    void *user;
    const ws_sink *sink;
    uint32_t sent;
} ws_abi_events;

static void ws_abi_overflows(ws_abi_events *e) {
    for (; e->sent < e->sink->overflow; e->sent++) {
        e->emit(e->user, WS_SUCC_OVERFLOW, NULL);
    }
}

static void ws_abi_kept(void *user, const uint64_t *t) {
    ws_abi_events *e = (ws_abi_events *)user;
    ws_abi_overflows(e);
    e->emit(e->user, WS_SUCC_KEPT, t);
}

static uint32_t ws_abi_init(void *ctx, ws_emit_state emit, void *user) {
    size_t i;
    (void)ctx;
    for (i = 0; i < WS_INIT_STATES; i++) {
        emit(user, ws_abi_init_states + i * WS_WORDS);
    }
    return 0;
}

static uint32_t ws_abi_successors(void *ctx, const uint64_t *s, ws_emit_successor emit, void *user) {
    ws_abi_events e;
    ws_sink k;
    uint64_t rest;
    (void)ctx;
    e.emit = emit;
    e.user = user;
    e.sink = &k;
    e.sent = 0;
    k.emit = ws_abi_kept;
    k.user = &e;
    k.generated = 0;
    k.kept = 0;
    k.overflow = 0;
    (void)ws_successors(s, &k);
    /* every successor Next generated is one event: the kept ones and the overflows went out
       above, and the CONSTRAINT pruned the others */
    ws_abi_overflows(&e);
    rest = k.generated > k.kept + k.overflow ? k.generated - k.kept - k.overflow : 0;
    for (; rest > 0; rest--) {
        emit(user, WS_SUCC_CONSTRAINED, NULL);
    }
    return 0;
}

static uint32_t ws_abi_traced(void *ctx, const uint64_t *s, ws_emit_traced emit, void *user) {
    (void)ctx;
    ws_traced_successors(s, emit, user);
    return 0;
}

static uint32_t ws_abi_overflow_slot(void *ctx, const uint64_t *s) {
    (void)ctx;
    return ws_overflow_slot(s);
}

static uint32_t ws_abi_invariants(void *ctx, const uint64_t *s) {
    (void)ctx;
    return ws_invariants_hold(s);
}

static uint64_t ws_abi_fingerprint(void *ctx, const uint64_t *s) {
    (void)ctx;
    return ws_fingerprint(s);
}

static uint32_t ws_abi_decode(void *ctx, const uint64_t *s, size_t var, const ws_value_visitor *v, void *user) {
    (void)ctx;
    return ws_decode_var(s, var, v, user);
}

"#;

/// The liveness callbacks of a model whose atoms lowered, after the glue
const LIVE_GLUE: &str = r#"
static uint32_t ws_abi_live_state(void *ctx, const uint64_t *s, bool init, uint64_t *out) {
    (void)ctx;
    return ws_live_state(s, init, out);
}

static uint32_t ws_abi_live_step(void *ctx, const uint64_t *s, const uint64_t *t, bool real, uint64_t *out) {
    (void)ctx;
    return ws_live_step(s, t, real, out);
}
"#;

/// What the C code of a model that checks pruned states starts with: a library built from it
/// would pass a violation only a pruned state shows
pub const PRUNED_CHECKS_ERROR: &str = "#error \"the model checks the states CONSTRAINT or ACTION_CONSTRAINT prunes, which the C lowering skips\"\n";

/// The callback that checks one invariant alone, after the glue
const INVARIANT_FAILED_GLUE: &str = r#"
static uint32_t ws_abi_invariant_failed(void *ctx, const uint64_t *s, uint32_t k) {
    (void)ctx;
    return ws_invariant_failed(s, k);
}
"#;

/// The table and the entry point, with the liveness callbacks `live` names, the runtime
/// table `runtime` names and the one-invariant check `invariant_failed` names (`NULL`
/// without each)
fn vtable(
    live: Option<(&str, &str)>,
    runtime: Option<&str>,
    invariant_failed: Option<&str>,
) -> String {
    let (state, step) = live.unwrap_or(("NULL", "NULL"));
    let runtime = runtime.unwrap_or("NULL");
    let invariant_failed = invariant_failed.unwrap_or("NULL");
    format!(
        r#"
static const ws_model_vtable ws_abi_vtable = {{
    WS_ABI_VERSION,
    &ws_abi_meta,
    NULL,
    ws_abi_init,
    ws_abi_successors,
    ws_abi_traced,
    ws_abi_invariants,
    ws_abi_decode,
    ws_abi_fingerprint,
    NULL,
    {state},
    {step},
    ws_abi_overflow_slot,
    {runtime},
    /* the C lowering refuses a model that checks pruned states */
    NULL,
    {invariant_failed},
}};

WS_EXPORT const ws_model_vtable *warpspec_model_vtable(void) {{
    return &ws_abi_vtable;
}}
"#
    )
}

/// A C string initializer `{"...", len}` of `s`: every byte outside plain ASCII letters,
/// digits and a few safe marks as a three-digit octal escape, which no later character can
/// extend and no trigraph can start
fn c_str(s: &str) -> String {
    let mut lit = String::from("{\"");
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b" _-.,:;<>=+*/()[]{}|&^%$#@!~'".contains(&b) {
            lit.push(b as char);
        } else {
            write!(lit, "\\{b:03o}").unwrap();
        }
    }
    write!(lit, "\", {}}}", s.len()).unwrap();
    lit
}

/// `static const ws_str NAME[] = {...};`, or a null pointer for no names, which C99 cannot
/// declare as an empty array
fn names(out: &mut String, var: &str, names: &[String]) -> String {
    if names.is_empty() {
        return "NULL".into();
    }
    let items: Vec<String> = names.iter().map(|n| c_str(n)).collect();
    writeln!(
        out,
        "static const ws_str {var}[] = {{{}}};",
        items.join(", ")
    )
    .unwrap();
    var.into()
}

/// `static const uint32_t NAME[] = {...};` of `xs` and its slice initializer, or a null slice
/// for none, which C99 cannot declare as an empty array
fn u32s(out: &mut String, var: &str, xs: &[u32]) -> String {
    if xs.is_empty() {
        return "{NULL, 0}".into();
    }
    let items: Vec<String> = xs.iter().map(|x| format!("{x}u")).collect();
    writeln!(
        out,
        "static const uint32_t {var}[] = {{{}}};",
        items.join(", ")
    )
    .unwrap();
    format!("{{{var}, {}}}", xs.len())
}

/// `static const T NAME[] = {items};`, or a null pointer for no items
fn array(out: &mut String, ty: &str, var: &str, items: &[String]) -> String {
    if items.is_empty() {
        return "NULL".into();
    }
    writeln!(out, "static const {ty} {var}[] = {{{}}};", items.join(", ")).unwrap();
    var.into()
}

/// `ws_abi_liveness`, the liveness pass's tables as host/src/model_abi.rs `LivenessTables`
/// reads them, and the arrays it points into
fn live_tables(out: &mut String, l: &LiveMeta) {
    let atom_names = names(out, "ws_abi_atom_names", &l.atom_names);
    let fair: Vec<String> = l
        .fair
        .iter()
        .map(|f| format!("{{{}, {}u, {}u}}", f.strong, f.enabled, f.step))
        .collect();
    let fairness = array(out, "ws_fairness", "ws_abi_fairness", &fair);
    let props = |out: &mut String, var: &str, ps: &[(String, u32)]| {
        let items: Vec<String> = ps
            .iter()
            .map(|(p, a)| format!("{{{}, {a}u}}", c_str(p)))
            .collect();
        array(out, "ws_property_atom", var, &items)
    };
    let init = props(out, "ws_abi_live_init", &l.init);
    let action = props(out, "ws_abi_live_action", &l.action);
    let mut checks = Vec::new();
    for (c, check) in l.checks.iter().enumerate() {
        let mut nodes = Vec::new();
        for (n, node) in check.nodes.iter().enumerate() {
            let lits = u32s(out, &format!("ws_abi_c{c}_n{n}_lits"), &node.lits);
            let succ = u32s(out, &format!("ws_abi_c{c}_n{n}_succ"), &node.succ);
            nodes.push(format!("{{{}, {lits}, {succ}}}", node.init));
        }
        let nodes_var = array(
            out,
            "ws_tableau_node",
            &format!("ws_abi_c{c}_nodes"),
            &nodes,
        );
        let accept: Vec<String> = check
            .accept
            .iter()
            .enumerate()
            .map(|(a, set)| u32s(out, &format!("ws_abi_c{c}_a{a}"), set))
            .collect();
        let accept_var = array(out, "ws_u32_slice", &format!("ws_abi_c{c}_accept"), &accept);
        checks.push(format!(
            "{{{}, {nodes_var}, {}, {accept_var}, {}}}",
            c_str(&check.property),
            check.nodes.len(),
            check.accept.len()
        ));
    }
    let checks_var = array(out, "ws_liveness_check", "ws_abi_checks", &checks);
    writeln!(
        out,
        "static const ws_liveness_tables ws_abi_liveness = {{{}, {}, {atom_names}, {fairness}, {}, {init}, {}, {action}, {}, {checks_var}, {}}};",
        l.state_atoms,
        l.step_atoms,
        l.fair.len(),
        l.init.len(),
        l.action.len(),
        l.checks.len(),
    )
    .unwrap();
}

/// Lowers the generator's Rust model `src`, named `name` in reports, to a model library's C
/// source, decoding states as `layout` does; or gives what keeps it from the C backend
pub fn lower_library(src: &str, name: &str, layout: &Layout) -> Result<Lowered, Blocker> {
    // a model that checks pruned states still lowers, for its description and the Cranelift
    // JIT, which lowers the Rust model again with those checks; its C code skips them, so it
    // refuses to compile, and the metadata says so
    let low = crate::lower_model_skipping_pruned_checks(src, name, Dialect::C)?;
    let meta = low.meta;
    let refuse = |why: String| {
        Blocker::new(
            Kind::UnsupportedConstruct,
            why,
            "none in the spec: report it with the spec",
        )
    };
    // a liveness pass the library cannot run is never left out: the model goes to the rustc
    // runner, whose own `live` module runs it
    let live = match &meta.liveness {
        None => None,
        // the table carries the atom names without a length, so it must hold every one
        Some(Liveness::Lowered(l)) => match l.check() {
            Ok(()) => Some(l),
            Err(e) => return Err(refuse(format!("the liveness tables are inconsistent: {e}"))),
        },
        Some(Liveness::Unsupported(why)) => {
            return Err(Blocker::new(
                Kind::Liveness,
                format!("the C lowering cannot translate the liveness atoms: {why}"),
                "rerun with --skip-liveness to check safety only, leaving the liveness PROPERTIES unchecked",
            ));
        }
    };
    // the drivers instantiate the model ABI for 1 to 64 words (`host/src/model_abi.rs`)
    if meta.words > ABI_MAX_WORDS {
        return Err(Blocker::new(
            Kind::Capacity,
            format!(
                "a state of {} words, past the {ABI_MAX_WORDS} the model ABI's drivers hold",
                meta.words
            ),
            "narrow the state with bounds in TypeOK or a smaller --int-bits, or check it with the rustc runner",
        ));
    }
    if layout.words() != meta.words {
        return Err(refuse(format!(
            "a {}-word state layout for {}-word states",
            layout.words(),
            meta.words
        )));
    }
    // the runner reads an invariant code's flags at the ABI's bits
    if meta.inv_eval_error != 1 << 30 || meta.inv_overflow != 1 << 29 {
        return Err(refuse(format!(
            "invariant code flags {:#x} and {:#x}, not the model ABI's",
            meta.inv_eval_error, meta.inv_overflow
        )));
    }
    let n_init = meta.init_states();

    let mut out = String::from(
        "/* a model library for the warpspec runner, lowered from the generated Rust model by warpspec-lir */\n",
    );
    if meta.pruned_checks {
        out.push_str(PRUNED_CHECKS_ERROR);
    }
    out.push_str(ABI_HEADER);
    out.push('\n');
    out.push_str(&low.code);
    out.push('\n');
    out.push_str(&layout.c_decoder());
    out.push('\n');

    // a C array has at least one element
    let init: Vec<String> = if meta.init.is_empty() {
        vec!["0u".into()]
    } else {
        meta.init.iter().map(|w| format!("{w}ULL")).collect()
    };
    writeln!(out, "#define WS_INIT_STATES {n_init}u").unwrap();
    writeln!(
        out,
        "static const uint64_t ws_abi_init_states[] = {{{}}};",
        init.join(", ")
    )
    .unwrap();
    let vars: Vec<String> = layout.var_names().map(str::to_string).collect();
    let var_names = names(&mut out, "ws_abi_var_names", &vars);
    let slot_names = names(&mut out, "ws_abi_slot_names", layout.slot_names());
    let inv_names = names(&mut out, "ws_abi_invariant_names", &meta.invariant_names);
    let liveness = match live {
        Some(l) => {
            live_tables(&mut out, l);
            "&ws_abi_liveness"
        }
        None => "NULL",
    };
    writeln!(
        out,
        "static const ws_model_meta ws_abi_meta = {{WS_WORDS, {}, {}, {}, false, {}ULL, {var_names}, {}, {slot_names}, {}, {inv_names}, {}, {liveness}}};",
        c_str(name),
        meta.check_deadlock,
        meta.symmetry,
        meta.init_generated,
        vars.len(),
        layout.slot_names().len(),
        meta.invariant_names.len(),
    )
    .unwrap();
    // the runner installs its runtime, then replays what Init printed and set
    if let Some(rt) = meta.runtime {
        writeln!(
            out,
            "static void ws_abi_rt_install(void *ctx, const ws_runtime *runtime) {{\n    (void)ctx;\n    ws_rt = *runtime;\n}}\n\
             static void ws_abi_rt_start(void *ctx) {{\n    (void)ctx;\n    (void)m_rt_start();\n}}\n\
             static const ws_model_runtime ws_abi_runtime = {{ws_abi_rt_install, ws_abi_rt_start, {}}};",
            rt.one_worker
        )
        .unwrap();
    }
    let runtime = meta.runtime.map(|_| "&ws_abi_runtime");
    out.push_str(GLUE);
    let invariant_failed = crate::c99::invariant_failed(&low.module).then(|| {
        out.push_str(INVARIANT_FAILED_GLUE);
        "ws_abi_invariant_failed"
    });
    let live = live.map(|_| {
        out.push_str(LIVE_GLUE);
        ("ws_abi_live_state", "ws_abi_live_step")
    });
    out.push_str(&vtable(live, runtime, invariant_failed));
    Ok(Lowered {
        code: out,
        module: low.module,
        meta,
        live_off: None,
    })
}

//! A lowered model as a model library: C99 that a C compiler builds into a shared library the
//! CPU runner loads through the model ABI (host/src/model_abi.rs, version 1), so checking it
//! runs no rustc
//!
//! [`lower_library`] writes the ABI's declarations (host/include/model_abi.h), the model in
//! [`Dialect::C`], the state layout's decoder ([`Layout::c_decoder`]) and the glue that
//! exports `warpspec_model_vtable`: the names, Init's states and a callback per entry point.
//! The model's sink counts what Next generates; the glue turns those counts into one ABI
//! event per generated successor, as the runner counts them

use std::fmt::Write as _;

use warpspec_trace::Layout;

use crate::gpu::{Blocker, Kind};
use crate::{Dialect, Lowered};

/// The widest state, in 64-bit words, the model ABI's drivers run (`MAX_WORDS` there)
const ABI_MAX_WORDS: usize = 64;

/// The model ABI's C declarations, the runner's own header
const ABI_HEADER: &str = include_str!("../../host/include/model_abi.h");

/// The glue after the model, the decoder and the tables: the callbacks and the entry point
const GLUE: &str = r#"
/* the model's sink reports kept successors as they come and counts the rest */
typedef struct {
    ws_emit_successor emit;
    void *user;
} ws_abi_events;

static void ws_abi_kept(void *user, const uint64_t *t) {
    ws_abi_events *e = (ws_abi_events *)user;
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
    k.emit = ws_abi_kept;
    k.user = &e;
    k.generated = 0;
    k.kept = 0;
    k.overflow = 0;
    (void)ws_successors(s, &k);
    /* every successor Next generated is one event: the kept ones went out above, an
       overflow is one of the rest, and the CONSTRAINT pruned the others */
    rest = k.generated > k.kept ? k.generated - k.kept : 0;
    if (k.overflow) {
        emit(user, WS_SUCC_OVERFLOW, NULL);
        if (rest > 0) {
            rest--;
        }
    }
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

static const ws_model_vtable ws_abi_vtable = {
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
    NULL,
    NULL,
    ws_abi_overflow_slot,
};

WS_EXPORT const ws_model_vtable *warpspec_model_vtable(void) {
    return &ws_abi_vtable;
}
"#;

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

/// Lowers the generator's Rust model `src`, named `name` in reports, to a model library's C
/// source, decoding states as `layout` does; or gives what keeps it from the C backend
pub fn lower_library(src: &str, name: &str, layout: &Layout) -> Result<Lowered, Blocker> {
    let low = crate::lower_model(src, name, Dialect::C)?;
    let meta = low.meta;
    let refuse = |why: String| {
        Blocker::new(
            Kind::UnsupportedConstruct,
            why,
            "none in the spec: report it with the spec",
        )
    };
    if meta.liveness.is_some() {
        return Err(Blocker::new(
            Kind::Liveness,
            "the model's PROPERTIES need the liveness pass, which the C backend does not lower",
            "rerun with --skip-liveness to check safety only, leaving the liveness PROPERTIES unchecked",
        ));
    }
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
    writeln!(
        out,
        "static const ws_model_meta ws_abi_meta = {{WS_WORDS, {}, {}, {}, false, {}ULL, {var_names}, {}, {slot_names}, {}, {inv_names}, {}, NULL}};",
        c_str(name),
        meta.check_deadlock,
        meta.symmetry,
        meta.init_generated,
        vars.len(),
        layout.slot_names().len(),
        meta.invariant_names.len(),
    )
    .unwrap();
    out.push_str(GLUE);
    Ok(Lowered {
        code: out,
        meta,
        live_off: None,
    })
}

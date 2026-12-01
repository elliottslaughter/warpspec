//! The generated model file
//!
//! Its API matches `model/lamport.rs` so the drivers stay the same: `State`, `Sink`,
//! `enabled`, `successors` (the enabled-mask loop with one emit site, the shape the GPU
//! needs), `successors_inline` (emit code at every slot, the ablation), `invariants_hold`
//! and `fingerprint`. Constants are baked in, so `Params` is empty, and Init is a table

use crate::stage::Kind;
use crate::{Model, Report};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// The statements of `stmts` that `roots` depend on, in order
pub fn needed(stmts: &[String], roots: &[&str]) -> Vec<String> {
    fn temps(s: &str) -> Vec<String> {
        let b = s.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'v' && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) {
                let mut j = i + 1;
                while j < b.len() && b[j].is_ascii_digit() {
                    j += 1;
                }
                if j > i + 1 && (j == b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'_')) {
                    out.push(s[i..j].to_string());
                }
                i = j;
            } else {
                i += 1;
            }
        }
        out
    }
    let mut def: HashMap<String, usize> = HashMap::new();
    for (i, s) in stmts.iter().enumerate() {
        let name = s
            .trim_start_matches("let ")
            .split(':')
            .next()
            .unwrap()
            .to_string();
        def.entry(name).or_insert(i);
    }
    let mut want: HashSet<usize> = HashSet::new();
    let mut stack: Vec<String> = roots.iter().flat_map(|r| temps(r)).collect();
    while let Some(t) = stack.pop() {
        if let Some(&i) = def.get(&t)
            && want.insert(i)
        {
            let rhs = stmts[i].split_once('=').map(|x| x.1).unwrap_or("");
            stack.extend(temps(rhs));
        }
    }
    let mut idx: Vec<usize> = want.into_iter().collect();
    idx.sort();
    idx.into_iter().map(|i| stmts[i].clone()).collect()
}

/// Whether `root`, through the statements it depends on, reads temp `t`
pub fn reads(stmts: &[String], root: &str, t: &str) -> bool {
    let p = format!("let {t}:");
    root.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|w| w == t)
        || needed(stmts, &[root]).iter().any(|s| s.starts_with(&p))
}

fn conj(xs: &[String]) -> String {
    if xs.is_empty() {
        "true".into()
    } else {
        xs.join(" && ")
    }
}

/// The body of one slot's builder, a labeled block yielding DISABLED, or the branch count
/// shifted left 2 over BUILT, CONSTRAINED or OVERFLOW; `t` starts as a copy of `s`
fn slot_body(m: &Model, k: usize, ind: &str) -> String {
    let sl = &m.slots[k];
    let cons: Vec<String> = sl
        .cx
        .checks
        .iter()
        .filter(|(_, k)| *k == Kind::Constrained)
        .map(|(c, _)| format!("({c})"))
        .collect();
    let ovf: Vec<String> = sl
        .cx
        .checks
        .iter()
        .filter(|(_, k)| *k == Kind::Overflow)
        .map(|(c, _)| format!("({c})"))
        .collect();
    let err: Vec<String> = sl
        .cx
        .checks
        .iter()
        .filter(|(_, k)| *k == Kind::Error)
        .map(|(c, _)| format!("({c})"))
        .collect();
    let post: Vec<String> = sl.cx.post.iter().map(|c| format!("({c})")).collect();
    let mut roots: Vec<&str> = Vec::new();
    roots.extend(post.iter().map(|s| s.as_str()));
    roots.extend(err.iter().map(|s| s.as_str()));
    roots.extend(cons.iter().map(|s| s.as_str()));
    roots.extend(ovf.iter().map(|s| s.as_str()));
    roots.extend(sl.writes.iter().map(|w| w.3.as_str()));
    // the result is (branch count << 2) | outcome; the count is how many times TLC
    // generates this successor
    let k = crate::stage::mult_expr(&sl.cx.mult).expect("branch count is an integer");
    let kc = if sl.cx.mult.is_empty() {
        "1".to_string()
    } else {
        "k".to_string()
    };
    roots.push(&k);
    let fam: Vec<String> = sl
        .cx
        .family
        .iter()
        .map(|l| format!("{} {} {}", l.cur, l.has, l.next))
        .collect();
    roots.extend(fam.iter().map(|s| s.as_str()));
    let mut o = String::new();
    writeln!(o, "'b: {{").unwrap();
    for s in needed(&sl.cx.stmts, &roots) {
        writeln!(o, "{ind}    {s}").unwrap();
    }
    // a family slot steps its cursor like an odometer before anything can end the block:
    // the innermost level with a value after its current one advances, the levels inside it
    // restart; a level whose domain is empty has no values, nor do the levels inside it
    let lv = &sl.cx.family;
    if !lv.is_empty() {
        for (j, l) in lv.iter().enumerate() {
            let outer = if j == 0 {
                String::new()
            } else {
                format!("fok{} && ", j - 1)
            };
            writeln!(o, "{ind}    let fok{j}: bool = {outer}{};", l.has).unwrap();
        }
        let m = if lv.len() > 1 { "mut " } else { "" };
        writeln!(o, "{ind}    let {m}adv = false;").unwrap();
        for (j, l) in lv.iter().enumerate().rev() {
            // the outermost level is the last to step, so nothing reads adv after it
            let set = if j == 0 { "" } else { " adv = nx != 0;" };
            writeln!(
                o,
                "{ind}    if !adv {{ let nx: u64 = if fok{j} {{ {} }} else {{ 0 }}; it[{j}] = nx;{set} }}",
                l.next
            )
            .unwrap();
        }
        writeln!(
            o,
            "{ind}    if !fok{} {{ break 'b DISABLED; }}",
            lv.len() - 1
        )
        .unwrap();
    }
    if !post.is_empty() {
        writeln!(o, "{ind}    if !({}) {{ break 'b DISABLED; }}", conj(&post)).unwrap();
    }
    if sl.cx.probe {
        // an error TLC raises before evaluating the branch's later guards, which may be false
        writeln!(
            o,
            "{ind}    if !({}) {{ break 'b (1 << 2) | OVERFLOW; }}",
            conj(&err)
        )
        .unwrap();
        write!(o, "{ind}    DISABLED\n{ind}}}").unwrap();
        return o;
    }
    if !sl.cx.mult.is_empty() {
        writeln!(o, "{ind}    let k: u32 = {k};").unwrap();
    }
    // TLC's own errors come before any pruning
    if !err.is_empty() {
        writeln!(
            o,
            "{ind}    if !({}) {{ break 'b ({kc} << 2) | OVERFLOW; }}",
            conj(&err)
        )
        .unwrap();
    }
    if !cons.is_empty() {
        writeln!(
            o,
            "{ind}    if !({}) {{ break 'b ({kc} << 2) | CONSTRAINED; }}",
            conj(&cons)
        )
        .unwrap();
    }
    if !ovf.is_empty() {
        writeln!(
            o,
            "{ind}    if !({}) {{ break 'b ({kc} << 2) | OVERFLOW; }}",
            conj(&ovf)
        )
        .unwrap();
    }
    for (w, off, width, raw) in &sl.writes {
        let mask = crate::stage::mask(*width) << off;
        writeln!(
            o,
            "{ind}    t[{w}] = (t[{w}] & !{mask:#x}) | ({raw} << {off});"
        )
        .unwrap();
    }
    if let Some((_, _, ovf)) = &m.residual {
        if ovf != "true" {
            writeln!(
                o,
                "{ind}    if !constraint_checks_hold(t) {{ break 'b ({kc} << 2) | OVERFLOW; }}"
            )
            .unwrap();
        }
        writeln!(
            o,
            "{ind}    if !constraint_holds(t) {{ break 'b ({kc} << 2) | CONSTRAINED; }}"
        )
        .unwrap();
    }
    writeln!(o, "{ind}    ({kc} << 2) | BUILT").unwrap();
    write!(o, "{ind}}}").unwrap();
    o
}

/// `successors`: the enabled-mask loop with one emit site
const SUCCESSORS: &str = r#"/// Every successor of `s`, one per enabled slot, all emitted from one call site;
/// returns how many were generated (0 is a deadlock)
#[inline(always)]
pub fn successors<S: Sink>(s: &State, p: &Params, sink: &mut S) -> u32 {
    let m = enabled(s);
    let mut n = 0u32;
    let mut w = 0;
    while w < MASK_WORDS {
        let mut b = m[w];
        while b != 0 {
            let k = (w as u32) * 64 + b.trailing_zeros();
            b &= b - 1;
            let mut t = *s;
            let r = build(s, &mut t, k);
            let c = r & 3;
            if c != DISABLED {
                // one emit site; a slot whose fork TLC counts j times emits j times
                let mut j = r >> 2;
                while j > 0 {
                    j -= 1;
                    n += 1;
                    sink.generated();
                    if c == BUILT {
                        sink.emit(&t);
                    } else if c == OVERFLOW {
                        sink.overflow();
                    }
                }
            }
        }
        w += 1;
    }
    n
}

"#;

/// `successors` for a model with family slots, which `build` revisits until their cursor
/// is done; the emit site stays one
const SUCCESSORS_FAMILY: &str = r#"/// Every successor of `s`, one per enabled slot or per value a family slot walks, all
/// emitted from one call site; returns how many were generated (0 is a deadlock)
#[inline(always)]
pub fn successors<S: Sink>(s: &State, p: &Params, sink: &mut S) -> u32 {
    let m = enabled(s);
    let mut n = 0u32;
    let mut w = 0;
    while w < MASK_WORDS {
        let mut b = m[w];
        while b != 0 {
            let k = (w as u32) * 64 + b.trailing_zeros();
            b &= b - 1;
            let mut it = [0u64; FAM];
            loop {
                let mut t = *s;
                let r = build(s, &mut t, k, &mut it);
                let c = r & 3;
                if c != DISABLED {
                    // one emit site; a slot whose fork TLC counts j times emits j times
                    let mut j = r >> 2;
                    while j > 0 {
                        j -= 1;
                        n += 1;
                        sink.generated();
                        if c == BUILT {
                            sink.emit(&t);
                        } else if c == OVERFLOW {
                            sink.overflow();
                        }
                    }
                }
                if cursor_done(&it) {
                    break;
                }
            }
        }
        w += 1;
    }
    n
}

"#;

pub fn file(m: &Model, r: &Report) -> String {
    let w = m.layout.words;
    let n = m.slots.len();
    let mw = n.div_ceil(64).max(1);
    let mut o = String::new();
    writeln!(
        o,
        "//! Generated by tla-gpu-gen from {} with {}; do not edit",
        r.spec, r.cfg
    )
    .unwrap();
    writeln!(o, "//!").unwrap();
    writeln!(o, "//! Types:").unwrap();
    for t in &r.types {
        writeln!(o, "//! - {t}").unwrap();
    }
    if !r.notes.is_empty() {
        writeln!(o, "//!").unwrap();
        writeln!(o, "//! Notes:").unwrap();
        for t in &r.notes {
            writeln!(o, "//! - {t}").unwrap();
        }
    }
    writeln!(o, "//!").unwrap();
    writeln!(
        o,
        "//! Layout, {w} words ([c] marks a bound from CONSTRAINT):"
    )
    .unwrap();
    for l in &m.layout.table {
        writeln!(o, "//! - {l}").unwrap();
    }
    writeln!(o, "//!").unwrap();
    writeln!(o, "//! Slots:").unwrap();
    for (k, s) in m.slots.iter().enumerate() {
        writeln!(o, "//! - {k}: {}", s.label).unwrap();
    }
    o.push_str(
        r#"#![allow(dead_code, unused_parens, unused_variables, unused_labels, unused_mut, clippy::all)]

"#,
    );
    writeln!(o, "/// Words per state\npub const W: usize = {w};").unwrap();
    writeln!(o, "/// Action slots, and the u64 words of the enabled mask\npub const SLOTS: usize = {n};\npub const MASK_WORDS: usize = {mw};").unwrap();
    writeln!(
        o,
        "/// The cfg's CHECK_DEADLOCK\npub const CHECK_DEADLOCK: bool = {};",
        m.check_deadlock
    )
    .unwrap();
    o.push_str(
        r#"
pub type State = [u64; W];

/// The cfg's constants are compiled in
#[derive(Clone, Copy)]
pub struct Params;

/// Receives what the next-state relation produces from one state
pub trait Sink {
    /// One successor produced by Next, before the state constraint
    fn generated(&mut self);
    /// A successor that satisfies the CONSTRAINT
    fn emit(&mut self, s: &State);
    /// A value left the range its encoding holds
    fn overflow(&mut self);
}

const BUILT: u32 = 0;
const CONSTRAINED: u32 = 1;
const DISABLED: u32 = 2;
const OVERFLOW: u32 = 3;

"#,
    );
    // explicit per-word loads and stores keep the state in registers on the device,
    // where a loop over W could spill it to local memory
    let idx: Vec<usize> = (0..w).collect();
    writeln!(o, "/// Reads one state from `W` consecutive words\n///\n/// # Safety\n/// `p` must point to `W` readable words\n#[inline(always)]\npub unsafe fn load(p: *const u64) -> State {{\n    unsafe {{ [{}] }}\n}}\n", idx.iter().map(|i| format!("*p.add({i})")).collect::<Vec<_>>().join(", ")).unwrap();
    writeln!(o, "/// Writes one state to `W` consecutive words\n///\n/// # Safety\n/// `p` must point to `W` writable words\n#[inline(always)]\npub unsafe fn store(p: *mut u64, s: &State) {{\n    unsafe {{\n{}    }}\n}}\n", idx.iter().map(|i| format!("        *p.add({i}) = s[{i}];\n")).collect::<String>()).unwrap();
    writeln!(
        o,
        "/// Init's states that satisfy the CONSTRAINT\npub const INIT: [State; {}] = [",
        m.init.len()
    )
    .unwrap();
    for s in &m.init {
        writeln!(
            o,
            "    [{}],",
            s.iter()
                .map(|x| format!("{x:#x}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
        .unwrap();
    }
    writeln!(o, "];\n/// Init's states as TLC counts them generated, before the CONSTRAINT\npub const INIT_GENERATED: u64 = {};\n", m.init_generated).unwrap();

    // enabled
    writeln!(o, "/// Bit k of word k / 64 set when slot k's guards over the current state hold\n#[inline(always)]\npub fn enabled(s: &State) -> [u64; MASK_WORDS] {{\n    let mut m = [0u64; MASK_WORDS];").unwrap();
    for (k, sl) in m.slots.iter().enumerate() {
        let pre: Vec<String> = sl.cx.pre.iter().map(|c| format!("({c})")).collect();
        let roots: Vec<&str> = pre.iter().map(|s| s.as_str()).collect();
        writeln!(o, "    {{\n        // {}", sl.label).unwrap();
        for s in needed(&sl.cx.stmts, &roots) {
            writeln!(o, "        {s}").unwrap();
        }
        writeln!(
            o,
            "        m[{}] |= (({}) as u64) << {};\n    }}",
            k / 64,
            conj(&pre),
            k % 64
        )
        .unwrap();
    }
    writeln!(o, "    m\n}}\n").unwrap();

    // build
    let fam = m.slots.iter().map(|s| s.cx.family.len()).max().unwrap_or(0);
    let families = fam > 0;
    if families {
        // an explicit test, as comparing arrays could become a call to bcmp on the device
        let done: Vec<String> = (0..fam).map(|j| format!("it[{j}] == 0")).collect();
        writeln!(o, "/// The loop levels a family slot nests\nconst FAM: usize = {fam};\n\n/// Whether a family slot's cursor has walked every value\n#[inline(always)]\nfn cursor_done(it: &[u64; FAM]) -> bool {{\n    {}\n}}\n", done.join(" && ")).unwrap();
        writeln!(o, "/// Builds enabled slot `k`'s successor into `t`, a copy of `s`; a family slot builds\n/// the one its cursor `it` is at and steps `it`, which is all 0 once it has built them all\n#[inline(always)]\nfn build(s: &State, t: &mut State, k: u32, it: &mut [u64; FAM]) -> u32 {{\n    match k {{").unwrap();
    } else {
        writeln!(o, "/// Builds enabled slot `k`'s successor into `t`, a copy of `s`\n#[inline(always)]\nfn build(s: &State, t: &mut State, k: u32) -> u32 {{\n    match k {{").unwrap();
    }
    for k in 0..n {
        writeln!(o, "        {k} => {},", slot_body(m, k, "        ")).unwrap();
    }
    writeln!(o, "        _ => OVERFLOW,\n    }}\n}}\n").unwrap();

    o.push_str(if families {
        SUCCESSORS_FAMILY
    } else {
        SUCCESSORS
    });

    // inline ablation
    writeln!(o, "/// `successors` with the emit code at every slot, the ablation\n#[inline(always)]\npub fn successors_inline<S: Sink>(s: &State, p: &Params, sink: &mut S) -> u32 {{\n    let m = enabled(s);\n    let mut n = 0u32;").unwrap();
    for k in 0..n {
        if !m.slots[k].cx.family.is_empty() {
            writeln!(o, "    if (m[{}] >> {}) & 1 != 0 {{\n        let mut it = [0u64; FAM];\n        let it = &mut it;\n        loop {{\n        let mut t = *s;\n        let t = &mut t;\n        let r: u32 = {};", k / 64, k % 64, slot_body(m, k, "        ")).unwrap();
            writeln!(o, "        let c = r & 3;\n        if c != DISABLED {{\n            let mut j = r >> 2;\n            while j > 0 {{\n                j -= 1;\n                n += 1;\n                sink.generated();\n                if c == BUILT {{\n                    sink.emit(t);\n                }} else if c == OVERFLOW {{\n                    sink.overflow();\n                }}\n            }}\n        }}\n        if cursor_done(it) {{\n            break;\n        }}\n        }}\n    }}").unwrap();
            continue;
        }
        writeln!(o, "    if (m[{}] >> {}) & 1 != 0 {{\n        let mut t = *s;\n        let t = &mut t;\n        let r: u32 = {};", k / 64, k % 64, slot_body(m, k, "        ")).unwrap();
        writeln!(o, "        let c = r & 3;\n        if c != DISABLED {{\n            let mut j = r >> 2;\n            while j > 0 {{\n                j -= 1;\n                n += 1;\n                sink.generated();\n                if c == BUILT {{\n                    sink.emit(t);\n                }} else if c == OVERFLOW {{\n                    sink.overflow();\n                }}\n            }}\n        }}\n    }}").unwrap();
    }
    writeln!(o, "    n\n}}\n").unwrap();

    if let Some((stmts, expr, ovf)) = &m.residual {
        writeln!(o, "/// The CONSTRAINT conjuncts not compiled into bounds\n#[inline(always)]\nfn constraint_holds(t: &State) -> bool {{").unwrap();
        for s in needed(stmts, &[expr]) {
            writeln!(o, "    {s}").unwrap();
        }
        writeln!(o, "    {expr}\n}}\n").unwrap();
        if ovf != "true" {
            writeln!(o, "/// The checks evaluating the residual CONSTRAINT raised\n#[inline(always)]\nfn constraint_checks_hold(t: &State) -> bool {{").unwrap();
            for s in needed(stmts, &[ovf]) {
                writeln!(o, "    {s}").unwrap();
            }
            writeln!(o, "    {ovf}\n}}\n").unwrap();
        }
    }

    let inv = &m.invariants;
    let names: Vec<String> = inv.each.iter().map(|i| format!("{:?}", i.name)).collect();
    writeln!(
        o,
        "/// The cfg's INVARIANTs, then its `[]P` PROPERTIES, in the order `invariants_hold` checks them\npub const INVARIANT_NAMES: &[&str] = &[{}];\n",
        names.join(", ")
    )
    .unwrap();
    o.push_str(
        r#"/// Set in an `invariants_hold` code when evaluating the invariant raised an error TLC
/// reports too, such as a failed Assert or a function applied outside its domain
pub const INV_EVAL_ERROR: u32 = 1 << 30;
/// Set in an `invariants_hold` code when evaluating the invariant gave a value outside the
/// state encoding
pub const INV_OVERFLOW: u32 = 1 << 29;

/// The cfg's INVARIANTs in order: 0 when every one holds, else the 1-based index into
/// `INVARIANT_NAMES` of the first that fails, with `INV_OVERFLOW` or `INV_EVAL_ERROR` set
/// when a check its evaluation raised failed
#[inline(always)]
pub fn invariants_hold(s: &State, p: &Params) -> u32 {
"#,
    );
    let mut roots: Vec<&str> = Vec::new();
    for i in &inv.each {
        roots.push(&i.holds);
        roots.extend(i.errors.iter().map(|c| c.as_str()));
        roots.extend(i.overflows.iter().map(|c| c.as_str()));
    }
    for s in needed(&inv.stmts, &roots) {
        writeln!(o, "    {s}").unwrap();
    }
    // a failed check leaves the invariant's value meaningless, so it is reported first
    for (k, i) in inv.each.iter().enumerate() {
        let k = k + 1;
        if !i.overflows.is_empty() {
            writeln!(
                o,
                "    if !({}) {{\n        return INV_OVERFLOW | {k};\n    }}",
                conj(&i.overflows)
            )
            .unwrap();
        }
        if !i.errors.is_empty() {
            writeln!(
                o,
                "    if !({}) {{\n        return INV_EVAL_ERROR | {k};\n    }}",
                conj(&i.errors)
            )
            .unwrap();
        }
        if i.holds != "true" {
            writeln!(o, "    if !({}) {{\n        return {k};\n    }}", i.holds).unwrap();
        }
    }
    o.push_str("    0\n}\n\n");

    o.push_str(
        r#"/// splitmix64's finalizer, a bijection on u64
#[inline(always)]
fn fmix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

"#,
    );
    if let Some(c) = &m.canon {
        o.push_str(c);
    }
    // under SYMMETRY every hash below reads the orbit's least member
    let canon = if m.canon.is_some() {
        "    let s = &canon(s);\n"
    } else {
        ""
    };
    // with one word whose top bit is free, seeding with a top-bit-set constant makes
    // the preimage of 0 (which is the seed itself, as fmix(0) = 0) an unreachable
    // word, so the fingerprint is a bijection on states that never yields 0
    if w == 1 && m.layout.used_bits(0) < 64 {
        o.push_str(
            r#"/// 64-bit fingerprint of the one packed word: a bijection on states, never 0
/// (0 marks an empty slot) because the only word mapping to 0 has bit 63 set
#[inline(always)]
pub fn fingerprint(s: &State) -> u64 {
"#,
        );
        o.push_str(canon);
        o.push_str("    fmix(0x9e37_79b9_7f4a_7c15 ^ s[0])\n}\n\n");
    } else {
        o.push_str(
            r#"/// 64-bit fingerprint of the packed words, never 0 (0 marks an empty slot)
#[inline(always)]
pub fn fingerprint(s: &State) -> u64 {
"#,
        );
        o.push_str(canon);
        o.push_str("    let mut h = 0x243f_6a88_85a3_08d3u64;\n");
        for i in 0..w {
            writeln!(o, "    h = fmix(h ^ s[{i}]);").unwrap();
        }
        o.push_str("    if h == 0 { 1 } else { h }\n}\n\n");
    }
    o.push_str(
        r#"/// Slot for fingerprint `fp` in a table of `cap` slots (cap <= 2^32)
#[inline(always)]
pub fn slot_of(fp: u64, cap: u64) -> u64 {
    ((fp >> 32) * cap) >> 32
}
"#,
    );
    live(&mut o, &m.live);
    o
}

/// The `live` module: the liveness pass's atoms, fairness and tableaux, compiled for the host
/// only, so the kernels never see it
fn live(o: &mut String, l: &crate::liveness::LiveCode) {
    let strs = |xs: &[String]| {
        xs.iter()
            .map(|x| format!("{x:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let nums = |xs: &[u32]| {
        xs.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    writeln!(
        o,
        r#"
/// The liveness pass: atoms over states and steps, the SPECIFICATION's fairness and a tableau
/// per check; see gen/src/liveness.rs
#[cfg(not(target_arch = "nvptx64"))]
pub mod live {{
    use super::*;

    /// Whether the cfg's PROPERTIES need the liveness pass
    pub const ON: bool = {on};
    /// State atoms, over one state
    pub const STATE_ATOMS: usize = {ns};
    /// Step atoms, over a step `s -> t`
    pub const STEP_ATOMS: usize = {np};
    /// Labels of the state atoms, then the step atoms
    pub const ATOM_NAMES: &[&str] = &[{names}];
"#,
        on = l.on(),
        ns = l.state.len(),
        np = l.step.len(),
        names = strs(&l.names),
    )
    .unwrap();

    // state atoms
    writeln!(
        o,
        "    /// Sets bit k of `out` when state atom k holds in `s`; returns 0, or 1 + the index of
    /// the first atom whose evaluation raised an error. Atoms only initial-state conjuncts
    /// read are evaluated where `init` is set
    pub fn state(s: &State, init: bool, out: &mut [u64]) -> u32 {{"
    )
    .unwrap();
    let mut roots: Vec<&str> = Vec::new();
    for (h, oks) in &l.state {
        roots.push(h);
        roots.extend(oks.iter().map(|c| c.as_str()));
    }
    for st in needed(&l.state_stmts, &roots) {
        writeln!(o, "        {st}").unwrap();
    }
    for (k, (h, oks)) in l.state.iter().enumerate() {
        // TLC evaluates an initial-state conjunct on the initial states alone
        let only = if l.init_only.get(k).copied().unwrap_or(false) {
            "init && "
        } else {
            ""
        };
        if !oks.is_empty() {
            writeln!(
                o,
                "        if {only}!({}) {{\n            return {};\n        }}",
                conj(oks),
                k + 1
            )
            .unwrap();
        }
        writeln!(
            o,
            "        if {only}{h} {{\n            out[{}] |= 1 << {};\n        }}",
            k / 64,
            k % 64
        )
        .unwrap();
    }
    writeln!(o, "        0\n    }}\n").unwrap();

    // step atoms, each staged on its own
    writeln!(
        o,
        "    /// Sets bit k of `out` when step atom k holds on the step `s -> t`; returns 0, or 1 +
    /// the index of the first atom whose evaluation raised an error. A PROPERTY's `[][A]_v`
    /// conjuncts are evaluated first, in order, where `real` is set, on a transition Next
    /// generated
    pub fn step(s: &State, t: &State, real: bool, out: &mut [u64]) -> u32 {{"
    )
    .unwrap();
    // TLC checks [][A]_v conjuncts as it generates each transition, before any liveness
    // predicate, so their errors must come before any other atom's
    let mut order: Vec<usize> = Vec::new();
    for &(_, k) in &l.actions {
        if !order.contains(&k) {
            order.push(k);
        }
    }
    order.extend((0..l.step.len()).filter(|k| !l.actions.iter().any(|&(_, a)| a == *k)));
    for k in order {
        let (stmts, h, oks) = &l.step[k];
        let mut roots: Vec<&str> = vec![h];
        roots.extend(oks.iter().map(|c| c.as_str()));
        // TLC checks a PROPERTY's [][A]_v only on the transitions it generates
        if l.real_only.get(k).copied().unwrap_or(false) {
            writeln!(o, "        if real {{").unwrap();
        } else {
            writeln!(o, "        {{").unwrap();
        }
        for st in needed(stmts, &roots) {
            writeln!(o, "            {st}").unwrap();
        }
        if !oks.is_empty() {
            writeln!(
                o,
                "            if !({}) {{\n                return {};\n            }}",
                conj(oks),
                k + 1
            )
            .unwrap();
        }
        writeln!(o, "            if {h} {{\n                out[{}] |= 1 << {};\n            }}\n        }}", k / 64, k % 64).unwrap();
    }
    writeln!(o, "        0\n    }}\n").unwrap();

    let fair: Vec<String> = l
        .fair
        .iter()
        .map(|f| format!("({}, {}, {})", f.strong, f.enabled, f.step))
        .collect();
    writeln!(o, "    /// The SPECIFICATION's fairness: (strong, ENABLED <<A>>_v state atom, <<A>>_v step atom)
    pub const FAIR: &[(bool, u32, u32)] = &[{}];", fair.join(", ")).unwrap();
    let pairs = |xs: &[(String, usize)]| {
        xs.iter()
            .map(|(n, k)| format!("({n:?}, {k})"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    writeln!(
        o,
        "    /// Property conjuncts checked on the initial states: (property, state atom)
    pub const INIT: &[(&str, u32)] = &[{}];",
        pairs(&l.inits)
    )
    .unwrap();
    writeln!(
        o,
        "    /// `[][A]_v` property conjuncts checked on every step: (property, step atom)
    pub const ACTION: &[(&str, u32)] = &[{}];",
        pairs(&l.actions)
    )
    .unwrap();
    writeln!(o, "    /// One tableau per check: the property, its nodes as (initial, literals, successors) with
    /// a literal `atom << 2 | step << 1 | positive`, and its acceptance sets
    pub const CHECKS: &[(&str, &[(bool, &[u32], &[u32])], &[&[u32]])] = &[").unwrap();
    for (name, t) in &l.checks {
        let nodes: Vec<String> = t
            .nodes
            .iter()
            .map(|n| {
                let succ: Vec<u32> = n.succ.iter().map(|&x| x as u32).collect();
                format!("({}, &[{}], &[{}])", n.init, nums(&n.lits), nums(&succ))
            })
            .collect();
        let acc: Vec<String> = t
            .accept
            .iter()
            .map(|a| {
                let a: Vec<u32> = a.iter().map(|&x| x as u32).collect();
                format!("&[{}]", nums(&a))
            })
            .collect();
        writeln!(
            o,
            "        ({name:?}, &[{}], &[{}]),",
            nodes.join(", "),
            acc.join(", ")
        )
        .unwrap();
    }
    writeln!(o, "    ];\n}}").unwrap();
}

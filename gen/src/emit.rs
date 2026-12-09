//! The generated model file
//!
//! Its API matches `model/lamport.rs` so the drivers stay the same: `State`, `Sink`,
//! `enabled`, `successors` (the enabled-mask loop with one emit site, the shape the GPU
//! needs), `successors_inline` (emit code at every slot, the ablation), `invariants_hold`
//! and `fingerprint`. Constants are baked in, so `Params` is empty, and Init is a table

use crate::cv::{CV, Sym, Univ};
use crate::stage::{Kind, V};
use crate::text;
use crate::ty::{Lay, Pos, Ty};
use crate::{InitFail, InitStop, Model, Pruned, Report, Slot};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::rc::Rc;

/// The statements of `stmts` that `roots` depend on, in order
pub fn needed(stmts: &[String], roots: &[&str]) -> Vec<String> {
    Deps::new(stmts)
        .needed(roots)
        .into_iter()
        .map(|i| stmts[i].clone())
        .collect()
}

/// Where each temp of a list of statements is defined, to find the statements code depends on
/// without reading the whole list again for each root
struct Deps<'a> {
    stmts: &'a [String],
    def: HashMap<&'a str, usize>,
}

impl<'a> Deps<'a> {
    fn new(stmts: &'a [String]) -> Self {
        let mut def: HashMap<&str, usize> = HashMap::new();
        for (i, s) in stmts.iter().enumerate() {
            let name = s.trim_start_matches("let ").split(':').next().unwrap();
            def.entry(name).or_insert(i);
        }
        Deps { stmts, def }
    }

    /// The indices of the statements `roots` depend on, in order
    fn needed(&self, roots: &[&str]) -> Vec<usize> {
        fn temps(s: &str) -> impl Iterator<Item = &str> {
            let b = s.as_bytes();
            let mut i = 0;
            std::iter::from_fn(move || {
                while i < b.len() {
                    if b[i] == b'v'
                        && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'))
                    {
                        let mut j = i + 1;
                        while j < b.len() && b[j].is_ascii_digit() {
                            j += 1;
                        }
                        let start = i;
                        i = j;
                        if j > start + 1
                            && (j == b.len() || !(b[j].is_ascii_alphanumeric() || b[j] == b'_'))
                        {
                            return Some(&s[start..j]);
                        }
                    } else {
                        i += 1;
                    }
                }
                None
            })
        }
        let mut want: HashSet<usize> = HashSet::new();
        let mut stack: Vec<&str> = roots.iter().flat_map(|r| temps(r)).collect();
        while let Some(t) = stack.pop() {
            if let Some(&i) = self.def.get(t)
                && want.insert(i)
            {
                let rhs = self.stmts[i].split_once('=').map(|x| x.1).unwrap_or("");
                stack.extend(temps(rhs));
            }
        }
        let mut idx: Vec<usize> = want.into_iter().collect();
        idx.sort();
        idx
    }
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

/// The `FAULT_*` constant for a check of `kind` that stops the run
fn fault_code(kind: Kind) -> &'static str {
    match kind {
        Kind::Assert => "FAULT_ASSERT",
        Kind::Error => "FAULT_EVAL",
        Kind::Overflow | Kind::Truncated | Kind::Constrained => "FAULT_OVERFLOW",
    }
}

/// The body of slot `k`'s function, a labeled block in which `t` starts as a copy of `s`. With
/// `fault` false, as `build` runs it, it yields DISABLED or the branch count shifted left 2
/// over BUILT, CONSTRAINED or OVERFLOW; with `fault`, the cold path a trace takes to name the
/// error an OVERFLOW stands for, the `FAULT_*` code of the first check that stops the run, or
/// 0 when none does
fn slot_body(m: &Model, k: usize, ind: &str) -> String {
    let sl = &m.slots[k];
    // Next's checks, then the ACTION_CONSTRAINT's, which TLC evaluates only on a successor the
    // CONSTRAINT keeps
    let (next, action) = sl.cx.checks.split_at(sl.ac_from.min(sl.cx.checks.len()));
    let pick = |checks: &[(String, Kind)], want: &dyn Fn(Kind) -> bool| -> Vec<String> {
        checks
            .iter()
            .filter(|(_, k)| want(*k))
            .map(|(c, _)| format!("({c})"))
            .collect()
    };
    // a value an Append cut short is one warpspec cannot hold, so an error that reading it
    // raises is the cut's, not one TLC would meet
    let cut_at: BTreeSet<usize> = sl
        .cx
        .cut
        .iter()
        .filter(|c| c.kind == Kind::Overflow)
        .map(|c| c.ix)
        .filter(|&i| {
            sl.cx
                .checks
                .get(i)
                .is_some_and(|(_, k)| *k == Kind::Overflow)
        })
        .collect();
    // each error check, and each check of a value cut short, with the fault it stands for, in
    // the order the conjunction evaluates them, so the first that fails names the fault, for
    // `fault`
    let pick_faults = |range: std::ops::Range<usize>| -> Vec<(String, &'static str)> {
        range
            .filter_map(|i| {
                let (c, k) = &sl.cx.checks[i];
                if k.raises() {
                    Some((format!("({c})"), fault_code(*k)))
                } else if cut_at.contains(&i) {
                    Some((format!("({c})"), "FAULT_OVERFLOW"))
                } else {
                    None
                }
            })
            .collect()
    };
    let err_faults = pick_faults(0..next.len());
    let action_err_faults = pick_faults(next.len()..sl.cx.checks.len());
    let err = pick(next, &|k| k.raises());
    let cons = pick(next, &|k| k.prunes());
    let action_err = pick(action, &|k| k.raises());
    let action_cons = pick(action, &|k| k.prunes());
    let prunes = !cons.is_empty()
        || !action_cons.is_empty()
        || sl.constraint.as_ref().is_some_and(|c| c.holds != "true");
    // an Append with no room cuts its value short, so what the pruning and the pruned
    // successor's checks read of it is wrong, and it stops the run before either; any other
    // encoding check only fails to pack a successor, which a pruned one never needs
    let cut: Vec<usize> = if prunes {
        sl.cx
            .cut
            .iter()
            .filter(|c| c.kind == Kind::Overflow)
            .map(|c| c.ix)
            .filter(|i| {
                sl.cx
                    .checks
                    .get(*i)
                    .is_some_and(|(_, k)| *k == Kind::Overflow)
            })
            .collect()
    } else {
        Vec::new()
    };
    let pick_cut = |range: std::ops::Range<usize>| -> Vec<String> {
        let mut ix: Vec<usize> = cut.iter().copied().filter(|i| range.contains(i)).collect();
        ix.sort_unstable();
        ix.dedup();
        ix.iter()
            .map(|i| format!("({})", sl.cx.checks[*i].0))
            .collect()
    };
    let next_cut = pick_cut(0..next.len());
    let action_cut = pick_cut(next.len()..sl.cx.checks.len());
    let ovf: Vec<String> = sl
        .cx
        .checks
        .iter()
        .enumerate()
        .filter(|(i, (_, k))| *k == Kind::Overflow && !cut.contains(i))
        .map(|(_, (c, _))| format!("({c})"))
        .collect();
    let post: Vec<String> = sl.cx.post.iter().map(|c| format!("({c})")).collect();
    let mut roots: Vec<&str> = Vec::new();
    roots.extend(post.iter().map(|s| s.as_str()));
    roots.extend(err.iter().map(|s| s.as_str()));
    roots.extend(cons.iter().map(|s| s.as_str()));
    roots.extend(action_err.iter().map(|s| s.as_str()));
    roots.extend(action_cons.iter().map(|s| s.as_str()));
    roots.extend(next_cut.iter().map(|s| s.as_str()));
    roots.extend(action_cut.iter().map(|s| s.as_str()));
    roots.extend(ovf.iter().map(|s| s.as_str()));
    if let Some(c) = &sl.constraint {
        roots.extend(c.checks.iter().map(|(s, _)| s.as_str()));
        roots.push(&c.holds);
    }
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
    // a model that runs TLC's runtime operators builds every slot, so the slot checks its own
    // guards, after the effects TLC evaluates before them
    let rt = m.rt.is_some();
    let pre: Vec<String> = if rt {
        sl.cx.pre.iter().map(|c| format!("({c})")).collect()
    } else {
        Vec::new()
    };
    roots.extend(pre.iter().map(|s| s.as_str()));
    roots.extend(sl.cx.effects.run().iter().map(|s| s.as_str()));
    let fam: Vec<String> = sl
        .cx
        .family
        .iter()
        .map(|l| format!("{} {} {}", l.cur, l.has, l.next))
        .collect();
    roots.extend(fam.iter().map(|s| s.as_str()));
    let mut o = String::new();
    writeln!(o, "'b: {{").unwrap();
    let all = needed(&sl.cx.stmts, &roots);
    // the guards a slot checks in its body, each as soon as the statements it reads are, so
    // a branch whose guard fails, as most of a family slot's members do, stages no more of
    // its successor. The statements are pure, so leaving some unrun changes nothing; a model
    // with TLC's runtime operators runs them all first, as its effects come before its guards
    let fam_roots: Vec<&str> = fam.iter().map(|s| s.as_str()).collect();
    let head = needed(&sl.cx.stmts, &fam_roots);
    let early = !rt && !all.iter().any(|s| s.contains("it[") && !head.contains(s));
    let mut done: HashSet<String> = HashSet::new();
    let emit = |o: &mut String, rs: &[&str], done: &mut HashSet<String>| {
        for s in needed(&sl.cx.stmts, rs) {
            if done.insert(s.clone()) {
                writeln!(o, "{ind}    {s}").unwrap();
            }
        }
    };
    if early {
        emit(&mut o, &fam_roots, &mut done);
    } else {
        for s in &all {
            done.insert(s.clone());
            writeln!(o, "{ind}    {s}").unwrap();
        }
    }
    // what a block that builds no successor and stops no run yields: DISABLED to `build`, and
    // no fault to `fault`
    let none = "{ if fault { break 'b 0; } break 'b DISABLED; }";
    if !pre.is_empty() {
        writeln!(o, "{ind}    if !({}) {none}", conj(&pre)).unwrap();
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
        writeln!(o, "{ind}    if !fok{} {none}", lv.len() - 1).unwrap();
    }
    if early {
        for g in &post {
            emit(&mut o, &[g.as_str()], &mut done);
            writeln!(o, "{ind}    if !{g} {none}").unwrap();
        }
        emit(&mut o, &roots, &mut done);
    } else if !post.is_empty() {
        writeln!(o, "{ind}    if !({}) {none}", conj(&post)).unwrap();
    }
    // a probe holds only the checks that stop the run, a value cut short among them
    let stops: Vec<(String, &str)> = sl
        .cx
        .checks
        .iter()
        .map(|(c, k)| (format!("({c})"), fault_code(*k)))
        .collect();
    // what follows the guards, as `build` runs it or as `fault` tells its checks apart; the
    // `fault` tail breaks out of the block with its code, and `build`'s ends in its value
    let tail = |fault: bool, ind: &str| -> String {
        let mut o = String::new();
        let end = |o: &mut String, value: &str| {
            if fault {
                writeln!(o, "{ind}    break 'b {value};").unwrap();
            } else {
                writeln!(o, "{ind}    {value}").unwrap();
            }
        };
        // each check on its own, in the order the conjunction evaluates them, so the first
        // that fails names the fault
        let faults = |o: &mut String, xs: &[(String, &str)]| {
            for (c, f) in xs {
                writeln!(o, "{ind}    if !{c} {{ break 'b {f}; }}").unwrap();
            }
        };
        if sl.cx.probe && fault {
            faults(&mut o, &stops);
            end(&mut o, "0");
            return o;
        }
        if sl.cx.probe {
            // an error TLC raises before evaluating the branch's later guards, which may be
            // false
            let stops: Vec<String> = stops.iter().map(|(c, _)| c.clone()).collect();
            writeln!(
                o,
                "{ind}    if !({}) {{ break 'b (1 << 2) | OVERFLOW; }}",
                conj(&stops)
            )
            .unwrap();
            end(&mut o, "DISABLED");
            return o;
        }
        if !sl.cx.mult.is_empty() && !fault {
            writeln!(o, "{ind}    let k: u32 = {k};").unwrap();
        }
        // TLC's errors building the successor come before any pruning; then its CONSTRAINT,
        // the bounds and the conjuncts left over, an error evaluating which stops the run;
        // then its ACTION_CONSTRAINT, evaluated only on a successor the CONSTRAINT keeps. A
        // value an Append cut short stops the run before anything reads it. The rest of the
        // encoding is checked last, as TLC has none and a pruned successor is never packed
        let stop = |o: &mut String, xs: &[String], f: &str| {
            if fault {
                if !xs.is_empty() {
                    writeln!(o, "{ind}    if !({}) {{ break 'b {f}; }}", conj(xs)).unwrap();
                }
            } else if !xs.is_empty() {
                writeln!(
                    o,
                    "{ind}    if !({}) {{ break 'b ({kc} << 2) | OVERFLOW; }}",
                    conj(xs)
                )
                .unwrap();
            }
        };
        let prune = |o: &mut String, xs: &[String]| {
            if !xs.is_empty() {
                let r = if fault {
                    "0".to_string()
                } else {
                    format!("({kc} << 2) | CONSTRAINED")
                };
                writeln!(o, "{ind}    if !({}) {{ break 'b {r}; }}", conj(xs)).unwrap();
            }
        };
        if fault {
            faults(&mut o, &err_faults);
        } else {
            stop(&mut o, &err, "");
        }
        stop(&mut o, &next_cut, "FAULT_OVERFLOW");
        prune(&mut o, &cons);
        if let Some(c) = &sl.constraint {
            // an error evaluating the CONSTRAINT, which TLC raises too: the first check that
            // fails names it
            if fault {
                let each: Vec<(String, &str)> = c
                    .checks
                    .iter()
                    .map(|(s, k)| (s.clone(), fault_code(*k)))
                    .collect();
                faults(&mut o, &each);
            } else {
                let all: Vec<String> = c.checks.iter().map(|(s, _)| s.clone()).collect();
                stop(&mut o, &all, "");
            }
            if c.holds != "true" {
                prune(&mut o, &[format!("({})", c.holds)]);
            }
        }
        if fault {
            faults(&mut o, &action_err_faults);
        } else {
            stop(&mut o, &action_err, "");
        }
        stop(&mut o, &action_cut, "FAULT_OVERFLOW");
        prune(&mut o, &action_cons);
        if fault {
            if !ovf.is_empty() {
                writeln!(
                    o,
                    "{ind}    if !({}) {{ break 'b FAULT_OVERFLOW; }}",
                    conj(&ovf)
                )
                .unwrap();
            }
            // the CONSTRAINT's runtime checks and the VIEW read the packed successor, which
            // an encoding check that passed lets them
            let rt_constraint = m.rt.as_ref().is_some_and(|r| r.constraint.is_some());
            if rt_constraint {
                for (w, off, width, raw) in &sl.writes {
                    let mask = crate::stage::mask(*width) << off;
                    writeln!(
                        o,
                        "{ind}    t[{w}] = (t[{w}] & !{mask:#x}) | ({raw} << {off});"
                    )
                    .unwrap();
                }
                writeln!(
                    o,
                    "{ind}    let cf: u32 = constraint_fault(t);\n{ind}    if cf != 0 {{ break 'b cf; }}"
                )
                .unwrap();
            }
            // an error the VIEW raises is told apart from an overflow only by the run that
            // stops on it, so it stays an overflow, as does a CONSTRAINT check that holds again
            // here
            if rt_constraint || m.view.as_ref().is_some_and(|v| v.ok != "true") {
                end(&mut o, "FAULT_OVERFLOW");
            } else {
                end(&mut o, "0");
            }
            return o;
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
        if let Some(r) = &m.rt
            && r.constraint.is_some()
        {
            // the CONSTRAINT's effects, reads and checks run in the order TLC evaluates them,
            // so a read sees the write before it; an error it raises comes before the pruning
            let pruned = if r.invariants.iter().any(|e| !e.is_empty()) {
                "let _ = invariants_hold(t, &Params); "
            } else {
                ""
            };
            writeln!(
                o,
                "{ind}    let cs: u32 = constraint_status(t);\n{ind}    if cs == 2 {{ break 'b ({kc} << 2) | OVERFLOW; }}\n{ind}    if cs == 1 {{ {pruned}break 'b ({kc} << 2) | CONSTRAINED; }}"
            )
            .unwrap();
        }
        // TLC evaluates the VIEW only on a successor the constraints keep, and stops on its
        // error
        if m.view.as_ref().is_some_and(|v| v.ok != "true") {
            writeln!(
                o,
                "{ind}    if !view_ok(t) {{ break 'b ({kc} << 2) | OVERFLOW; }}"
            )
            .unwrap();
        }
        end(&mut o, &format!("({kc} << 2) | BUILT"));
        o
    };
    // the `fault` tail first, as the cold path a trace takes, then `build`'s, so the slot's
    // statements and guards above are written once for both
    writeln!(o, "{ind}    if fault {{").unwrap();
    o.push_str(&tail(true, &format!("{ind}    ")));
    writeln!(o, "{ind}    }}").unwrap();
    o.push_str(&tail(false, ind));
    write!(o, "{ind}}}").unwrap();
    o
}

/// `pruned_<k>`: the checks TLC still makes on the successor slot `k` builds from `s`, with
/// its cursor at `it`, when CONSTRAINT or ACTION_CONSTRAINT prunes it. They run on the values
/// the slot computes rather than on a packed state, since a value past a CONSTRAINT bound
/// need not fit the layout, and apart from `build` so its hot path stays as it was. The
/// kernels inline it, as the PTX build refuses calls
fn pruned_fn(k: usize, sl: &Slot, p: &Pruned) -> String {
    let trunc: Vec<String> = sl
        .cx
        .checks
        .iter()
        .filter(|(_, c)| *c == Kind::Truncated)
        .map(|(c, _)| format!("({c})"))
        .collect();
    let mut roots: Vec<String> = trunc.clone();
    for i in &p.invs {
        roots.push(i.holds.clone());
        roots.extend(i.errors.iter().cloned());
        roots.extend(i.overflows.iter().cloned());
    }
    for (h, oks) in &p.actions {
        roots.push(h.clone());
        roots.extend(oks.iter().map(|(c, _)| c.clone()));
    }
    let roots: Vec<&str> = roots.iter().map(|s| s.as_str()).collect();
    let mut o = String::new();
    writeln!(
        o,
        "#[cfg_attr(warpspec_gpu_pruned_checks, inline(always))]\n#[cfg_attr(not(warpspec_gpu_pruned_checks), cold, inline(never))]\nfn pruned_{k}(s: &State, it: &[u64]) -> u32 {{"
    )
    .unwrap();
    if sl.cx.family.is_empty() {
        o.push_str("    let _ = it;\n");
    }
    for st in needed(&p.stmts, &roots) {
        writeln!(o, "    {st}").unwrap();
    }
    // a sequence the slot cut short holds no value to check, so the run stops
    if !trunc.is_empty() {
        writeln!(
            o,
            "    if !({}) {{\n        return PRUNED_TRUNCATED;\n    }}",
            conj(&trunc)
        )
        .unwrap();
    }
    // the order `invariants_hold` checks them in, then the `[][A]_v` conjuncts in order
    for (i, inv) in p.invs.iter().enumerate() {
        let i = i + 1;
        if !inv.overflows.is_empty() {
            writeln!(
                o,
                "    if !({}) {{\n        return INV_OVERFLOW | {i};\n    }}",
                conj(&inv.overflows)
            )
            .unwrap();
        }
        if !inv.errors.is_empty() {
            writeln!(
                o,
                "    if !({}) {{\n        return INV_EVAL_ERROR | {i};\n    }}",
                conj(&inv.errors)
            )
            .unwrap();
        }
        if inv.holds != "true" {
            writeln!(o, "    if !({}) {{\n        return {i};\n    }}", inv.holds).unwrap();
        }
    }
    for (a, (h, oks)) in p.actions.iter().enumerate() {
        let a = a + 1;
        // the first check that fails decides how the conjunct failed: INV_EVAL_ERROR marks an
        // error TLC raises, a false Assert with INV_OVERFLOW too, and INV_OVERFLOW alone a
        // value outside the encoding
        for (c, k) in oks {
            let bits = match k.stopping() {
                Kind::Assert => "INV_EVAL_ERROR | INV_OVERFLOW",
                Kind::Overflow => "INV_OVERFLOW",
                _ => "INV_EVAL_ERROR",
            };
            writeln!(
                o,
                "    if !({c}) {{\n        return PRUNED_PROPERTY | {bits} | {a};\n    }}"
            )
            .unwrap();
        }
        if h != "true" {
            writeln!(
                o,
                "    if !({h}) {{\n        return PRUNED_PROPERTY | {a};\n    }}"
            )
            .unwrap();
        }
    }
    o.push_str("    0\n}\n");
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
                if S::PRUNED && c == CONSTRAINED && r >> 2 > 0 {
                    let code = pruned(s, k, &[]);
                    // once per generated copy, as TLC checks and reports each
                    let mut j = r >> 2;
                    while code != 0 && j > 0 {
                        j -= 1;
                        sink.pruned(code);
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
                let from = it;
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
                    if S::PRUNED && c == CONSTRAINED && r >> 2 > 0 {
                        let code = pruned(s, k, &from);
                        // once per generated copy, as TLC checks and reports each
                        let mut j = r >> 2;
                        while code != 0 && j > 0 {
                            j -= 1;
                            sink.pruned(code);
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

/// `successors` for a model that runs TLC's runtime operators: every slot is built in order,
/// each checking its own guards, so the effects TLC evaluates before a false guard still
/// happen, once per state however many slots share them
const SUCCESSORS_RT: &str = r#"/// Every successor of `s`, from every slot in order, all emitted from one call site;
/// returns how many were generated (0 is a deadlock)
#[inline(always)]
pub fn successors<S: Sink>(s: &State, p: &Params, sink: &mut S) -> u32 {
    let x: u64 = rt::expand_begin();
    let mut n = 0u32;
    let mut k = 0u32;
    while k < SLOTS as u32 {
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
            // `pruned` recomputes the slot's values in the same expansion, where the
            // runtime already did each of their effects once and repeats none
            if S::PRUNED && c == CONSTRAINED && r >> 2 > 0 {
                let code = pruned(s, k, &[]);
                // once per generated copy, as TLC checks and reports each
                let mut j = r >> 2;
                while code != 0 && j > 0 {
                    j -= 1;
                    sink.pruned(code);
                }
            }
        }
        k += 1;
    }
    n
}

"#;

/// `SUCCESSORS_RT` for a model with family slots
const SUCCESSORS_RT_FAMILY: &str = r#"/// Every successor of `s`, from every slot in order or per value a family slot walks, all
/// emitted from one call site; returns how many were generated (0 is a deadlock)
#[inline(always)]
pub fn successors<S: Sink>(s: &State, p: &Params, sink: &mut S) -> u32 {
    let x: u64 = rt::expand_begin();
    let mut n = 0u32;
    let mut k = 0u32;
    while k < SLOTS as u32 {
        let mut it = [0u64; FAM];
        loop {
            let from = it;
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
                // as in `SUCCESSORS_RT`, the recomputed values repeat no effect
                if S::PRUNED && c == CONSTRAINED && r >> 2 > 0 {
                    let code = pruned(s, k, &from);
                    // once per generated copy, as TLC checks and reports each
                    let mut j = r >> 2;
                    while code != 0 && j > 0 {
                        j -= 1;
                        sink.pruned(code);
                    }
                }
            }
            if cursor_done(&it) {
                break;
            }
        }
        k += 1;
    }
    n
}

"#;

/// `rt_start` and `RT_ONE_WORKER`, for a model that runs TLC's runtime operators
fn rt_items(o: &mut String, r: &crate::rt::RtModel) {
    writeln!(
        o,
        "/// Whether the search runs on one worker, as a model that writes TLC's registers must\npub const RT_ONE_WORKER: bool = {};\n",
        r.one_worker
    )
    .unwrap();
    writeln!(
        o,
        "/// Prints and sets what Init and the CONSTRAINT on its states printed and set, which\n/// the generator evaluated, as a run starts\npub fn rt_start() -> u64 {{"
    )
    .unwrap();
    let mut n = 0usize;
    let mut tmp = |o: &mut String, expr: String| {
        writeln!(o, "    let r{n}: u64 = {expr};").unwrap();
        n += 1;
        format!("r{}", n - 1)
    };
    for x in &r.start {
        match &x.what {
            crate::rt::StartKind::Set(i, v) => {
                tmp(o, format!("rt::reg_set(true, 0u64, {i}i64, {v}i64)"));
            }
            crate::rt::StartKind::Print(parts) => {
                let mut t = tmp(o, "rt::pr_begin(true, 0u64)".into());
                for (k, part) in parts.iter().enumerate() {
                    if k > 0 {
                        t = tmp(o, format!("rt::pr_next({t}, true)"));
                    }
                    for chunk in part.as_bytes().chunks(8) {
                        let mut b = [0u8; 8];
                        b[..chunk.len()].copy_from_slice(chunk);
                        let word = u64::from_le_bytes(b);
                        t = tmp(
                            o,
                            format!("rt::pr_text({t}, true, {word:#x}u64, {}u32)", chunk.len()),
                        );
                    }
                }
                tmp(o, format!("rt::pr_end({t}, true)"));
            }
        }
    }
    o.push_str("    0\n}\n\n");
}

pub fn file(m: &Model, r: &Report) -> String {
    let w = m.layout.words;
    let n = m.slots.len();
    let mw = n.div_ceil(64).max(1);
    let mut o = String::new();
    writeln!(
        o,
        "//! Generated by tla-gpu-gen from {} with {}; do not edit",
        text::comment(&r.spec),
        text::comment(&r.cfg)
    )
    .unwrap();
    writeln!(o, "//!").unwrap();
    writeln!(o, "//! Types:").unwrap();
    for t in &r.types {
        writeln!(o, "//! - {}", text::comment(t)).unwrap();
    }
    if !r.notes.is_empty() {
        writeln!(o, "//!").unwrap();
        writeln!(o, "//! Notes:").unwrap();
        for t in &r.notes {
            writeln!(o, "//! - {}", text::comment(t)).unwrap();
        }
    }
    writeln!(o, "//!").unwrap();
    writeln!(
        o,
        "//! Layout, {w} words ([c] marks a bound from CONSTRAINT):"
    )
    .unwrap();
    for l in &m.layout.table {
        writeln!(o, "//! - {}", text::comment(l)).unwrap();
    }
    writeln!(o, "//!").unwrap();
    writeln!(o, "//! Slots:").unwrap();
    for (k, s) in m.slots.iter().enumerate() {
        // an action with no label of its own leaves no trailing space
        let line = format!("//! - {k}: {}", text::comment(&s.label));
        writeln!(o, "{}", line.trim_end()).unwrap();
    }
    o.push_str(
        r#"#![allow(dead_code, unused_parens, unused_variables, unused_labels, unused_mut, clippy::all)]

"#,
    );
    if let Some(p) = &m.intern {
        o.push_str(&crate::stage::dynv::Seeds::emit(p));
        o.push('\n');
    }
    if let Some(rt) = &m.rt {
        // the runner's `models!` puts the checker's runtime beside the model
        o.push_str("use super::ws_rt as rt;\n\n");
        rt_items(&mut o, rt);
    }
    writeln!(o, "/// Words per state\npub const W: usize = {w};").unwrap();
    writeln!(o, "/// Action slots, and the u64 words of the enabled mask\npub const SLOTS: usize = {n};\npub const MASK_WORDS: usize = {mw};").unwrap();
    writeln!(
        o,
        "/// The cfg's CHECK_DEADLOCK\npub const CHECK_DEADLOCK: bool = {};",
        m.check_deadlock
    )
    .unwrap();
    writeln!(
        o,
        "/// Whether `fingerprint` reduces by the cfg's SYMMETRY\npub const SYMMETRY: bool = {};",
        m.canon.is_some()
    )
    .unwrap();
    let names: Vec<String> = m
        .layout
        .vars
        .iter()
        .map(|(n, _)| text::str_lit(n))
        .collect();
    writeln!(
        o,
        "/// The state variables, in the order `trace::var` numbers them\npub const VAR_NAMES: &[&str] = &[{}];",
        names.join(", ")
    )
    .unwrap();
    let acts: Vec<String> = m
        .slots
        .iter()
        .map(|s| text::str_lit(s.cx.act.name.as_deref().unwrap_or("Next")))
        .collect();
    writeln!(
        o,
        "/// The TLC action each slot belongs to: the call with its constant arguments where TLC\n/// splits Next into one (`Send(p1,0)`), which a counterexample prints as its operator\npub const SLOT_NAMES: &[&str] = &[{}];",
        acts.join(", ")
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
    /// Whether `successors` runs the checks TLC still makes on a successor CONSTRAINT or
    /// ACTION_CONSTRAINT prunes, and reports their failures to `pruned`
    const PRUNED: bool;
    /// A successor CONSTRAINT or ACTION_CONSTRAINT pruned failed a check TLC still makes on
    /// it, with the code `pruned` gives; called once for each time the successor is generated
    fn pruned(&mut self, code: u32);
}

const BUILT: u32 = 0;
const CONSTRAINED: u32 = 1;
const DISABLED: u32 = 2;
const OVERFLOW: u32 = 3;

/// `fault`'s codes: a value outside the state encoding, an error TLC raises, a false Assert
pub const FAULT_OVERFLOW: u32 = 1;
pub const FAULT_EVAL: u32 = 2;
pub const FAULT_ASSERT: u32 = 3;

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
    writeln!(o, "];\n/// Init's states as TLC counts them generated, before the CONSTRAINT\npub const INIT_GENERATED: u64 = {};", m.init_generated).unwrap();
    // no blank line before either, so a model without a VIEW, whose checkpoint identity
    // leaves out their `false` lines, hashes as before they were added
    writeln!(o, "/// Whether TLC stops with an error evaluating the VIEW of the initial state after the last of\n/// `INIT`, once `INIT` is checked\npub const INIT_ERROR: bool = {};", m.init_error == Some(InitStop::View)).unwrap();
    let init_eval = match &m.init_error {
        Some(InitStop::Eval(why)) => why.as_str(),
        Some(InitStop::View) | None => "",
    };
    writeln!(o, "/// TLC's error the branch of Init after the last of `INIT` raises, once `INIT` is checked, or\n/// empty where none does\npub const INIT_EVAL_ERROR: &str = {init_eval:?};").unwrap();
    writeln!(o, "/// Whether the cfg's VIEW fingerprints the states, so one fingerprint can stand for several\npub const VIEW: bool = {};\n", m.view.is_some()).unwrap();
    let init_pruned: Vec<String> = m
        .init_pruned
        .iter()
        .map(|(f, _)| match f {
            InitFail::Invariant { at, error: false } => (at + 1).to_string(),
            InitFail::Invariant { at, error: true } => format!("INV_EVAL_ERROR | {}", at + 1),
            InitFail::Property { at, error: false } => format!("PRUNED_PROPERTY | {}", at + 1),
            InitFail::Property { at, error: true } => {
                format!("PRUNED_PROPERTY | INV_EVAL_ERROR | {}", at + 1)
            }
        })
        .collect();
    writeln!(o, "/// Init's states the CONSTRAINT prunes that fail a check TLC still makes on them, one\n/// code each: an `invariants_hold` code, or `PRUNED_PROPERTY` | 1 + an index into `live::INIT`\npub const INIT_PRUNED: &[u32] = &[{}];\n", init_pruned.join(", ")).unwrap();
    // the test gpu::oxide_pruned_checks makes: a `pruned_<k>` function or a pruned initial state
    let pruned_checks = m.slots.iter().any(|s| s.pruned.is_some()) || !m.init_pruned.is_empty();
    writeln!(o, "/// Whether CONSTRAINT or ACTION_CONSTRAINT prunes states TLC still checks: a slot with a\n/// `pruned` check or an `INIT_PRUNED` state\npub const HAS_PRUNED_CHECKS: bool = {pruned_checks};\n").unwrap();

    // enabled
    writeln!(o, "/// Bit k of word k / 64 set when slot k's guards over the current state hold\n#[inline(always)]\npub fn enabled(s: &State) -> [u64; MASK_WORDS] {{\n    let mut m = [0u64; MASK_WORDS];").unwrap();
    for (k, sl) in m.slots.iter().enumerate() {
        let pre: Vec<String> = sl.cx.pre.iter().map(|c| format!("({c})")).collect();
        let roots: Vec<&str> = pre.iter().map(|s| s.as_str()).collect();
        // an action with no label of its own leaves no trailing space
        let line = format!("        // {}", text::comment(&sl.label));
        writeln!(o, "    {{\n{}", line.trim_end()).unwrap();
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
    // a slot's code is its own function, which `build`, `fault` and `successors_inline` all
    // call, so it is written once; `build`'s hot path inlines it with `fault` false
    let call = |k: usize, fault: bool| {
        let it = if m.slots[k].cx.family.is_empty() {
            ""
        } else {
            "it, "
        };
        format!("slot_{k}(s, t, {it}{fault})")
    };
    for k in 0..n {
        writeln!(o, "        {k} => {},", call(k, false)).unwrap();
    }
    writeln!(o, "        _ => OVERFLOW,\n    }}\n}}\n").unwrap();
    // fault: `build`'s checks told apart, for the trace of a run an OVERFLOW stopped
    let sig = if families {
        "s: &State, t: &mut State, k: u32, it: &mut [u64; FAM]"
    } else {
        "s: &State, t: &mut State, k: u32"
    };
    writeln!(o, "/// The `FAULT_*` code of the first check that stops the run as slot `k` builds its successor\n/// from `s`, as `build` does, which reports any of them as OVERFLOW; 0 when none does\npub fn fault({sig}) -> u32 {{\n    match k {{").unwrap();
    for k in 0..n {
        writeln!(o, "        {k} => {},", call(k, true)).unwrap();
    }
    writeln!(o, "        _ => FAULT_OVERFLOW,\n    }}\n}}\n").unwrap();
    for k in 0..n {
        let it = if m.slots[k].cx.family.is_empty() {
            ""
        } else {
            " it: &mut [u64; FAM],"
        };
        writeln!(
            o,
            "/// Slot {k}: `build`'s code for it, or with `fault` its checks told apart\n#[inline(always)]\nfn slot_{k}(s: &State, t: &mut State,{it} fault: bool) -> u32 {{\n    {}\n}}\n",
            slot_body(m, k, "    ")
        )
        .unwrap();
    }
    writeln!(o, "/// The code of the first check TLC still makes that fails on the successor slot `k`\n/// builds from `s`, with its cursor at `it`, when CONSTRAINT or ACTION_CONSTRAINT prunes it:\n/// an `invariants_hold` code, `PRUNED_PROPERTY` | 1 + an index into `live::ACTION`, or\n/// `PRUNED_TRUNCATED`; 0 when every check holds\n#[cfg_attr(warpspec_gpu_pruned_checks, inline(always))]\npub fn pruned(s: &State, k: u32, it: &[u64]) -> u32 {{\n    match k {{").unwrap();
    for (k, sl) in m.slots.iter().enumerate() {
        if sl.pruned.is_some() {
            writeln!(o, "        {k} => pruned_{k}(s, it),").unwrap();
        }
    }
    writeln!(o, "        _ => 0,\n    }}\n}}\n").unwrap();
    for (k, sl) in m.slots.iter().enumerate() {
        if let Some(p) = &sl.pruned {
            writeln!(o, "{}", pruned_fn(k, sl, p)).unwrap();
        }
    }

    o.push_str(match (m.rt.is_some(), families) {
        (false, false) => SUCCESSORS,
        (false, true) => SUCCESSORS_FAMILY,
        (true, false) => SUCCESSORS_RT,
        (true, true) => SUCCESSORS_RT_FAMILY,
    });

    // inline ablation
    writeln!(o, "/// `successors` with the emit code at every slot, the ablation\n#[inline(always)]\npub fn successors_inline<S: Sink>(s: &State, p: &Params, sink: &mut S) -> u32 {{").unwrap();
    if m.rt.is_some() {
        // the runtime's effects happen in slot order, which only `successors` keeps
        o.push_str("    successors(s, p, sink)\n}\n\n");
    } else {
        o.push_str("    let m = enabled(s);\n    let mut n = 0u32;\n");
    }
    for k in (0..n).filter(|_| m.rt.is_none()) {
        // a slot with nothing to check when pruned needs no call, as `pruned` returns 0 for it
        let checked = m.slots[k].pruned.is_some();
        let pruned_call = |k: usize, it: &str| {
            if checked {
                format!(
                    "            if S::PRUNED && c == CONSTRAINED && r >> 2 > 0 {{\n                let code = pruned_{k}(s, {it});\n                // once per generated copy, as TLC checks and reports each\n                let mut j = r >> 2;\n                while code != 0 && j > 0 {{\n                    j -= 1;\n                    sink.pruned(code);\n                }}\n            }}\n"
                )
            } else {
                String::new()
            }
        };
        if !m.slots[k].cx.family.is_empty() {
            let from = if checked {
                "        let from = *it;\n"
            } else {
                ""
            };
            writeln!(o, "    if (m[{}] >> {}) & 1 != 0 {{\n        let mut it = [0u64; FAM];\n        let it = &mut it;\n        loop {{\n{from}        let mut t = *s;\n        let t = &mut t;\n        let r: u32 = slot_{k}(s, t, it, false);", k / 64, k % 64).unwrap();
            writeln!(o, "        let c = r & 3;\n        if c != DISABLED {{\n            let mut j = r >> 2;\n            while j > 0 {{\n                j -= 1;\n                n += 1;\n                sink.generated();\n                if c == BUILT {{\n                    sink.emit(t);\n                }} else if c == OVERFLOW {{\n                    sink.overflow();\n                }}\n            }}\n{}        }}\n        if cursor_done(it) {{\n            break;\n        }}\n        }}\n    }}", pruned_call(k, "&from")).unwrap();
            continue;
        }
        writeln!(o, "    if (m[{}] >> {}) & 1 != 0 {{\n        let mut t = *s;\n        let t = &mut t;\n        let r: u32 = slot_{k}(s, t, false);", k / 64, k % 64).unwrap();
        writeln!(o, "        let c = r & 3;\n        if c != DISABLED {{\n            let mut j = r >> 2;\n            while j > 0 {{\n                j -= 1;\n                n += 1;\n                sink.generated();\n                if c == BUILT {{\n                    sink.emit(t);\n                }} else if c == OVERFLOW {{\n                    sink.overflow();\n                }}\n            }}\n{}        }}\n    }}", pruned_call(k, "&[]")).unwrap();
    }
    if m.rt.is_none() {
        writeln!(o, "    n\n}}\n").unwrap();
    }

    if let Some(v) = &m.view
        && v.ok != "true"
    {
        writeln!(o, "/// Whether evaluating the cfg's VIEW on `s` raises no error TLC reports and gives a value its\n/// encoding holds\n#[inline(always)]\nfn view_ok(s: &State) -> bool {{").unwrap();
        for st in needed(&v.stmts, &[v.ok.as_str()]) {
            writeln!(o, "    {st}").unwrap();
        }
        writeln!(o, "    {}\n}}\n", v.ok).unwrap();
    }
    if let Some(r) = &m.rt
        && let Some(c) = &r.constraint
    {
        // TLC checks the invariants on a successor the CONSTRAINT prunes too, so what they
        // print is printed; the pruned checks leave out an invariant that runs TLC's
        // operators, which the generator refuses where it may fail
        writeln!(o, "/// The CONSTRAINT conjuncts not compiled into bounds, evaluated as TLC evaluates them:\n/// 0 when they hold, 1 when they prune the state, 2 when a check they raised fails\n#[inline(always)]\nfn constraint_status(t: &State) -> u32 {{").unwrap();
        let mut roots: Vec<&str> = vec![&c.holds, &c.checks];
        roots.extend(c.effects.iter().map(String::as_str));
        for s in needed(&c.stmts, &roots) {
            writeln!(o, "    {s}").unwrap();
        }
        writeln!(o, "    if !({}) {{\n        2\n    }} else if !({}) {{\n        1\n    }} else {{\n        0\n    }}\n}}\n", c.checks, c.holds).unwrap();
        // the cold path's twin, which names the first check that fails in evaluation order
        writeln!(o, "/// The `FAULT_*` code of the first check evaluating the CONSTRAINT's conjuncts on `t` raises\n/// that fails, in the order TLC evaluates them; 0 when every one holds\n#[inline(never)]\nfn constraint_fault(t: &State) -> u32 {{").unwrap();
        let mut roots: Vec<&str> = vec![&c.checks];
        roots.extend(c.effects.iter().map(String::as_str));
        for s in needed(&c.stmts, &roots) {
            writeln!(o, "    {s}").unwrap();
        }
        for (i, (check, k)) in c.each.iter().enumerate() {
            let head = if i == 0 { "    if" } else { " else if" };
            write!(o, "{head} !{check} {{\n        {}\n    }}", fault_code(*k)).unwrap();
        }
        if c.each.is_empty() {
            writeln!(o, "    0\n}}\n").unwrap();
        } else {
            writeln!(o, " else {{\n        0\n    }}\n}}\n").unwrap();
        }
    }
    let inv = &m.invariants;
    let names: Vec<String> = inv.each.iter().map(|i| text::str_lit(&i.name)).collect();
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
/// Set in the code of a failed check on a pruned state (`Sink::pruned`, `INIT_PRUNED`) when it
/// names a PROPERTY conjunct rather than an invariant; then `INV_EVAL_ERROR` marks an error
/// evaluating it that TLC raises, a false Assert with `INV_OVERFLOW` too, and `INV_OVERFLOW`
/// alone a value outside the encoding
pub const PRUNED_PROPERTY: u32 = 1 << 28;
/// The code `Sink::pruned` takes for a pruned successor whose sequence the slot cut short at
/// its capacity, so no check can run on it: an encoding overflow
pub const PRUNED_TRUNCATED: u32 = 1 << 27;

/// The cfg's INVARIANTs in order: 0 when every one holds, else the 1-based index into
/// `INVARIANT_NAMES` of the first that fails, with `INV_OVERFLOW` or `INV_EVAL_ERROR` set
/// when a check its evaluation raised failed
#[inline(always)]
pub fn invariants_hold(s: &State, p: &Params) -> u32 {
"#,
    );
    fn roots_of(i: &crate::Invariant) -> Vec<&str> {
        let mut roots: Vec<&str> = vec![&i.holds];
        roots.extend(i.errors.iter().map(|c| c.as_str()));
        roots.extend(i.overflows.iter().map(|c| c.as_str()));
        roots
    }
    if m.rt.is_none() {
        let roots: Vec<&str> = inv.each.iter().flat_map(roots_of).collect();
        for s in needed(&inv.stmts, &roots) {
            writeln!(o, "    {s}").unwrap();
        }
    }
    // with the runtime's effects, each invariant's code runs only once those before it hold,
    // as TLC stops at the first that fails
    let mut emitted: HashSet<String> = HashSet::new();
    // a failed check leaves the invariant's value meaningless, so it is reported first
    for (k, i) in inv.each.iter().enumerate() {
        if let Some(r) = &m.rt {
            let mut roots = roots_of(i);
            roots.extend(r.invariants[k].iter().map(String::as_str));
            for s in needed(&inv.stmts, &roots) {
                if emitted.insert(s.clone()) {
                    writeln!(o, "    {s}").unwrap();
                }
            }
        }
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

    // a plain u32 index rather than a callback, so the GPU and CPU lowerings translate it too
    o.push_str(
        r#"/// The `invariants_hold` code of the cfg's INVARIANT at the 1-based index `k` into
/// `INVARIANT_NAMES` alone, 0 when it holds, so TLC's `-continue` can check every one on an
/// initial state. A model with TLC's runtime effects gives 0, as each invariant's effects run
/// only as `invariants_hold` runs them, and the runner checks it that way
pub fn invariant_failed(s: &State, p: &Params, k: u32) -> u32 {
"#,
    );
    if m.rt.is_none() {
        let roots: Vec<&str> = inv.each.iter().flat_map(roots_of).collect();
        for s in needed(&inv.stmts, &roots) {
            writeln!(o, "    {s}").unwrap();
        }
        // a failed check first, as in `invariants_hold`
        for (k, i) in inv.each.iter().enumerate() {
            let k = k + 1;
            let mut body = String::new();
            if !i.overflows.is_empty() {
                writeln!(
                    body,
                    "        if !({}) {{\n            return INV_OVERFLOW | {k};\n        }}",
                    conj(&i.overflows)
                )
                .unwrap();
            }
            if !i.errors.is_empty() {
                writeln!(
                    body,
                    "        if !({}) {{\n            return INV_EVAL_ERROR | {k};\n        }}",
                    conj(&i.errors)
                )
                .unwrap();
            }
            if i.holds != "true" {
                writeln!(
                    body,
                    "        if !({}) {{\n            return {k};\n        }}",
                    i.holds
                )
                .unwrap();
            }
            if !body.is_empty() {
                write!(o, "    if k == {k} {{\n{body}    }}\n").unwrap();
            }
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
    if let Some(c) = &m.content_fp {
        o.push_str(c);
    } else if let Some(v) = &m.view {
        // the view's own words, computed here rather than stored in the state, so W and the
        // frontier stay as without a VIEW; `view_ok` has held on every state hashed
        o.push_str(
            r#"/// 64-bit fingerprint of the cfg's VIEW of `s`, packed into words of its own: states with one
/// view share it, and it is never 0 (0 marks an empty slot)
#[inline(always)]
pub fn fingerprint(s: &State) -> u64 {
"#,
        );
        let roots: Vec<&str> = v.writes.iter().map(|w| w.3.as_str()).collect();
        for st in needed(&v.stmts, &roots) {
            writeln!(o, "    {st}").unwrap();
        }
        writeln!(o, "    let mut view = [0u64; {}];", v.words).unwrap();
        for (w, off, _, raw) in &v.writes {
            writeln!(o, "    view[{w}] |= ({raw}) << {off};").unwrap();
        }
        if v.one_word {
            o.push_str("    fmix(0x9e37_79b9_7f4a_7c15 ^ view[0])\n}\n\n");
        } else {
            o.push_str("    let mut h = 0x243f_6a88_85a3_08d3u64;\n");
            for i in 0..v.words {
                writeln!(o, "    h = fmix(h ^ view[{i}]);").unwrap();
            }
            o.push_str("    if h == 0 { 1 } else { h }\n}\n\n");
        }
    } else if w == 1 && m.layout.used_bits(0) < 64 {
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
    o.push_str(&trace_module(m, families));
    o.push_str(
        r#"
/// Slot for fingerprint `fp` in a table of `cap` slots (cap <= 2^32)
#[inline(always)]
pub fn slot_of(fp: u64, cap: u64) -> u64 {
    ((fp >> 32) * cap) >> 32
}
"#,
    );
    live(&mut o, &m.live);
    let helpers = sparse_helpers(&o);
    o.push_str(&helpers);
    o
}

/// The sparse-set helpers the model's code `o` calls, one copy per size: `sp_build_K_L` for
/// each `K` slots built from `L` candidates, `sp_keep_K` for each `K`. They are spelled out
/// per size rather than over const generics, which the MSL lowering (warpspec-lir) lacks
fn sparse_helpers(o: &str) -> String {
    // the digits and underscores of each call's suffix, such as "16_20" in sp_build_16_20(
    let sizes = |prefix: &str| -> BTreeSet<String> {
        o.match_indices(prefix)
            .filter_map(|(i, _)| {
                let rest = &o[i + prefix.len()..];
                let end = rest.find(|c: char| !c.is_ascii_digit() && c != '_')?;
                (end > 0 && rest[end..].starts_with('(')).then(|| rest[..end].to_string())
            })
            .collect()
    };
    let mut out = String::new();
    for kl in sizes("sp_build_") {
        let Some((k, l)) = kl.split_once('_') else {
            continue;
        };
        out.push_str(
            &SP_BUILD
                .replace("SP_KL", &kl)
                .replace("SP_K", k)
                .replace("SP_L", l),
        );
    }
    for k in sizes("sp_keep_") {
        out.push_str(&SP_KEEP.replace("SP_K", &k));
    }
    out
}

/// The helper sparse sets (`Ty::Sparse`) are built with, for `SP_K` slots and `SP_L`
/// candidates. A candidate past the largest member so far, as each of an already sorted set's
/// keys is, appends; any other is placed by a scan and the members above it move up one. It
/// indexes its slots only below the count, which stays at most `SP_K`, so it has no panics on
/// the GPU, where the slots may live in local memory
const SP_BUILD: &str = r#"
/// The distinct keys of `xs` whose `ok` holds, sorted ascending into SP_K slots with the rest
/// 0; their count; and whether any were left out for want of room
#[inline(always)]
fn sp_build_SP_KL(xs: [u64; SP_L], ok: [bool; SP_L]) -> ([u64; SP_K], u64, bool) {
    let mut a = [0u64; SP_K];
    let mut n = 0usize;
    let mut last = 0u64;
    let mut over = false;
    let mut j = 0;
    while j < SP_L {
        let x = xs[j];
        if ok[j] {
            if n == 0 || last < x {
                if n < SP_K {
                    a[n] = x;
                    n += 1;
                    last = x;
                } else {
                    over = true;
                }
            } else {
                // last >= x, so the scan stops below n
                let mut i = 0;
                while a[i] < x {
                    i += 1;
                }
                if a[i] != x {
                    if n < SP_K {
                        let mut m = n;
                        while m > i {
                            a[m] = a[m - 1];
                            m -= 1;
                        }
                        a[i] = x;
                        n += 1;
                    } else {
                        over = true;
                    }
                }
            }
        }
        j += 1;
    }
    (a, n as u64, over)
}
"#;

/// The helper sparse sets are filtered with, for `SP_K` slots
const SP_KEEP: &str = r#"
/// The keys of `a` whose `keep` holds, in order, into the first slots with the rest 0, and
/// their count
#[inline(always)]
fn sp_keep_SP_K(a: [u64; SP_K], keep: [bool; SP_K]) -> ([u64; SP_K], u64) {
    let mut b = [0u64; SP_K];
    let mut n = 0usize;
    let mut j = 0;
    while j < SP_K {
        // n <= j, so the slot written is below SP_K
        if keep[j] {
            b[n] = a[j];
            n += 1;
        }
        j += 1;
    }
    (b, n as u64)
}
"#;

/// Bytes of code up to which consecutive liveness atoms share one part of `live::state` or
/// `live::step`; an atom larger than this is a part alone
const LIVE_PART_BYTES: usize = 16 << 10;

/// The atoms of `sizes` bytes of code each, in their order, cut into runs of at most
/// `LIVE_PART_BYTES`, or of one larger atom
fn live_parts(sizes: &[usize]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let (mut start, mut bytes) = (0, 0);
    for (k, &n) in sizes.iter().enumerate() {
        if k > start && bytes + n > LIVE_PART_BYTES {
            out.push(start..k);
            (start, bytes) = (k, 0);
        }
        bytes += n;
    }
    if start < sizes.len() {
        out.push(start..sizes.len());
    }
    out
}

/// The `live` module: the liveness pass's atoms, fairness and tableaux. The host's liveness
/// pass reads all of it; the GPU's (host/src/fair.rs, kernels/src/lib.rs) evaluates the atoms
/// on the device, so they are inlined like the successor function. `state` and `step` call
/// their atoms in parts, `live_state_<p>` and `live_step_<p>`, of about `LIVE_PART_BYTES`
/// each: a model's atoms can be tens of MB, which the Cranelift JIT compiles part by part, in
/// parallel (cranelift/src/live.rs), rather than as one function of every atom. The parts
/// read only `s`, `t`, `init`, `real` and `out`, and every statement in them is pure and
/// total, so a part recomputing a statement another part also reads changes nothing but the
/// time
fn live(o: &mut String, l: &crate::liveness::LiveCode) {
    let strs = |xs: &[String]| {
        xs.iter()
            .map(|x| text::str_lit(x))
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

    // state atoms, in parts that `state` calls in order
    let deps = Deps::new(&l.state_stmts);
    let mut atoms: Vec<(Vec<usize>, String)> = Vec::new();
    for (k, (h, oks)) in l.state.iter().enumerate() {
        let mut roots: Vec<&str> = vec![h];
        roots.extend(oks.iter().map(|c| c.as_str()));
        // TLC evaluates an initial-state conjunct on the initial states alone
        let only = if l.init_only.get(k).copied().unwrap_or(false) {
            "init && "
        } else {
            ""
        };
        let mut code = String::new();
        if !oks.is_empty() {
            writeln!(
                code,
                "        if {only}!({}) {{\n            return {};\n        }}",
                conj(oks),
                k + 1
            )
            .unwrap();
        }
        writeln!(
            code,
            "        if {only}{h} {{\n            out[{}] |= 1 << {};\n        }}",
            k / 64,
            k % 64
        )
        .unwrap();
        atoms.push((deps.needed(&roots), code));
    }
    let sizes: Vec<usize> = atoms
        .iter()
        .map(|(idx, code)| code.len() + idx.iter().map(|&i| l.state_stmts[i].len()).sum::<usize>())
        .collect();
    let parts = live_parts(&sizes);
    for (p, r) in parts.iter().enumerate() {
        writeln!(
            o,
            "    /// State atoms {} to {} of `state`, over the statements they read
    #[inline(always)]
    fn live_state_{p}(s: &State, init: bool, out: &mut [u64]) -> u32 {{",
            r.start,
            r.end - 1
        )
        .unwrap();
        // the statements in the order the atoms were staged, which is an order they define in
        let idx: BTreeSet<usize> = atoms[r.clone()]
            .iter()
            .flat_map(|(idx, _)| idx.iter().copied())
            .collect();
        for i in idx {
            writeln!(o, "        {}", l.state_stmts[i]).unwrap();
        }
        for (_, code) in &atoms[r.clone()] {
            o.push_str(code);
        }
        writeln!(o, "        0\n    }}\n").unwrap();
    }
    // a part returns as `state` and `step` do, and the first error stops the parts after it
    let calls = |o: &mut String, name: &str, n: usize, args: &str| {
        for p in 0..n {
            writeln!(
                o,
                "        let e{p} = {name}_{p}({args});\n        if e{p} != 0 {{\n            return e{p};\n        }}"
            )
            .unwrap();
        }
        writeln!(o, "        0\n    }}\n").unwrap();
    };
    writeln!(
        o,
        "    /// Sets bit k of `out` when state atom k holds in `s`; returns 0, or 1 + the index of
    /// the first atom whose evaluation raised an error. Atoms only initial-state conjuncts
    /// read are evaluated where `init` is set. The atoms are in parts, `live_state_<p>`, which
    /// a backend may compile apart
    #[inline(always)]
    pub fn state(s: &State, init: bool, out: &mut [u64]) -> u32 {{"
    )
    .unwrap();
    calls(o, "live_state", parts.len(), "s, init, out");

    // step atoms, each staged on its own, in parts that `step` calls in order
    // TLC checks [][A]_v conjuncts as it generates each transition, before any liveness
    // predicate, so their errors must come before any other atom's
    let mut order: Vec<usize> = Vec::new();
    for &(_, k) in &l.actions {
        if !order.contains(&k) {
            order.push(k);
        }
    }
    // the [][A]_v conjuncts' atoms come first
    let actions = order.len();
    order.extend((0..l.step.len()).filter(|k| !l.actions.iter().any(|&(_, a)| a == *k)));
    let mut steps: Vec<String> = Vec::new();
    for &k in &order {
        let (stmts, h, oks) = &l.step[k];
        let oks: Vec<String> = oks.iter().map(|(c, _)| c.clone()).collect();
        let mut roots: Vec<&str> = vec![h];
        roots.extend(oks.iter().map(|c| c.as_str()));
        let mut code = String::new();
        // TLC checks a PROPERTY's [][A]_v only on the transitions it generates
        if l.real_only.get(k).copied().unwrap_or(false) {
            writeln!(code, "        if real {{").unwrap();
        } else {
            writeln!(code, "        {{").unwrap();
        }
        for st in needed(stmts, &roots) {
            writeln!(code, "            {st}").unwrap();
        }
        if !oks.is_empty() {
            writeln!(
                code,
                "            if !({}) {{\n                return {};\n            }}",
                conj(&oks),
                k + 1
            )
            .unwrap();
        }
        writeln!(code, "            if {h} {{\n                out[{}] |= 1 << {};\n            }}\n        }}", k / 64, k % 64).unwrap();
        steps.push(code);
    }
    let parts = live_parts(&steps.iter().map(String::len).collect::<Vec<_>>());
    for (p, r) in parts.iter().enumerate() {
        writeln!(
            o,
            "    /// Step atoms {} of `step`, in its order
    #[inline(always)]
    fn live_step_{p}(s: &State, t: &State, real: bool, out: &mut [u64]) -> u32 {{",
            order[r.clone()]
                .iter()
                .map(|k| k.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
        .unwrap();
        for code in &steps[r.clone()] {
            o.push_str(code);
        }
        writeln!(o, "        0\n    }}\n").unwrap();
    }
    writeln!(
        o,
        "    /// Sets bit k of `out` when step atom k holds on the step `s -> t`; returns 0, or 1 +
    /// the index of the first atom whose evaluation raised an error. A PROPERTY's `[][A]_v`
    /// conjuncts are evaluated first, in order, where `real` is set, on a transition Next
    /// generated. The atoms are in parts, `live_step_<p>`, as `state`'s are
    #[inline(always)]
    pub fn step(s: &State, t: &State, real: bool, out: &mut [u64]) -> u32 {{"
    )
    .unwrap();
    calls(o, "live_step", parts.len(), "s, t, real, out");

    // step_fault: the [][A]_v conjuncts' checks again, told apart, on the cold path a run
    // takes once `step` reported one of them raised an error
    writeln!(
        o,
        "    /// The `FAULT_*` code of the first check that fails among the PROPERTY's `[][A]_v`
    /// conjuncts on the transition `s -> t`, in the order `step` evaluates them; 0 when none
    pub fn step_fault(s: &State, t: &State) -> u32 {{"
    )
    .unwrap();
    for &k in &order[..actions] {
        let (stmts, _, oks) = &l.step[k];
        let roots: Vec<&str> = oks.iter().map(|(c, _)| c.as_str()).collect();
        writeln!(o, "        {{").unwrap();
        for st in needed(stmts, &roots) {
            writeln!(o, "            {st}").unwrap();
        }
        for (c, kind) in oks {
            writeln!(
                o,
                "            if !{c} {{\n                return {};\n            }}",
                fault_code(*kind)
            )
            .unwrap();
        }
        writeln!(o, "        }}").unwrap();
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
            .map(|(n, k)| format!("({}, {k})", text::str_lit(n)))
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
    // the kernels take no constant holding a string, so they read the atoms from here
    let atoms: Vec<u32> = l.actions.iter().map(|&(_, k)| k as u32).collect();
    writeln!(
        o,
        "    /// The step atoms of `ACTION`, in order
    pub const ACTION_ATOMS: [u32; {}] = [{}];",
        atoms.len(),
        nums(&atoms)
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
            "        ({}, &[{}], &[{}]),",
            text::str_lit(name),
            nodes.join(", "),
            acc.join(", ")
        )
        .unwrap();
    }
    writeln!(o, "    ];\n}}").unwrap();
}

/// The constants of the enum and set universes a decoder reads, each emitted once as a
/// `u<k>` function from index to value
#[derive(Default)]
struct Univs(Vec<Rc<Univ>>);

impl Univs {
    fn ix(&mut self, u: &Rc<Univ>) -> usize {
        match self.0.iter().position(|x| x.list == u.list) {
            Some(k) => k,
            None => {
                self.0.push(u.clone());
                self.0.len() - 1
            }
        }
    }
}

/// How deep `Visit::open` calls nest for constant `c`
fn cv_depth(c: &CV) -> usize {
    match c {
        CV::Tup(xs) | CV::Set(xs) => 1 + xs.iter().map(cv_depth).max().unwrap_or(0),
        CV::Rec(fs) => 1 + fs.iter().map(|(_, x)| cv_depth(x)).max().unwrap_or(0),
        CV::Fun(kv) => {
            1 + kv
                .iter()
                .map(|(k, x)| cv_depth(k).max(cv_depth(x)))
                .max()
                .unwrap_or(0)
        }
        CV::Sym(_) => listed(c).map_or(0, |xs| cv_depth(&CV::Set(xs))),
        _ => 0,
    }
}

/// A state holds at most this many members of a described set before it prints as its
/// description rather than listed
const LISTED_MAX: usize = 1 << 12;

/// The members of described set `c`, when it is finite and small enough to list
pub(crate) fn listed(c: &CV) -> Option<Vec<CV>> {
    c.elems().ok().filter(|xs| xs.len() <= LISTED_MAX)
}

/// Constant `c` as TLA+ text, with described sets written as TLA+ expressions
pub(crate) fn cv_tla(c: &CV) -> String {
    let join = |xs: &[CV], sep: &str| xs.iter().map(cv_tla).collect::<Vec<_>>().join(sep);
    let CV::Sym(sym) = c else {
        return match c {
            CV::Tup(xs) => format!("<<{}>>", join(xs, ", ")),
            CV::Set(xs) => format!("{{{}}}", join(xs, ", ")),
            CV::Rec(fs) if fs.iter().all(|(n, _)| is_name(n)) => {
                let fs: Vec<String> = fs
                    .iter()
                    .map(|(n, x)| format!("{n} |-> {}", cv_tla(x)))
                    .collect();
                format!("[{}]", fs.join(", "))
            }
            CV::Rec(_) | CV::Fun(_) => {
                let kv: Vec<String> = c
                    .graph()
                    .unwrap()
                    .iter()
                    .map(|(k, x)| format!("{} :> {}", cv_tla(k), cv_tla(x)))
                    .collect();
                format!("({})", kv.join(" @@ "))
            }
            _ => c.to_string(),
        };
    };
    match &**sym {
        Sym::Nat => "Nat".into(),
        Sym::Int => "Int".into(),
        Sym::Str => "STRING".into(),
        Sym::Seq(e) => format!("Seq({})", cv_tla(e)),
        Sym::FuncSet(d, r) => format!("[{} -> {}]", cv_tla(d), cv_tla(r)),
        Sym::Subset(b) => format!("SUBSET {}", cv_tla(b)),
        Sym::RecSet(fs) => {
            let fs: Vec<String> = fs
                .iter()
                .map(|(n, x)| format!("{n} : {}", cv_tla(x)))
                .collect();
            format!("[{}]", fs.join(", "))
        }
        Sym::Product(xs) => format!("({})", join(xs, " \\X ")),
        Sym::Cup(xs) => format!("({})", join(xs, " \\cup ")),
        Sym::Diff(a, b) => format!("({} \\ {})", cv_tla(a), cv_tla(b)),
        Sym::Perms(b) => format!("Permutations({})", cv_tla(b)),
        Sym::Any => "Any".into(),
    }
}

/// The `Visit` calls that rebuild constant `c`
/// The branches of a variant record's shapes that are plain values rather than field sets,
/// each visiting its value when the shape index `k{l}` names it, ahead of the record branch
fn var_atoms(shapes: &[CV], l: usize, o: &mut String) {
    for (i, sh) in shapes.iter().enumerate() {
        if crate::ty::is_atom_shape(sh) {
            write!(o, "if k{l} == {i} {{ ").unwrap();
            cv_calls(sh, o);
            o.push_str("} else ");
        }
    }
}

fn cv_calls(c: &CV, o: &mut String) {
    match c {
        CV::Bool(b) => write!(o, "v.boolean({b}); ").unwrap(),
        CV::Int(i) => write!(o, "v.int({i}); ").unwrap(),
        CV::Str(s) => write!(o, "v.string({}); ", text::str_lit(s)).unwrap(),
        CV::Model(s) => write!(o, "v.model_value({}); ", text::str_lit(s)).unwrap(),
        CV::Tup(xs) | CV::Set(xs) => {
            let k = if matches!(c, CV::Tup(_)) {
                "Seq"
            } else {
                "Set"
            };
            write!(o, "v.open(Kind::{k}); ").unwrap();
            xs.iter().for_each(|x| cv_calls(x, o));
            o.push_str("v.close(); ");
        }
        // a record holds any function on strings, which TLC prints as pairs when a string
        // is no name
        CV::Rec(_) | CV::Fun(_) => {
            let kv = c.graph().unwrap();
            let keys: Vec<&CV> = kv.iter().map(|(k, _)| k).collect();
            let shape = Shape::of(&keys);
            write!(o, "v.open(Kind::{}); ", shape.kind()).unwrap();
            for (k, x) in &kv {
                shape.key(k, o);
                cv_calls(x, o);
            }
            o.push_str("v.close(); ");
        }
        // a state can hold a described set, such as SUBSET {a}; TLC lists its members
        CV::Sym(_) => match listed(c) {
            Some(xs) => cv_calls(&CV::Set(xs), o),
            None => write!(o, "v.model_value({}); ", text::str_lit(&cv_tla(c))).unwrap(),
        },
    }
}

/// How a function prints, as TLC prints it: one on 1..n, or on nothing, as a sequence, one
/// on strings as a record, any other as `k :> v` pairs
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Seq,
    Rec,
    Fun,
}

impl Shape {
    pub(crate) fn of(keys: &[&CV]) -> Shape {
        if keys
            .iter()
            .enumerate()
            .all(|(i, k)| **k == CV::Int(i as i64 + 1))
        {
            Shape::Seq
        } else if keys.iter().all(|k| is_field(k)) {
            Shape::Rec
        } else {
            Shape::Fun
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Shape::Seq => "Seq",
            Shape::Rec => "Rec",
            Shape::Fun => "Fun",
        }
    }

    /// The calls that name key `k` before its value; returns how deep they nest
    fn key(self, k: &CV, o: &mut String) -> usize {
        match (self, k) {
            (Shape::Seq, _) => 0,
            (Shape::Rec, CV::Str(n)) => {
                write!(o, "v.field({}); ", text::str_lit(n)).unwrap();
                0
            }
            _ => {
                cv_calls(k, o);
                cv_depth(k)
            }
        }
    }
}

/// Whether TLC prints a function whose domain holds `k` as a record, when every key is one
pub(crate) fn is_field(k: &CV) -> bool {
    matches!(k, CV::Str(n) if is_name(n))
}

/// Whether TLC prints a function with string `n` in its domain as a record field
/// (FcnRcdValue.isName): letters, digits and underscores with a letter, and no WF_ or SF_
fn is_name(n: &str) -> bool {
    n.chars().all(|c| c == '_' || c.is_alphanumeric())
        && n.chars().any(char::is_alphabetic)
        && (n.len() < 4 || !(n.starts_with("WF_") || n.starts_with("SF_")))
}

/// A record's fields or a function's domain, as keys
pub(crate) fn keys_of(t: &Ty) -> Vec<(CV, &Ty)> {
    match t {
        Ty::Rec(fs) => fs.iter().map(|(n, t)| (CV::Str(n.clone()), t)).collect(),
        Ty::Fun(kv) => kv.iter().map(|(k, t)| (k.clone(), t)).collect(),
        _ => Vec::new(),
    }
}

/// Decodes a value of type `t` from `raw`, a u64 holding exactly `t.width()` bits; returns
/// how deep its `open` calls nest. `l` keeps the locals of nested values apart
fn ty_calls(t: &Ty, raw: &str, l: usize, us: &mut Univs, o: &mut String) -> usize {
    let mask = |w: u32| crate::stage::mask(w);
    match t {
        // the arena knows the value's shape; `dyn_visit` walks it
        Ty::Dyn => {
            write!(o, "dyn_visit(({raw}) as u32, v); ").unwrap();
            DYN_DEPTH
        }
        Ty::Int { lo, .. } => {
            write!(o, "v.int(({raw}) as i64 + {}); ", lo.unwrap_or(0)).unwrap();
            0
        }
        Ty::Bool => {
            write!(o, "v.boolean(({raw}) != 0); ").unwrap();
            0
        }
        Ty::Enum(u) => {
            write!(o, "u{}({raw}, v); ", us.ix(u)).unwrap();
            u.list.iter().map(cv_depth).max().unwrap_or(0)
        }
        Ty::Set(u) => {
            let k = us.ix(u);
            write!(
                o,
                "{{ let b{l}: u64 = {raw}; v.open(Kind::Set); let mut i{l} = 0u64; while i{l} < {} {{ if (b{l} >> i{l}) & 1 != 0 {{ u{k}(i{l}, v); }} i{l} += 1; }} v.close(); }} ",
                u.len()
            )
            .unwrap();
            1 + u.list.iter().map(cv_depth).max().unwrap_or(0)
        }
        // a sparse set spans several leaves, so it is decoded by `lay_calls`, never here
        Ty::Sparse { .. } => {
            o.push_str("v.model_value(\"?\"); ");
            0
        }
        Ty::Seq { elem, cap, .. } => {
            let cap = cap.unwrap_or(0);
            let lw = crate::ty::clog2(cap as u128 + 1);
            let ew = elem.width().unwrap_or(0);
            let w = crate::stage::Word::of(t);
            let e = w.down(&format!("(r{l} >> ({lw} + {ew} * i{l})) & {:#x}", mask(ew)));
            write!(
                o,
                "{{ let r{l}: {} = {raw}; let n{l} = (r{l} & {:#x}).min({cap}) as u32; v.open(Kind::Seq); let mut i{l} = 0u32; while i{l} < n{l} {{ let e{l}: u64 = {e}; ",
                w.ty(),
                mask(lw),
            )
            .unwrap();
            let d = ty_calls(elem, &format!("e{l}"), l + 1, us, o);
            write!(o, "i{l} += 1; }} v.close(); }} ").unwrap();
            1 + d
        }
        // the shape index in the low bits says which fields the record has
        Ty::Var { shapes, fields } => {
            let sw = crate::ty::clog2(shapes.len() as u128);
            write!(
                o,
                "{{ let r{l}: u64 = {raw}; let k{l} = r{l} & {:#x}; ",
                mask(sw)
            )
            .unwrap();
            var_atoms(&shapes.list, l, o);
            o.push_str("{ v.open(Kind::Rec); ");
            let mut off = sw;
            let mut d = 0;
            for (n, ft) in fields {
                let has: Vec<String> = shapes
                    .list
                    .iter()
                    .enumerate()
                    .filter(|(_, sh)| CV::Str(n.clone()).member(sh).unwrap_or(false))
                    .map(|(i, _)| i.to_string())
                    .collect();
                let fw = ft.width().unwrap_or(0);
                let sub = if fw == 0 {
                    "0u64".to_string()
                } else {
                    format!("((r{l} >> {off}) & {:#x})", mask(fw))
                };
                write!(
                    o,
                    "if matches!(k{l}, {}) {{ v.field({n:?}); ",
                    has.join(" | ")
                )
                .unwrap();
                d = d.max(ty_calls(ft, &sub, l + 1, us, o));
                o.push_str("} ");
                off += fw;
            }
            o.push_str("v.close(); } } ");
            1 + d
        }
        Ty::Map { keys, val } => {
            let n = keys.len() as u32;
            let vw = val.width().unwrap_or(0);
            write!(
                o,
                "{{ let r{l}: u64 = {raw}; let d{l}: [u64; 1] = [r{l} & {:#x}]; ",
                mask(n)
            )
            .unwrap();
            let vals: Vec<String> = (0..n)
                .map(|i| {
                    if vw == 0 {
                        "0u64".to_string()
                    } else {
                        format!("((r{l} >> {}) & {:#x})", n + vw * i, mask(vw))
                    }
                })
                .collect();
            let d = map_calls(keys, val, &vals, 1, l, us, o);
            o.push_str("} ");
            d
        }
        Ty::Rec(_) | Ty::Fun(_) => {
            let kids = keys_of(t);
            let shape = Shape::of(&kids.iter().map(|k| &k.0).collect::<Vec<_>>());
            write!(
                o,
                "{{ let r{l}: u64 = {raw}; v.open(Kind::{}); ",
                shape.kind()
            )
            .unwrap();
            let mut off = 0;
            let mut d = 0;
            for (k, ft) in kids {
                d = d.max(shape.key(&k, o));
                let fw = ft.width().unwrap_or(0);
                let sub = if fw == 0 {
                    "0u64".to_string()
                } else {
                    format!("((r{l} >> {off}) & {:#x})", mask(fw))
                };
                d = d.max(ty_calls(ft, &sub, l + 1, us, o));
                off += fw;
            }
            o.push_str("v.close(); } ");
            1 + d
        }
    }
}

/// Decodes a map whose `words` domain words are in local `d{l}` and whose values `vals` gives, per key:
/// as a sequence when the domain is 1..n, as TLC prints such a function, else as a record or
/// `k :> v` pairs by its keys. Returns how deep its `open` calls nest
fn map_calls(
    keys: &crate::cv::Univ,
    val: &Ty,
    vals: &[String],
    words: usize,
    l: usize,
    us: &mut Univs,
    o: &mut String,
) -> usize {
    // the universe positions of keys 1, 2, ..., as far as it holds them
    let mut pre = Vec::new();
    while let Some(&i) = keys.idx.get(&CV::Int(pre.len() as i64 + 1)) {
        pre.push(i);
    }
    let bit = |i: usize| format!("(d{l}[{}] >> {}) & 1 != 0", i / 64, i % 64);
    let list = |xs: &[usize]| {
        xs.iter()
            .map(|i| format!("{i}usize"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    write!(
        o,
        "let n{l}: usize = ({}) as usize; let pre{l}: [usize; {}] = [{}]; let mut q{l} = n{l} <= {}; let mut i{l} = 0usize; while q{l} && i{l} < n{l} {{ let p{l} = pre{l}[i{l}]; q{l} = (d{l}[p{l} / 64] >> (p{l} % 64)) & 1 != 0; i{l} += 1; }} if q{l} {{ v.open(Kind::Seq); ",
        // unrolled, as the lowering for the JIT takes no iterator chains
        (0..words)
            .map(|w| format!("d{l}[{w}].count_ones()"))
            .collect::<Vec<_>>()
            .join(" + "),
        pre.len(),
        list(&pre),
        pre.len()
    )
    .unwrap();
    let mut d = 0;
    for &i in &pre {
        write!(o, "if {} {{ ", bit(i)).unwrap();
        d = d.max(ty_calls(val, &vals[i], l + 1, us, o));
        o.push_str("} ");
    }
    o.push_str("v.close(); } else { ");
    // a record when every key in the domain is a name, as TLC prints a function
    let (named, odd): (Vec<usize>, Vec<usize>) =
        (0..keys.len()).partition(|&i| is_field(&keys.list[i]));
    let all: Vec<usize> = (0..keys.len()).collect();
    let mut pairs = |shape: Shape, ix: &[usize], o: &mut String| {
        write!(o, "v.open(Kind::{}); ", shape.kind()).unwrap();
        for &i in ix {
            write!(o, "if {} {{ ", bit(i)).unwrap();
            d = d.max(shape.key(&keys.list[i], o));
            d = d.max(ty_calls(val, &vals[i], l + 1, us, o));
            o.push_str("} ");
        }
        o.push_str("v.close(); ");
    };
    if odd.is_empty() {
        pairs(Shape::Rec, &named, o);
    } else if named.is_empty() {
        pairs(Shape::Fun, &all, o);
    } else {
        let any: Vec<String> = odd.iter().map(|&i| format!("({})", bit(i))).collect();
        write!(o, "if !({}) {{ ", any.join(" || ")).unwrap();
        pairs(Shape::Rec, &named, o);
        o.push_str("} else { ");
        pairs(Shape::Fun, &all, o);
        o.push_str("} ");
    }
    o.push_str("} ");
    1 + d
}

/// Decodes the part of the state `lay` places; returns how deep its `open` calls nest
fn lay_calls(lay: &Lay, l: usize, us: &mut Univs, o: &mut String) -> usize {
    let mask = |w: u32| crate::stage::mask(w);
    let leaf = |p: &Pos| {
        if p.width == 0 {
            "0u64".to_string()
        } else {
            format!("((s[{}] >> {}) & {:#x})", p.w, p.off, mask(p.width))
        }
    };
    match lay {
        Lay::Leaf(p, t) => ty_calls(t, &leaf(p), l, us, o),
        Lay::Wide(lo, hi, t) => ty_calls(
            t,
            &format!(
                "((s[{}] as u128) | (((s[{}] >> {}) & {:#x}) as u128) << 64)",
                lo.w,
                hi.w,
                hi.off,
                mask(hi.width)
            ),
            l,
            us,
            o,
        ),
        Lay::Map {
            keys,
            dom,
            vals,
            val,
        } => {
            let words: Vec<String> = dom.iter().map(leaf).collect();
            write!(
                o,
                "{{ let d{l}: [u64; {}] = [{}]; ",
                words.len(),
                words.join(", ")
            )
            .unwrap();
            let vals: Vec<String> = vals.iter().map(leaf).collect();
            let d = map_calls(keys, val, &vals, words.len(), l, us, o);
            o.push_str("} ");
            d
        }
        Lay::Set(u, ps) => {
            let k = us.ix(u);
            o.push_str("v.open(Kind::Set); ");
            for (c, p) in ps.iter().enumerate() {
                write!(
                    o,
                    "{{ let b{l}: u64 = {}; let mut i{l} = 0u64; while i{l} < {} {{ if (b{l} >> i{l}) & 1 != 0 {{ u{k}({} + i{l}, v); }} i{l} += 1; }} }} ",
                    leaf(p),
                    p.width,
                    64 * c
                )
                .unwrap();
            }
            o.push_str("v.close(); ");
            1 + u.list.iter().map(cv_depth).max().unwrap_or(0)
        }
        // the first `count` slots hold the members' order keys, in value order
        Lay::Sparse(t, n, ps) => {
            let Ty::Sparse { elem, .. } = &**t else {
                unreachable!()
            };
            write!(o, "v.open(Kind::Set); let n{l}: u64 = {}; ", leaf(n)).unwrap();
            let code = crate::stage::Gen::code_expr(elem, &format!("k{l}"))
                .expect("a sparse set's members have an order-preserving packing");
            let mut d = 0;
            for (i, p) in ps.iter().enumerate() {
                write!(
                    o,
                    "if n{l} > {i} {{ let k{l}: u64 = {}; let c{l}: u64 = {code}; ",
                    leaf(p)
                )
                .unwrap();
                d = d.max(ty_calls(elem, &format!("c{l}"), l + 1, us, o));
                o.push_str("} ");
            }
            o.push_str("v.close(); ");
            1 + d
        }
        Lay::Rec(_) | Lay::Fun(_) => {
            let kids: Vec<(CV, &Lay)> = match lay {
                Lay::Rec(fs) => fs.iter().map(|(n, x)| (CV::Str(n.clone()), x)).collect(),
                Lay::Fun(kv) => kv.iter().map(|(k, x)| (k.clone(), x)).collect(),
                _ => unreachable!(),
            };
            let shape = Shape::of(&kids.iter().map(|k| &k.0).collect::<Vec<_>>());
            write!(o, "v.open(Kind::{}); ", shape.kind()).unwrap();
            let mut d = 0;
            for (k, x) in kids {
                d = d.max(shape.key(&k, o));
                d = d.max(lay_calls(x, l, us, o));
            }
            o.push_str("v.close(); ");
            1 + d
        }
    }
}

/// How deep a trace prints values held as interned handles, whose nesting no type bounds
const DYN_DEPTH: usize = 256;

/// Decodes `v`, a value as an action stages it rather than as the layout packs it; returns
/// how deep its `open` calls nest. A set described by runtime parts has no members to list
fn v_calls(v: &V, l: usize, us: &mut Univs, o: &mut String) -> usize {
    match v {
        V::C(c) => {
            cv_calls(c, o);
            cv_depth(c)
        }
        V::I(e) => {
            write!(o, "v.int({e}); ").unwrap();
            0
        }
        V::B(e) => {
            write!(o, "v.boolean({e}); ").unwrap();
            0
        }
        V::E(u, code) => {
            write!(o, "u{}({code}, v); ", us.ix(u)).unwrap();
            u.list.iter().map(cv_depth).max().unwrap_or(0)
        }
        V::Seq(t, c) => ty_calls(t, c, l, us, o),
        V::Set(u, ws) => {
            let k = us.ix(u);
            o.push_str("v.open(Kind::Set); ");
            for (c, (code, _)) in ws.iter().enumerate() {
                let n = u.len().saturating_sub(64 * c).min(64);
                write!(
                    o,
                    "{{ let b{l}: u64 = {code}; let mut i{l} = 0u64; while i{l} < {n} {{ if (b{l} >> i{l}) & 1 != 0 {{ u{k}({} + i{l}, v); }} i{l} += 1; }} }} ",
                    64 * c
                )
                .unwrap();
            }
            o.push_str("v.close(); ");
            1 + u.list.iter().map(cv_depth).max().unwrap_or(0)
        }
        V::Rec(fs) => {
            o.push_str("v.open(Kind::Rec); ");
            let mut d = 0;
            for (n, x) in fs {
                write!(o, "v.field({}); ", text::str_lit(n)).unwrap();
                d = d.max(v_calls(x, l + 1, us, o));
            }
            o.push_str("v.close(); ");
            1 + d
        }
        V::Fun(kv) => {
            let keys: Vec<&CV> = kv.iter().map(|(k, _)| k).collect();
            let shape = Shape::of(&keys);
            write!(o, "v.open(Kind::{}); ", shape.kind()).unwrap();
            let mut d = 0;
            for (k, x) in kv {
                d = d.max(shape.key(k, o));
                d = d.max(v_calls(x, l + 1, us, o));
            }
            o.push_str("v.close(); ");
            1 + d
        }
        V::Tup(xs) => {
            o.push_str("v.open(Kind::Seq); ");
            let mut d = 0;
            for x in xs {
                d = d.max(v_calls(x, l + 1, us, o));
            }
            o.push_str("v.close(); ");
            1 + d
        }
        // the field-set index says which fields the record has, as in a packed `Ty::Var`
        V::Var(u, code, fs) => {
            write!(o, "{{ let k{l}: u64 = {code}; ").unwrap();
            var_atoms(&u.list, l, o);
            o.push_str("{ v.open(Kind::Rec); ");
            let mut d = 0;
            for (n, x) in fs {
                let has: Vec<String> = u
                    .list
                    .iter()
                    .enumerate()
                    .filter(|(_, sh)| CV::Str(n.clone()).member(sh).unwrap_or(false))
                    .map(|(i, _)| i.to_string())
                    .collect();
                if has.is_empty() {
                    continue;
                }
                write!(
                    o,
                    "if matches!(k{l}, {}) {{ v.field({}); ",
                    has.join(" | "),
                    text::str_lit(n)
                )
                .unwrap();
                d = d.max(v_calls(x, l + 1, us, o));
                o.push_str("} ");
            }
            o.push_str("v.close(); } } ");
            1 + d
        }
        // the arena knows the value's shape; `dyn_visit` walks it
        V::H(h) => {
            write!(o, "dyn_visit({h}, v); ").unwrap();
            DYN_DEPTH
        }
        V::Elems(_) | V::X(_) => unreachable!("show places every runtime set in a universe"),
        V::Sparse(..) | V::RtFun(..) | V::Map { .. } => {
            unreachable!("show refuses sparse sets and functions over runtime domains")
        }
    }
}

/// The host-only `trace` module: state decoding into TLA+ values and successors tagged
/// with the slot that built them, for counterexample traces
fn trace_module(m: &Model, families: bool) -> String {
    let mut us = Univs::default();
    let mut depth = 1;
    let mut arms = String::new();
    for (i, (_, lay)) in m.layout.vars.iter().enumerate() {
        let mut calls = String::new();
        depth = depth.max(lay_calls(lay, 0, &mut us, &mut calls));
        writeln!(arms, "            {i} => {{ {calls}}}").unwrap();
    }
    // a pruned successor decodes from the values its slot staged, which need not fit the layout
    let mut pruned_arms = String::new();
    for (k, sl) in m.slots.iter().enumerate() {
        let Some(p) = &sl.pruned else {
            continue;
        };
        let mut vars = Vec::new();
        for (n, _) in &m.layout.vars {
            let mut calls = String::new();
            let x = p
                .shown
                .get(n)
                .expect("a built successor assigns every variable");
            // a value the trace cannot print visits nothing, which the host reports as such
            if let Ok(x) = x {
                depth = depth.max(v_calls(x, 0, &mut us, &mut calls));
            }
            vars.push(calls);
        }
        let roots: Vec<&str> = vars.iter().map(|c| c.as_str()).collect();
        writeln!(pruned_arms, "            {k} => {{").unwrap();
        for st in needed(&p.shown_stmts, &roots) {
            writeln!(pruned_arms, "                {st}").unwrap();
        }
        writeln!(pruned_arms, "                match i {{").unwrap();
        for (i, calls) in vars.iter().enumerate() {
            writeln!(pruned_arms, "                    {i} => {{ {calls}}}").unwrap();
        }
        writeln!(
            pruned_arms,
            "                    _ => {{}}\n                }}\n            }}"
        )
        .unwrap();
    }
    let mut init_arms = String::new();
    for (j, (_, vals)) in m.init_pruned.iter().enumerate() {
        for (i, c) in vals.iter().enumerate() {
            let mut calls = String::new();
            cv_calls(c, &mut calls);
            depth = depth.max(cv_depth(c));
            writeln!(init_arms, "            ({j}, {i}) => {{ {calls}}}").unwrap();
        }
    }
    let mut univs = String::new();
    for (k, u) in us.0.iter().enumerate() {
        writeln!(
            univs,
            "    fn u{k}<V: Visit>(i: u64, v: &mut V) {{\n        match i {{"
        )
        .unwrap();
        for (i, c) in u.list.iter().enumerate() {
            let mut calls = String::new();
            cv_calls(c, &mut calls);
            writeln!(univs, "            {i} => {{ {calls}}}").unwrap();
        }
        // a code past the universe is no value the encoding writes
        writeln!(
            univs,
            "            _ => v.model_value(\"?\"),\n        }}\n    }}\n"
        )
        .unwrap();
    }
    // the body run on each enabled slot `k`, running the statement `call` when the slot's
    // result is `code`
    let slot_body = |code: &str, call: &str| {
        if families {
            format!(
                "let mut it = [0u64; super::FAM];\n                loop {{\n                    let mut t = *s;\n                    let r = super::build(s, &mut t, k, &mut it);\n                    if r & 3 == super::{code} && r >> 2 > 0 {{\n                        {call}\n                    }}\n                    if super::cursor_done(&it) {{\n                        break;\n                    }}\n                }}"
            )
        } else {
            format!(
                "let mut t = *s;\n                let r = super::build(s, &mut t, k);\n                if r & 3 == super::{code} && r >> 2 > 0 {{\n                    {call}\n                }}"
            )
        }
    };
    let pruned_build = if families {
        "let mut it = [0u64; super::FAM];\n                loop {\n                    let from = it;\n                    let mut t = *s;\n                    let r = super::build(s, &mut t, k, &mut it);\n                    let code = if r & 3 == super::CONSTRAINED && r >> 2 > 0 { super::pruned(s, k, &from) } else { 0 };\n                    if code != 0 {\n                        f(k, code, &from);\n                    }\n                    if super::cursor_done(&it) {\n                        break;\n                    }\n                }"
    } else {
        "let mut t = *s;\n                let r = super::build(s, &mut t, k);\n                let code = if r & 3 == super::CONSTRAINED && r >> 2 > 0 { super::pruned(s, k, &[]) } else { 0 };\n                if code != 0 {\n                    f(k, code, &[]);\n                }"
    };
    // once per copy, as `successors` emits them, so each copy keeps the slot that built it
    let build = slot_body("BUILT", "for _ in 0..r >> 2 { f(k, &t); }");
    // the fault of the copy that overflowed, from the cursor `build` started at
    let overflow = if families {
        "let mut it = [0u64; super::FAM];\n                loop {\n                    let from = it;\n                    let mut t = *s;\n                    let r = super::build(s, &mut t, k, &mut it);\n                    if r & 3 == super::OVERFLOW && r >> 2 > 0 {\n                        let mut at = from;\n                        let mut t = *s;\n                        f(k, super::fault(s, &mut t, k, &mut at));\n                    }\n                    if super::cursor_done(&it) {\n                        break;\n                    }\n                }".to_string()
    } else {
        "let mut t = *s;\n                let r = super::build(s, &mut t, k);\n                if r & 3 == super::OVERFLOW && r >> 2 > 0 {\n                    let mut t = *s;\n                    f(k, super::fault(s, &mut t, k));\n                }".to_string()
    };
    // a model that runs TLC's runtime operators builds every slot in order, as its
    // `successors` does, so a slot's guard reads the registers the slots before it wrote
    let (mask, past) = if m.rt.is_some() {
        (
            "let m = [0xffff_ffff_ffff_ffffu64; MASK_WORDS];",
            "if k >= super::SLOTS as u32 {\n                    break;\n                }\n                ",
        )
    } else {
        ("let m = super::enabled(s);", "")
    };
    let build = format!("{past}{build}");
    let overflow = format!("{past}{overflow}");
    // one pass, as the arms and universes quote spec strings that may spell a placeholder
    text::fill(
        TRACE_MODULE,
        &[
            ("@DEPTH@", &depth.to_string()),
            ("@DYN@", if m.layout.uses_arena() { DYN_VISIT } else { "" }),
            (
                "@ARENA_USE@",
                if m.layout.uses_arena() { ARENA_USE } else { "" },
            ),
            ("@ARMS@", arms.trim_end()),
            ("@UNIVS@", univs.trim_end()),
            ("@MASK@", mask),
            ("@BUILD@", &build),
            ("@OVERFLOW@", &overflow),
            ("@PRUNED_BUILD@", pruned_build),
            ("@PRUNED_ARMS@", pruned_arms.trim_end()),
            ("@INIT_ARMS@", init_arms.trim_end()),
        ],
    )
}

/// The arena the trace module's decoders of pruned states call, as the model's own code does
const ARENA_USE: &str = r#"    #[allow(unused_imports)]
    use super::arena;
    #[allow(unused_imports)]
    use ::warpspec_intern::gm;
"#;

/// The trace module's decoder for a value held as an interned handle, walking the arena
const DYN_VISIT: &str = r#"
    /// Decodes the interned value `x` names
    fn dyn_visit<V: Visit>(x: u32, v: &mut V) {
        use ::warpspec_intern::{gm, ArenaVal};
        let a = super::arena();
        match gm::get(a, x) {
            ArenaVal::Bool(b) => v.boolean(*b),
            ArenaVal::Int(i) => v.int(*i as i64),
            ArenaVal::Str(s) => v.string(gm::str_of(a, *s)),
            ArenaVal::Model(m) => v.model_value(gm::model_name(a, *m)),
            ArenaVal::Set(xs) => {
                v.open(Kind::Set);
                for x in xs.iter() {
                    dyn_visit(x.raw(), v);
                }
                v.close();
            }
            ArenaVal::Seq(xs) => {
                v.open(Kind::Seq);
                for x in xs.iter() {
                    dyn_visit(x.raw(), v);
                }
                v.close();
            }
            ArenaVal::Record(fs) => {
                v.open(Kind::Rec);
                for (n, x) in fs.iter() {
                    v.field(gm::str_of(a, *n));
                    dyn_visit(x.raw(), v);
                }
                v.close();
            }
            ArenaVal::Func(kv) => {
                v.open(Kind::Fun);
                for (k, x) in kv.iter() {
                    dyn_visit(k.raw(), v);
                    dyn_visit(x.raw(), v);
                }
                v.close();
            }
        }
    }
"#;

/// The `trace` module's fixed part; `trace_module` fills in the model's decoders
const TRACE_MODULE: &str = r#"
/// State decoding and slot-tagged successors for counterexample traces, compiled for the
/// host only so the device code is unchanged
#[cfg(not(target_arch = "nvptx64"))]
pub mod trace {
    use super::{State, MASK_WORDS};
    use core::fmt::{self, Write};
@ARENA_USE@
    /// How deep values nest in this model's states
    pub const DEPTH: usize = @DEPTH@;

    /// The kind of a compound TLA+ value
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
        Set,
        Seq,
        Rec,
        Fun,
    }

    /// Receives a decoded TLA+ value, depth first
    pub trait Visit {
        fn int(&mut self, v: i64);
        fn boolean(&mut self, v: bool);
        fn string(&mut self, s: &'static str);
        fn model_value(&mut self, name: &'static str);
        /// Starts a compound value; a function's members follow as key, then value
        fn open(&mut self, k: Kind);
        /// Names the record field whose value follows
        fn field(&mut self, name: &'static str);
        /// Ends the innermost compound value
        fn close(&mut self);
    }

    /// Decodes variable `i` (an index into `VAR_NAMES`) of `s`
    pub fn var<V: Visit>(s: &State, i: usize, v: &mut V) {
        match i {
@ARMS@
            _ => {}
        }
    }

@UNIVS@
@DYN@
    /// Writes a decoded value as TLA+ text, the way TLC prints it
    pub struct Text<'a, W: Write> {
        w: &'a mut W,
        stack: [(Kind, u32); DEPTH],
        top: usize,
        res: fmt::Result,
    }

    impl<'a, W: Write> Text<'a, W> {
        pub fn new(w: &'a mut W) -> Self {
            Text { w, stack: [(Kind::Set, 0); DEPTH], top: 0, res: Ok(()) }
        }

        /// The first write error, if any
        pub fn finish(self) -> fmt::Result {
            self.res
        }

        fn put(&mut self, s: &str) {
            if self.res.is_ok() {
                self.res = self.w.write_str(s);
            }
        }

        /// The separator before the next member of the innermost compound value
        fn item(&mut self) {
            if self.top == 0 {
                return;
            }
            let (k, n) = self.stack[self.top - 1];
            match k {
                Kind::Set | Kind::Seq if n > 0 => self.put(", "),
                Kind::Fun if n % 2 == 1 => self.put(" :> "),
                Kind::Fun if n > 0 => self.put(" @@ "),
                _ => {}
            }
            // a record counts its fields as they are named
            if k != Kind::Rec {
                self.stack[self.top - 1].1 = n + 1;
            }
        }
    }

    impl<W: Write> Visit for Text<'_, W> {
        fn int(&mut self, v: i64) {
            self.item();
            if self.res.is_ok() {
                self.res = write!(self.w, "{v}");
            }
        }

        fn boolean(&mut self, v: bool) {
            self.item();
            self.put(if v { "TRUE" } else { "FALSE" });
        }

        fn string(&mut self, s: &'static str) {
            self.item();
            self.put("\"");
            // TLC escapes a string's quotes, backslashes and control characters
            let mut rest = s;
            while let Some(i) = rest.find(|c: char| matches!(c, '"' | '\\' | '\n' | '\r' | '\t' | '\x0c')) {
                self.put(&rest[..i]);
                let c = rest[i..].chars().next().unwrap_or('"');
                self.put(match c {
                    '"' => "\\\"",
                    '\\' => "\\\\",
                    '\n' => "\\n",
                    '\r' => "\\r",
                    '\t' => "\\t",
                    _ => "\\f",
                });
                rest = &rest[i + 1..];
            }
            self.put(rest);
            self.put("\"");
        }

        fn model_value(&mut self, name: &'static str) {
            self.item();
            self.put(name);
        }

        fn open(&mut self, k: Kind) {
            self.item();
            self.put(match k {
                Kind::Set => "{",
                Kind::Seq => "<<",
                Kind::Rec => "[",
                Kind::Fun => "(",
            });
            self.stack[self.top] = (k, 0);
            self.top += 1;
        }

        fn field(&mut self, name: &'static str) {
            let n = self.stack[self.top - 1].1;
            if n > 0 {
                self.put(", ");
            }
            self.put(name);
            self.put(" |-> ");
            self.stack[self.top - 1].1 = n + 1;
        }

        fn close(&mut self) {
            self.top -= 1;
            self.put(match self.stack[self.top].0 {
                Kind::Set => "}",
                Kind::Seq => ">>",
                Kind::Rec => "]",
                Kind::Fun => ")",
            });
        }
    }

    /// Writes variable `i` of `s` as TLA+ text
    pub fn fmt_var<W: Write>(s: &State, i: usize, w: &mut W) -> fmt::Result {
        let mut t = Text::new(w);
        var(s, i, &mut t);
        t.finish()
    }

    /// Every successor of `s` that Next builds and the CONSTRAINT keeps, each with the slot
    /// that built it (an index into `SLOT_NAMES`), in the order `successors` emits them and
    /// as many times
    pub fn successors<F: FnMut(u32, &State)>(s: &State, mut f: F) {
        @MASK@
        let mut w = 0;
        while w < MASK_WORDS {
            let mut b = m[w];
            while b != 0 {
                let k = (w as u32) * 64 + b.trailing_zeros();
                b &= b - 1;
                @BUILD@
            }
            w += 1;
        }
    }

    /// Every successor of `s` that CONSTRAINT or ACTION_CONSTRAINT prunes and that fails a
    /// check TLC still makes on it: its slot, the failure's code as `Sink::pruned` takes it and
    /// the cursor its slot started from, in the order `successors` reaches them
    pub fn pruned<F: FnMut(u32, u32, &[u64])>(s: &State, mut f: F) {
        let m = super::enabled(s);
        let mut w = 0;
        while w < MASK_WORDS {
            let mut b = m[w];
            while b != 0 {
                let k = (w as u32) * 64 + b.trailing_zeros();
                b &= b - 1;
                @PRUNED_BUILD@
            }
            w += 1;
        }
    }

    /// Decodes variable `i` (an index into `VAR_NAMES`) of the successor slot `k` builds from
    /// `s` with its cursor at `it`, from the values the slot computes before encoding them, so a
    /// successor past a CONSTRAINT bound decodes too
    pub fn pruned_var<V: Visit>(s: &State, k: u32, it: &[u64], i: usize, v: &mut V) {
        match k {
@PRUNED_ARMS@
            _ => {}
        }
    }

    /// Decodes variable `i` of the initial state at index `j` of `INIT_PRUNED`
    pub fn init_pruned_var<V: Visit>(j: usize, i: usize, v: &mut V) {
        match (j, i) {
@INIT_ARMS@
            _ => {}
        }
    }

    /// Writes `pruned_var` as TLA+ text
    pub fn fmt_pruned_var<W: Write>(s: &State, k: u32, it: &[u64], i: usize, w: &mut W) -> fmt::Result {
        let mut t = Text::new(w);
        pruned_var(s, k, it, i, &mut t);
        t.finish()
    }

    /// Writes `init_pruned_var` as TLA+ text
    pub fn fmt_init_pruned_var<W: Write>(j: usize, i: usize, w: &mut W) -> fmt::Result {
        let mut t = Text::new(w);
        init_pruned_var(j, i, &mut t);
        t.finish()
    }

    /// Every slot whose action, from `s`, gives a value outside the state encoding or raises
    /// an evaluation error, in the order `successors` tries them, with the `FAULT_*` code of
    /// the check that failed
    pub fn overflows<F: FnMut(u32, u32)>(s: &State, mut f: F) {
        @MASK@
        let mut w = 0;
        while w < MASK_WORDS {
            let mut b = m[w];
            while b != 0 {
                let k = (w as u32) * 64 + b.trailing_zeros();
                b &= b - 1;
                @OVERFLOW@
            }
            w += 1;
        }
    }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// The body of function `name` in `o`, up to its closing brace
    fn body<'a>(o: &'a str, name: &str) -> &'a str {
        let start = o
            .find(&format!("fn {name}("))
            .unwrap_or_else(|| panic!("no fn {name} in\n{o}"));
        let len = o[start..].find("\n    }\n").expect("the function ends");
        &o[start..start + len]
    }

    #[test]
    fn needed_follows_dependencies_in_order() {
        let stmts: Vec<String> = [
            "let v1: u64 = s[0];",
            "let v2: u64 = v1 + 1;",
            "let v3: u64 = s[1];",
            "let v4: bool = v2 == v12;",
            "let v1: u64 = 7;",
        ]
        .map(String::from)
        .to_vec();
        // the first definition of a temp is the one read, as the code reads it
        assert_eq!(
            needed(&stmts, &["v4"]),
            [
                "let v1: u64 = s[0];",
                "let v2: u64 = v1 + 1;",
                "let v4: bool = v2 == v12;"
            ]
        );
        assert_eq!(needed(&stmts, &["(v3 && v33)"]), ["let v3: u64 = s[1];"]);
        assert!(needed(&stmts, &["v10", "xv1", "v1x"]).is_empty());
    }

    #[test]
    fn live_parts_cut_at_the_limit() {
        let big = LIVE_PART_BYTES + 1;
        assert_eq!(live_parts(&[]), Vec::<std::ops::Range<usize>>::new());
        assert_eq!(live_parts(&[1, 2, 3]), vec![0..3]);
        assert_eq!(live_parts(&[big]), vec![0..1]);
        assert_eq!(live_parts(&[1, big, 1, 1]), [0..1, 1..2, 2..4]);
        let half = LIVE_PART_BYTES / 2;
        assert_eq!(live_parts(&[half, half, 1, half]), [0..2, 2..4]);
    }

    /// `state` and `step` call their atoms in parts, in order, each part with the statements
    /// its atoms read, its atoms' error codes and `init` and `real` guards as one function had
    #[test]
    fn live_atoms_come_in_parts() {
        let pad = |v: usize| format!("let v{v}: u64 = s[0] ^ {};", "1 ^ ".repeat(LIVE_PART_BYTES));
        let l = crate::liveness::LiveCode {
            state_stmts: vec![
                "let v1: bool = s[0] == 1;".into(),
                pad(2),
                "let v3: bool = v2 == 0;".into(),
                "let v4: bool = s[1] == 0;".into(),
            ],
            state: vec![
                ("v1".into(), vec![]),
                ("v3".into(), vec!["(v1)".into()]),
                ("v4".into(), vec![]),
            ],
            step: vec![
                (
                    vec!["let v5: bool = t[0] == 1;".into()],
                    "v5".into(),
                    vec![],
                ),
                (
                    vec![pad(6), "let v7: bool = v6 == s[0];".into()],
                    "v7".into(),
                    vec![("(v7)".into(), Kind::Error)],
                ),
            ],
            init_only: vec![false, false, true],
            real_only: vec![false, true],
            actions: vec![("P".into(), 1)],
            ..Default::default()
        };
        let mut o = String::new();
        live(&mut o, &l);
        // a part per atom here: the middle atoms are larger than a part, and the others fit
        // beside nothing but them
        let state = body(&o, "state");
        let calls: Vec<&str> = state
            .lines()
            .filter(|l| l.contains("= live_state_"))
            .collect();
        assert_eq!(calls.len(), 3, "{state}");
        assert!(calls[0].contains("live_state_0(s, init, out)"), "{state}");
        assert!(
            state.contains("if e2 != 0 {\n            return e2;"),
            "{state}"
        );
        let p0 = body(&o, "live_state_0");
        assert!(p0.contains("let v1:") && !p0.contains("let v2:"), "{p0}");
        // part 1 reads v1 for its check again
        let p1 = body(&o, "live_state_1");
        assert!(p1.contains("let v1:") && p1.contains("let v2:"), "{p1}");
        assert!(p1.contains("if !((v1)) {\n            return 2;"), "{p1}");
        assert!(p1.contains("out[0] |= 1 << 1;"), "{p1}");
        let p2 = body(&o, "live_state_2");
        assert!(
            p2.contains("if init && v4 {") && !p2.contains("let v1:"),
            "{p2}"
        );
        // the [][A]_v conjunct's atom comes first, behind `real`
        let s0 = body(&o, "live_step_0");
        assert!(s0.contains("if real {") && s0.contains("return 2;"), "{s0}");
        let s1 = body(&o, "live_step_1");
        assert!(
            s1.contains("let v5:") && s1.contains("out[0] |= 1 << 0;"),
            "{s1}"
        );
        assert!(body(&o, "step").contains("live_step_1(s, t, real, out)"));
        assert!(!o.contains("fn live_state_3") && !o.contains("fn live_step_2"));
    }
}

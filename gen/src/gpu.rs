//! What keeps a model off the GPU backends: the blockers the lowering finds, made specific
//! with what only the generator knows (which state variable a wide value is, which PROPERTIES
//! need the liveness pass) and where the spec declares them

use warpspec_lir::gpu::{Blocker, Kind, SubjectKind};
use warpspec_lir::{Dialect, LiveOff};

use crate::Model;
use crate::locate::Source;
use crate::ty::{Lay, Ty, seq_fit};

/// The backend that runs no liveness pass for the cfg's PROPERTIES
#[derive(Clone, Copy, Debug)]
pub enum NoPass<'a> {
    /// A GPU backend, for the reason given
    Gpu(&'a LiveOff),
    /// A model library (the C lowering), which the CPU runs without rustc, whose lowering
    /// cannot translate the liveness atoms, for the reason given: only the rustc runner, which
    /// runs the generated Rust atoms, can check them
    Library(&'a str),
}

/// One blocker for each PROPERTY whose liveness checks survived simplification, which the
/// backend does not run, as `off` says: the names come from the lowered checks, so a
/// PROPERTY that folds to TRUE or to invariants blocks nothing
pub fn liveness(model: &Model, src: Option<&Source>, off: NoPass) -> Vec<Blocker> {
    let l = &model.live;
    let mut names: Vec<&str> = Vec::new();
    let all = l.inits.iter().map(|(n, _)| n);
    let all = all.chain(l.actions.iter().map(|(n, _)| n));
    for n in all.chain(l.checks.iter().map(|(n, _)| n)) {
        if !names.contains(&n.as_str()) {
            names.push(n);
        }
    }
    let at = |n: &str| src.and_then(|s| s.definition(n));
    // in the spec's order where it is known, as the cfg usually lists them
    names.sort_by_key(|n| at(n).map(|l| (l.line, l.column)));
    let skip = "rerun with --skip-liveness to check safety on the GPU, leaving the liveness PROPERTIES unchecked";
    let (why, hint) = match off {
        NoPass::Library(w) => (
            format!(
                "and the zero-rustc CPU backends cannot translate its atoms ({w}), so only the rustc runner checks it"
            ),
            "rerun with --skip-liveness to check safety without rustc, leaving the liveness \
             PROPERTIES unchecked"
                .to_string(),
        ),
        NoPass::Gpu(LiveOff::Backend) => {
            ("which runs on the CPU only".to_string(), skip.to_string())
        }
        NoPass::Gpu(LiveOff::Atoms(w)) => (
            format!("and the Metal lowering cannot translate its atoms: {w}"),
            skip.to_string(),
        ),
        NoPass::Gpu(LiveOff::Symmetry) => (
            "which the Metal backend does not run under the cfg's SYMMETRY: its pass keeps \
             every state, not one per symmetry class"
                .to_string(),
            format!("{skip}, or drop SYMMETRY from the cfg"),
        ),
    };
    names
        .into_iter()
        .map(|n| {
            Blocker::new(
                Kind::Liveness,
                format!("PROPERTY {n} needs the liveness pass, {why}"),
                hint.clone(),
            )
            .about(SubjectKind::Property, n)
            .at(at(n))
        })
        .collect()
}

/// The blocker for `dialect` under the cfg's VIEW: a lowered model neither stops at
/// `INIT_ERROR` nor tells the runner to refuse the modes that need one state per fingerprint,
/// so the Rust model checks the VIEW, on the CPU or through cuda-oxide
pub fn view(model: &Model, src: Option<&Source>, dialect: Dialect) -> Option<Blocker> {
    let n = &model.view.as_ref()?.name;
    let hint = match dialect {
        Dialect::C => "--cpu-backend rustc checks it",
        Dialect::Msl | Dialect::Cuda => "WARPSPEC_CUDA_BACKEND=oxide checks it on a CUDA GPU",
    };
    Some(
        Blocker::new(
            Kind::UnsupportedConstruct,
            format!("the cfg's VIEW {n} is checked by the rustc CPU runner and cuda-oxide only"),
            hint,
        )
        .about(SubjectKind::Operator, n.as_str())
        .at(src.and_then(|s| s.definition(n))),
    )
}

/// The blockers for `backend` behind the lowering's blocker `b`: a wide integer becomes one
/// blocker per state variable that packs wider than the backend's integers, named and with
/// the length bound that would fit it, and the checks on pruned states one per constraint,
/// named with the checks it leaves to the CPU
pub fn lowering(backend: &str, b: Blocker, model: &Model, src: Option<&Source>) -> Vec<Blocker> {
    let limit = match b.kind {
        Kind::WideInteger { limit, .. } => limit,
        Kind::PrunedChecks => {
            return pruned_checks(&format!("the {backend} lowering skips"), b, model, src);
        }
        _ => return vec![b],
    };
    let mut wide = Vec::new();
    for (name, lay) in &model.layout.vars {
        wides(lay, name, &mut |path, ty, bits| {
            wide.push(wide_var(backend, limit, name, path, ty, bits, src))
        });
    }
    // a 128-bit value the layout does not explain is still the lowering's to report
    if wide.is_empty() { vec![b] } else { wide }
}

/// The blockers that keep a model whose pruned states have checks off cuda-oxide, whose
/// kernels skip those checks unless built with `--cfg warpspec_gpu_pruned_checks`, which no
/// GPU run has verified yet; none for a model with no such checks
pub fn oxide_pruned_checks(model: &Model, src: Option<&Source>) -> Vec<Blocker> {
    // the same test the lowering makes: a `pruned_<k>` function or a pruned initial state
    if model.slots.iter().all(|s| s.pruned.is_none()) && model.init_pruned.is_empty() {
        return Vec::new();
    }
    let skips = "cuda-oxide's kernels skip";
    pruned_checks(skips, Blocker::pruned_checks("cuda-oxide"), model, src)
}

/// One blocker per CONSTRAINT and ACTION_CONSTRAINT for a model whose pruned states have
/// checks that, as `skips` says, a backend skips, naming those checks: the invariants and `[]P` properties on a
/// pruned state, the `[][A]_v` properties on a pruned step, and the PROPERTY conjuncts a
/// pruned initial state fails
fn pruned_checks(skips: &str, b: Blocker, model: &Model, src: Option<&Source>) -> Vec<Blocker> {
    let action = |j: usize| model.live.actions.get(j).map(|(n, _)| n.as_str());
    let pruned = model.slots.iter().filter_map(|s| s.pruned.as_ref());
    let on_successors = pruned.flat_map(|p| {
        let invs = p.invs.iter().map(|i| i.name.as_str());
        invs.chain((0..p.actions.len()).filter_map(action))
    });
    let on_init = model
        .init_pruned
        .iter()
        .filter_map(|(fail, _)| match *fail {
            crate::InitFail::Invariant(i) => model.invariants.each.get(i).map(|v| v.name.as_str()),
            crate::InitFail::Property(k) => model.live.inits.get(k).map(|(n, _)| n.as_str()),
        });
    let mut checks: Vec<&str> = Vec::new();
    for n in on_successors.chain(on_init) {
        if !checks.contains(&n) {
            checks.push(n);
        }
    }
    // a slot that only cuts a sequence short has no check to name, but stops the run on the CPU
    let what = match checks.as_slice() {
        [] => "the sequences it cuts short".to_string(),
        cs => cs.join(", "),
    };
    if model.constraints.is_empty() {
        return vec![b];
    }
    model
        .constraints
        .iter()
        .map(|(kw, c)| {
            Blocker::new(
                Kind::PrunedChecks,
                format!("{kw} {c} prunes states TLC still checks ({what}), which {skips}"),
                b.hint.clone(),
            )
            .about(SubjectKind::Operator, c)
            .at(src.and_then(|s| s.definition(c)))
        })
        .collect()
}

/// Calls `f` with the path, type and width of every wide sequence under `lay`
fn wides(lay: &Lay, path: &str, f: &mut impl FnMut(&str, &Ty, u32)) {
    match lay {
        Lay::Wide(lo, hi, t) => f(path, t, lo.width + hi.width),
        Lay::Rec(fs) => fs
            .iter()
            .for_each(|(n, l)| wides(l, &format!("{path}.{n}"), f)),
        Lay::Fun(kv) => kv
            .iter()
            .for_each(|(k, l)| wides(l, &format!("{path}[{k}]"), f)),
        // a map's values sit in one leaf each, and a sparse set's slots hold one-word keys
        Lay::Leaf(..) | Lay::Set(..) | Lay::Map { .. } | Lay::Sparse(..) => {}
    }
}

fn wide_var(
    backend: &str,
    limit: u32,
    name: &str,
    path: &str,
    ty: &Ty,
    bits: u32,
    src: Option<&Source>,
) -> Blocker {
    let (ew, cap) = match ty {
        Ty::Seq { elem, cap, .. } => (elem.width().unwrap_or(64), *cap),
        _ => (64, None),
    };
    let what = match cap {
        Some(c) => format!("a sequence of up to {c} elements packed into {bits} bits"),
        None => format!("a sequence packed into {bits} bits"),
    };
    let reason = if path == name {
        format!("variable `{name}` is {what}, and {backend}'s integers hold at most {limit}")
    } else {
        format!(
            "variable `{name}`: `{path}` is {what}, and {backend}'s integers hold at most {limit}"
        )
    };
    let fit = seq_fit(ew, limit);
    let hint = if fit > 0 {
        format!(
            "if `{path}` never holds more than {fit} elements, say so with `Len({path}) <= {fit}` in an invariant such as TypeOK, so it packs into {limit} bits"
        )
    } else {
        format!(
            "its {ew}-bit elements leave no room for a length in {limit} bits: narrow their range in an invariant such as TypeOK"
        )
    };
    Blocker::new(Kind::WideInteger { bits, limit }, reason, hint)
        .about(SubjectKind::Variable, name)
        .at(src.and_then(|s| s.variable(name)))
}

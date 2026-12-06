//! `live_state` and `live_step`: the liveness pass's atoms, which set one bit per atom that
//! holds in a state or on a step
//!
//! Only a model whose PROPERTIES need the liveness pass has them, and only that pass calls
//! them, so they are compiled apart from [`crate::CompiledModel`], as the generated Rust
//! model's `live` module keeps them apart from its search. The atoms come in parts, the other
//! functions of the module, which `live_state` and `live_step` call in order: each part is
//! compiled as a function of its own, in parallel with the others, rather than inlined, since
//! a model's atoms can be tens of MB of code

use warpspec_lir::ir::{Int, Liveness, Module, Pass, Ty};
use warpspec_lir::opt;

use crate::{Code, Error, Jit};

/// `live_state(s, init, out)`: sets bit k of `out` when state atom k holds in `s`, an initial
/// state when `init` is set; returns 0, or 1 + the index of an atom whose evaluation failed
pub type LiveStateFn = unsafe extern "C" fn(*const u64, bool, *mut u64) -> u32;
/// `live_step(s, t, real, out)`: sets bit k of `out` when step atom k holds on `s -> t`, a
/// transition Next generated when `real` is set; returns as [`LiveStateFn`]
pub type LiveStepFn = unsafe extern "C" fn(*const u64, *const u64, bool, *mut u64) -> u32;
/// `live_step_fault(s, t)`: the `FAULT_*` code of the first check that fails among the
/// PROPERTY's `[][A]_v` conjuncts on `s -> t`, or 0
pub type LiveStepFaultFn = unsafe extern "C" fn(*const u64, *const u64) -> u32;

/// A model's liveness atoms, compiled to native code
pub struct LiveModel {
    _code: Code,
    words: usize,
    state_words: usize,
    step_words: usize,
    state: LiveStateFn,
    step: LiveStepFn,
    step_fault: Option<LiveStepFaultFn>,
}

// SAFETY: as CompiledModel's: the code is immutable once finalized
unsafe impl Send for LiveModel {}
unsafe impl Sync for LiveModel {}

impl LiveModel {
    /// Compiles `m`'s liveness atoms; `None` for a model whose PROPERTIES need no liveness
    /// pass, and an error for one whose atoms did not lower, so a caller never runs the
    /// search without the checks the PROPERTIES ask for. A model with an interned-value
    /// arena is refused, as only its search's arena reads its states' handles
    /// ([`Self::compile_with`])
    pub fn compile(m: &Module) -> Result<Option<Self>, Error> {
        if m.intern.is_some() {
            return Err(Error::new(
                "module",
                "the model's states hold handles into its search's arena, which compile_with takes",
            ));
        }
        Self::compile_with(m, &crate::Hosts::new(m, None))
    }

    /// [`Self::compile`] against the arena the model's search was compiled against, for a
    /// model that has one
    pub fn compile_with(m: &Module, hosts: &crate::Hosts) -> Result<Option<Self>, Error> {
        let live = match &m.live {
            Liveness::Off => return Ok(None),
            Liveness::Unsupported(why) => {
                return Err(Error::new(
                    "live",
                    format!("the liveness atoms did not lower: {why}"),
                ));
            }
            Liveness::Lowered(l) => l,
        };
        let words = |n: u64| Ty::Array(Box::new(Ty::Int(Int::U64)), n);
        let state = words(m.meta.words);
        let (sw, ew) = (live.state_words(), live.step_words());
        for (name, want) in [
            (
                "live_state",
                vec![
                    (Pass::Ref, state.clone()),
                    (Pass::Value, Ty::Bool),
                    (Pass::RefMut, words(sw)),
                ],
            ),
            (
                "live_step",
                vec![
                    (Pass::Ref, state.clone()),
                    (Pass::Ref, state.clone()),
                    (Pass::Value, Ty::Bool),
                    (Pass::RefMut, words(ew)),
                ],
            ),
        ] {
            let f = live
                .funcs
                .iter()
                .find(|f| f.name == name)
                .ok_or_else(|| Error::new(name, "the model has no such function"))?;
            let got: Vec<(Pass, Ty)> = f
                .params
                .iter()
                .map(|p| Some((p.pass, f.locals.get(p.local.0 as usize)?.ty.clone())))
                .collect::<Option<_>>()
                .ok_or_else(|| Error::new(name, "a parameter local undeclared"))?;
            if f.sink || f.ret != Ty::Int(Int::U32) || got != want {
                return Err(Error::new(
                    name,
                    "not the signature the liveness pass calls",
                ));
            }
        }

        let fault = live.funcs.iter().find(|f| f.name == "live_step_fault");
        if let Some(f) = fault {
            let got: Vec<(Pass, Ty)> = f
                .params
                .iter()
                .map(|p| Some((p.pass, f.locals.get(p.local.0 as usize)?.ty.clone())))
                .collect::<Option<_>>()
                .ok_or_else(|| Error::new("live_step_fault", "a parameter local undeclared"))?;
            if f.sink
                || f.ret != Ty::Int(Int::U32)
                || got != [(Pass::Ref, state.clone()), (Pass::Ref, state.clone())]
            {
                return Err(Error::new(
                    "live_step_fault",
                    "not the signature the liveness pass calls",
                ));
            }
        }
        let mut exports = vec!["live_state", "live_step"];
        if fault.is_some() {
            exports.push("live_step_fault");
        }
        // the atoms' parts, compiled with an export's signature, which Jit refuses for any
        // other
        let apart: Vec<&str> = live
            .funcs
            .iter()
            .map(|f| f.name.as_str())
            .filter(|n| !exports.contains(n))
            .collect();

        // the atoms are ordinary functions of a module without a liveness pass of its own
        let mut with = m.clone();
        with.funcs.extend(live.funcs.iter().cloned());
        with.live = Liveness::Off;
        // a model that calls the runtime has no liveness pass, which the generator refuses
        let hosts = crate::Hosts {
            runtime: None,
            arena: hosts.arena.clone(),
        };
        let jit = Jit::with_apart(&opt::optimize(&with), &exports, &apart, &hosts)?;
        // SAFETY: the signatures checked above are the ones Jit::new compiled these functions
        // with: a reference is a pointer, a bool an i8, a u32 an i32
        let (state, step) = unsafe {
            (
                std::mem::transmute::<*const u8, LiveStateFn>(jit.ptr("live_state")),
                std::mem::transmute::<*const u8, LiveStepFn>(jit.ptr("live_step")),
            )
        };
        // SAFETY: as above, the signature checked
        let step_fault = fault.is_some().then(|| unsafe {
            std::mem::transmute::<*const u8, LiveStepFaultFn>(jit.ptr("live_step_fault"))
        });
        Ok(Some(LiveModel {
            step_fault,
            _code: jit.code,
            words: m.meta.words as usize,
            state_words: sw as usize,
            step_words: ew as usize,
            state,
            step,
        }))
    }

    /// The `FAULT_*` code of the first check that fails among the PROPERTY's `[][A]_v`
    /// conjuncts on `s -> t`; 0 when none does or the model has no `step_fault`
    pub fn step_fault(&self, s: &[u64], t: &[u64]) -> u32 {
        assert_eq!(s.len(), self.words, "a state of the model's width");
        assert_eq!(t.len(), self.words, "a state of the model's width");
        // SAFETY: `s` and `t` each hold one state
        self.step_fault
            .map_or(0, |f| unsafe { f(s.as_ptr(), t.as_ptr()) })
    }

    /// u64 words of state atom bits `live_state` writes, one at least
    pub fn state_words(&self) -> usize {
        self.state_words
    }

    /// u64 words of step atom bits `live_step` writes, one at least
    pub fn step_words(&self) -> usize {
        self.step_words
    }

    /// The raw functions, valid while `self` lives. Each reads `words` words per state and
    /// ors its bits into `state_words` or `step_words` words at `out`, which the caller zeroes
    pub fn entry_points(&self) -> (LiveStateFn, LiveStepFn) {
        (self.state, self.step)
    }

    /// Ors the state atoms that hold in `s` into `out`; 0, or 1 + the atom whose evaluation
    /// failed
    pub fn live_state(&self, s: &[u64], init: bool, out: &mut [u64]) -> u32 {
        assert_eq!(s.len(), self.words, "a state of the model's width");
        assert_eq!(out.len(), self.state_words, "a word per 64 state atoms");
        // SAFETY: `s` holds one state and `out` every state atom's bit
        unsafe { (self.state)(s.as_ptr(), init, out.as_mut_ptr()) }
    }

    /// Ors the step atoms that hold on `s -> t` into `out`; as [`LiveModel::live_state`]
    pub fn live_step(&self, s: &[u64], t: &[u64], real: bool, out: &mut [u64]) -> u32 {
        assert_eq!(s.len(), self.words, "a state of the model's width");
        assert_eq!(t.len(), self.words, "a state of the model's width");
        assert_eq!(out.len(), self.step_words, "a word per 64 step atoms");
        // SAFETY: `s` and `t` hold one state each and `out` every step atom's bit
        unsafe { (self.step)(s.as_ptr(), t.as_ptr(), real, out.as_mut_ptr()) }
    }
}

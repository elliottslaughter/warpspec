//! Action enumeration into slots, following TLC's successor semantics
//!
//! TLC's `getNextStates` walks an action as a conjunction list with a continuation: a
//! disjunction, an `\E`, an `x' \in S`, or an action-level IF or CASE forks the walk,
//! and each completed branch yields one successor. So a guard `A \/ B` with both true
//! yields the successor twice. With the cfg's constants known every fork is over a
//! constant set, so the walk unrolls at generation time into a flat list of slots, each
//! with literal bindings: guards over the current state (which become one bit of the
//! enabled mask), guards that read primed variables, and the primed assignments

use crate::cv::{CV, EVAL_ERROR, R};
use crate::stage::{Bind, Cx, Env, Gen, Kind, V, lookup};
use std::rc::Rc;
use tla_mc::ast::Ast;

/// The operator `\\cdot` is read as, since tla-mc does not parse it
pub const CDOT: &str = "\\oslash";

impl<'a> Gen<'a> {
    fn guard(&self, mut br: Cx, v: V) -> R<Option<Cx>> {
        Ok(match v {
            V::C(CV::Bool(true)) => Some(br),
            // errors raised before a guard that never holds are still TLC's
            V::C(CV::Bool(false)) if br.err_at.is_empty() => None,
            V::C(CV::Bool(false)) => {
                br.dead = true;
                Some(br)
            }
            V::B(c) => {
                if br.used_prime {
                    br.post.push(c);
                } else {
                    br.pre.push(c);
                }
                Some(br)
            }
            _ => return Err(format!("action guard is not a boolean: {v:?}")),
        })
    }

    /// Folds a primeless fork into branch `br` as a guard plus a branch count, so its
    /// branches, which all yield the same successor, stay one slot
    fn count_guard(&self, mut br: Cx, env: &Env<'a>, e: &'a Ast) -> R<Option<Cx>> {
        br.used_prime = false;
        let m = self.mult(&mut br, env, e)?;
        match m {
            V::C(CV::Int(0)) => self.guard(br, V::C(CV::Bool(false))),
            V::C(CV::Int(1)) => Ok(Some(br)),
            V::C(CV::Int(_)) => {
                br.mult.push(m);
                Ok(Some(br))
            }
            _ => {
                let g = self.positive(&mut br, m.clone())?;
                let used = br.used_prime;
                let Some(mut b) = self.guard(br, g)? else {
                    return Ok(None);
                };
                b.used_prime = used;
                b.mult.push(m);
                Ok(Some(b))
            }
        }
    }

    /// Evaluates `e` as a guard in branch `br`
    fn guard_expr(&self, mut br: Cx, env: &Env<'a>, e: &'a Ast) -> R<Option<Cx>> {
        br.used_prime = false;
        match self.ev_branch(&mut br, env, e)? {
            Some(v) => self.guard(br, v),
            None => Ok(Some(br)),
        }
    }

    /// Evaluates `e` in branch `br`, or ends the branch at a TLA+ evaluation error, which TLC
    /// raises only when the branch's guards so far hold. A branch with no guard would raise it
    /// in every state, more likely a gap in the staging than in the spec, so it stays fatal
    fn ev_branch(&self, br: &mut Cx, env: &Env<'a>, e: &'a Ast) -> R<Option<V>> {
        let (n, ne) = (br.checks.len(), br.err_at.len());
        match self.ev(br, env, e) {
            Ok(v) => Ok(Some(v)),
            Err(m) if m.starts_with(EVAL_ERROR) && !(br.pre.is_empty() && br.post.is_empty()) => {
                br.checks.truncate(n);
                br.err_at.truncate(ne);
                br.checks.push(("false".into(), Kind::Error));
                br.failed = Some(m[EVAL_ERROR.len()..].to_string());
                Ok(None)
            }
            Err(m) => Err(m),
        }
    }

    fn is_var(&self, n: &str) -> bool {
        self.vars.iter().any(|v| v == n)
    }

    /// The variable an assignment target names: `x'` in Next, `x` in Init, also through an
    /// operator parameter that was passed one
    fn target(&self, br: &Cx, env: &Env<'a>, lhs: &Ast) -> Option<String> {
        match lhs {
            Ast::Prime(x) if !br.init => match &**x {
                Ast::Ident(v) if self.is_var(v) && lookup(env, v).is_none() => Some(v.clone()),
                // q' for a parameter q passed a variable
                Ast::Ident(n) => match lookup(env, n) {
                    Some(Bind::Lazy(a @ Ast::Ident(_), e2)) => {
                        let e2 = e2.clone();
                        self.target(br, &e2, &Ast::Prime(Box::new((*a).clone())))
                    }
                    Some(_) => None,
                    None => self
                        .alias(n)
                        .and_then(|a| self.target(br, &None, &Ast::Prime(Box::new(a.clone())))),
                },
                _ => None,
            },
            Ast::Ident(n) => match lookup(env, n) {
                Some(Bind::Lazy(a, e2)) => {
                    let e2 = e2.clone();
                    self.target(br, &e2, a)
                }
                Some(_) => None,
                None if br.init && self.is_var(n) => Some(n.clone()),
                None => self.alias(n).and_then(|a| self.target(br, &None, a)),
            },
            _ => None,
        }
    }

    /// The name a nullary definition such as `x == v` stands for, as INSTANCE's `contents <- v`
    /// defines one; `x` is then the variable `v` wherever it is assigned
    fn alias(&self, n: &str) -> Option<&'a Ast> {
        match self.defs.get(n).copied() {
            Some(d) if d.params.is_empty() && matches!(d.body, Ast::Ident(_)) => Some(&d.body),
            _ => None,
        }
    }

    pub fn enumerate(&self, e: &'a Ast, env: &Env<'a>, br: Cx) -> R<Vec<Cx>> {
        // in Init an unprimed `x \in S` assigns, so only Next folds primeless forks
        if !br.init
            && (matches!(e, Ast::Or(_) | Ast::Quant(..) | Ast::Bin("=>", ..))
                || self.is_let_fn_app(env, e))
            && self.is_primeless(e, env)
        {
            return Ok(self.count_guard(br, env, e)?.into_iter().collect());
        }
        match e {
            Ast::And(xs) => {
                let outer = self.cont.get();
                let mut brs = vec![br];
                for (i, x) in xs.iter().enumerate() {
                    let mut next = Vec::new();
                    for b in brs {
                        if b.failed.is_some() || b.dead {
                            next.push(b);
                            continue;
                        }
                        self.cont.set(outer || i + 1 < xs.len());
                        let r = self.enumerate(x, env, b);
                        self.cont.set(outer);
                        next.extend(r?);
                    }
                    brs = next;
                    if brs.is_empty() {
                        break;
                    }
                }
                Ok(brs)
            }
            // TLC (with tlc2.tool.impl.Tool.cdot) collects A's successors, counting each as
            // generated, then takes B from each as the current state, starting again from the
            // assignments made before the composition (Tool.java getNextStatesApplSwitch)
            Ast::Bin(op, a, b) if *op == CDOT && self.cdot => {
                // TLC walks the conjuncts after the composition once after A and again after
                // B, from the intermediate state
                if self.cont.get() {
                    return Err("\\cdot followed by more conjuncts".into());
                }
                if br.over.is_some() || br.init {
                    return Err("\\cdot inside the second action of \\cdot, or in Init".into());
                }
                let before = br.assigns.clone();
                let mut out = Vec::new();
                for ab in self.enumerate(a, env, br)? {
                    // TLC's count for a composition inside A differs from one per branch
                    if ab.ghost {
                        return Err("\\cdot inside the first action of \\cdot".into());
                    }
                    if ab.failed.is_some() || ab.dead {
                        out.push(ab);
                        continue;
                    }
                    let mut ghost = ab.clone();
                    ghost.ghost = true;
                    ghost.label.push("(first of \\cdot)".into());
                    out.push(ghost);
                    let mut b0 = ab;
                    let mid = std::mem::replace(&mut b0.assigns, before.clone());
                    b0.over = Some(Rc::new(mid));
                    b0.src = None;
                    b0.used_prime = false;
                    out.extend(self.enumerate(b, env, b0)?);
                }
                Ok(out)
            }
            Ast::Or(xs) => {
                let mut out = Vec::new();
                for x in xs {
                    out.extend(self.enumerate(x, env, br.clone())?);
                }
                Ok(out)
            }
            Ast::Quant(false, bounds, body) => {
                let mut b0 = br;
                let combos = self.bindings(&mut b0, env, bounds)?;
                let mut out = Vec::new();
                for (e2, g, lab) in combos {
                    let Some(mut b) = self.guard(b0.clone(), g)? else {
                        continue;
                    };
                    if b.dead {
                        out.push(b);
                        continue;
                    }
                    b.label.extend(lab);
                    out.extend(self.enumerate(body, &e2, b)?);
                }
                Ok(out)
            }
            // TLC walks an action-level \A as the conjunction of its instances, each one
            // an action, so an \E inside forks once per witness per instance
            // (Tool.java getNextStates, case OPCODE_bf)
            Ast::Quant(true, bounds, body) => {
                let mut b0 = br;
                let combos = self.bindings(&mut b0, env, bounds)?;
                // the instances are conjoined, so each one may have others after it
                let outer = self.cont.replace(true);
                let r = self.enumerate_all(body, combos, b0);
                self.cont.set(outer);
                r
            }
            Ast::If(c, a, b) => {
                let mut b0 = br;
                b0.used_prime = false;
                let Some(cv) = self.ev_branch(&mut b0, env, c)? else {
                    return Ok(vec![b0]);
                };
                match cv {
                    V::C(CV::Bool(true)) => self.enumerate(a, env, b0),
                    V::C(CV::Bool(false)) => self.enumerate(b, env, b0),
                    _ => {
                        let mut out = Vec::new();
                        if let Some(x) = self.guard(b0.clone(), cv.clone())? {
                            out.extend(self.enumerate(a, env, x)?);
                        }
                        let used = b0.used_prime;
                        let mut b1 = b0;
                        let ncv = self.not(&mut b1, cv)?;
                        b1.used_prime = used;
                        if let Some(y) = self.guard(b1, ncv)? {
                            out.extend(self.enumerate(b, env, y)?);
                        }
                        Ok(out)
                    }
                }
            }
            Ast::Case(arms, other) => {
                // TLC takes the first arm whose guard holds
                let mut out = Vec::new();
                let mut rest = Some(br);
                for (c, x) in arms {
                    let Some(mut b0) = rest.take() else { break };
                    b0.used_prime = false;
                    let Some(cv) = self.ev_branch(&mut b0, env, c)? else {
                        out.push(b0);
                        return Ok(out);
                    };
                    let used = b0.used_prime;
                    // a constant condition leaves one live side, which keeps the errors raised
                    // so far, so the other side is dropped rather than kept as a dead branch
                    if let Some(b) = self.guard(b0.clone(), cv.clone())?
                        && !b.dead
                    {
                        out.extend(self.enumerate(x, env, b)?);
                    }
                    let ncv = self.not(&mut b0, cv)?;
                    b0.used_prime = used;
                    rest = self.guard(b0, ncv)?.filter(|b| !b.dead);
                }
                match (rest, other) {
                    (Some(b), Some(o)) => out.extend(self.enumerate(o, env, b)?),
                    // no arm holds and there is no OTHER: TLC's error, a slot that stops the
                    // run once the conditions' negations hold
                    (Some(mut b), None) => {
                        self.check(&mut b, "false".into(), Kind::Error);
                        out.push(b);
                    }
                    (None, _) => {}
                }
                Ok(out)
            }
            Ast::Let(defs, body) => {
                let env2 = self.bind_let(env, defs);
                self.enumerate(body, &env2, br)
            }
            Ast::Apply(n, args) => match self.user_call(env, n, args)? {
                Some((body, e2)) => {
                    let mut b = br;
                    let mut argl = Vec::new();
                    for a in args.iter() {
                        let mut probe = b.clone();
                        match self.ev(&mut probe, env, a) {
                            Ok(V::C(c)) => argl.push(c.to_string()),
                            _ => argl.push("_".into()),
                        }
                    }
                    b.label.push(format!("{n}({})", argl.join(", ")));
                    self.enumerate(body, &e2, b)
                }
                None => self.guard_expr(br, env, e).map(|b| b.into_iter().collect()),
            },
            Ast::Ident(n) => {
                if let Some(Bind::Lazy(a, e2)) = lookup(env, n) {
                    let e2 = e2.clone();
                    return self.enumerate(a, &e2, br);
                }
                if lookup(env, n).is_none() && !self.is_var(n) && !self.consts.contains_key(n) {
                    let n2 = self.subst.get(n).map(|s| s.as_str()).unwrap_or(n);
                    if let Some(d) = self.defs.get(n2)
                        && d.params.is_empty()
                    {
                        let mut b = br;
                        b.label.push(n.clone());
                        return self.enumerate(&d.body, &None, b);
                    }
                }
                self.guard_expr(br, env, e).map(|b| b.into_iter().collect())
            }
            Ast::Bin("=", lhs, rhs) => {
                if let Some(v) = self.target(&br, env, lhs)
                    && !br.assigns.contains_key(&v)
                {
                    let mut b = br;
                    let Some(val) = self.ev_branch(&mut b, env, rhs)? else {
                        return Ok(vec![b]);
                    };
                    b.assigns.insert(v, val);
                    return Ok(vec![b]);
                }
                self.guard_expr(br, env, e).map(|b| b.into_iter().collect())
            }
            Ast::Bin("\\in", lhs, rhs) => {
                if let Some(v) = self.target(&br, env, lhs)
                    && !br.assigns.contains_key(&v)
                {
                    let mut b0 = br;
                    let Some(s) = self.ev_branch(&mut b0, env, rhs)? else {
                        return Ok(vec![b0]);
                    };
                    let dom = self.domain_of(&mut b0, &s)?;
                    let mut out = Vec::new();
                    for (x, g) in dom {
                        let Some(mut b) = self.guard(b0.clone(), g)? else {
                            continue;
                        };
                        b.label.push(format!("{v}'={x}"));
                        b.assigns.insert(v.clone(), V::C(x));
                        out.push(b);
                    }
                    return Ok(out);
                }
                self.guard_expr(br, env, e).map(|b| b.into_iter().collect())
            }
            Ast::Unchanged(x) => {
                let mut b = br;
                let mut guards = Vec::new();
                for v in self.unchanged_vars(env, x)? {
                    let old = self.read_var(&mut b, &v)?;
                    match b.assigns.get(&v).cloned() {
                        None => {
                            b.assigns.insert(v, old);
                        }
                        Some(new) => guards.push(self.eq(&mut b, &new, &old)?),
                    }
                }
                let mut out = Some(b);
                for g in guards {
                    let Some(mut b) = out.take() else { break };
                    b.used_prime = true;
                    out = self.guard(b, g)?;
                }
                Ok(out.into_iter().collect())
            }
            Ast::Bool(true) => Ok(vec![br]),
            Ast::Bool(false) => Ok(self.guard(br, V::C(CV::Bool(false)))?.into_iter().collect()),
            Ast::Temporal(..) | Ast::BoxAction(..) => {
                Err("temporal operator inside an action".into())
            }
            _ => self.guard_expr(br, env, e).map(|b| b.into_iter().collect()),
        }
    }

    /// The instances of an action-level \\A, conjoined
    fn enumerate_all(
        &self,
        body: &'a Ast,
        combos: Vec<(Env<'a>, V, Vec<String>)>,
        b0: Cx,
    ) -> R<Vec<Cx>> {
        let mut brs = vec![b0];
        for (e2, g, _) in combos {
            let mut next = Vec::new();
            for b in brs {
                if b.failed.is_some() || b.dead {
                    next.push(b);
                    continue;
                }
                match &g {
                    V::C(CV::Bool(true)) => next.extend(self.enumerate(body, &e2, b)?),
                    V::C(CV::Bool(false)) => next.push(b),
                    _ => {
                        // an element outside a runtime domain has no instance
                        if let Some(x) = self.guard(b.clone(), g.clone())? {
                            next.extend(self.enumerate(body, &e2, x)?);
                        }
                        let mut b1 = b;
                        let used = b1.used_prime;
                        let ng = self.not(&mut b1, g.clone())?;
                        b1.used_prime = used;
                        next.extend(self.guard(b1, ng)?);
                    }
                }
            }
            brs = next;
            if brs.is_empty() {
                break;
            }
        }
        Ok(brs)
    }

    /// Init and Next from the cfg: INIT/NEXT, or SPECIFICATION's `Init /\\ [][Next]_v /\\ ...`;
    /// several state predicates are conjoined into one Init, and fairness is dropped
    pub fn spec_parts(&self, spec: &str) -> R<(&'a Ast, &'a Ast)> {
        let d = self.defs.get(spec).ok_or(format!("no definition {spec}"))?;
        let mut inits = Vec::new();
        let mut next = None;
        // fairness matters only for liveness, which this generator does not check
        fn fairness<'b>(g: &Gen<'b>, a: &'b Ast) -> bool {
            match a {
                Ast::Temporal("WF" | "SF", _) => true,
                // <>[][A]_v constrains only infinite behaviors' suffixes, as fairness does
                Ast::Temporal("<>", xs) => matches!(
                    xs.as_slice(),
                    [Ast::Temporal("[]", ys)] if matches!(ys.as_slice(), [Ast::BoxAction(..)])
                ),
                Ast::And(xs) => xs.iter().all(|x| fairness(g, x)),
                Ast::Quant(_, _, body) => fairness(g, body),
                Ast::Ident(n) => g
                    .defs
                    .get(n.as_str())
                    .is_some_and(|d| d.params.is_empty() && fairness(g, &d.body)),
                _ => false,
            }
        }
        fn walk<'b>(
            g: &Gen<'b>,
            a: &'b Ast,
            inits: &mut Vec<&'b Ast>,
            next: &mut Option<&'b Ast>,
        ) -> R<()> {
            if fairness(g, a) {
                return Ok(());
            }
            match a {
                Ast::And(xs) => xs.iter().try_for_each(|x| walk(g, x, inits, next)),
                Ast::Temporal("[]", xs) => match &xs[0] {
                    Ast::BoxAction(n, _) => {
                        if next.is_some() {
                            return Err("SPECIFICATION has two [][Next]_vars parts".into());
                        }
                        *next = Some(&**n);
                        Ok(())
                    }
                    _ => Err("[] of something other than [Next]_vars".into()),
                },
                Ast::Temporal(op, _) => Err(format!(
                    "unsupported temporal operator {op} in SPECIFICATION"
                )),
                // a named conjunction of Init, [][Next]_v and fairness, such as Spec == Init /\\ Live
                Ast::Ident(n)
                    if g.defs
                        .get(n.as_str())
                        .is_some_and(|d| d.params.is_empty() && has_temporal(&d.body)) =>
                {
                    walk(g, &g.defs[n.as_str()].body, inits, next)
                }
                // anything else is a state predicate, which TLC conjoins into Init
                _ => {
                    inits.push(a);
                    Ok(())
                }
            }
        }
        fn has_temporal(a: &Ast) -> bool {
            match a {
                Ast::Temporal(..) => true,
                Ast::And(xs) => xs.iter().any(has_temporal),
                _ => false,
            }
        }
        walk(self, &d.body, &mut inits, &mut next)?;
        let init: &'a Ast = match inits.len() {
            0 => return Err("SPECIFICATION has no Init".into()),
            1 => inits[0],
            // the generator runs once per model, so leaking the joined Init is free
            _ => Box::leak(Box::new(Ast::And(inits.into_iter().cloned().collect()))),
        };
        Ok((init, next.ok_or("SPECIFICATION has no [][Next]_vars")?))
    }

    /// Flattens a predicate into conjuncts, unrolling `\A` over constant domains and
    /// expanding operators; each conjunct comes with the scope it evaluates in
    pub fn conjuncts(&self, e: &'a Ast, env: &Env<'a>, out: &mut Vec<(&'a Ast, Env<'a>)>) -> R<()> {
        match e {
            Ast::And(xs) => xs.iter().try_for_each(|x| self.conjuncts(x, env, out)),
            Ast::Quant(true, bounds, body) => {
                let mut cx = Cx::default();
                match self.bindings(&mut cx, env, bounds) {
                    Ok(combos)
                        if combos
                            .iter()
                            .all(|(_, g, _)| matches!(g, V::C(CV::Bool(true)))) =>
                    {
                        for (e2, _, _) in combos {
                            self.conjuncts(body, &e2, out)?;
                        }
                        Ok(())
                    }
                    _ => {
                        out.push((e, env.clone()));
                        Ok(())
                    }
                }
            }
            Ast::Ident(n)
                if lookup(env, n).is_none() && !self.is_var(n) && !self.consts.contains_key(n) =>
            {
                match self.defs.get(n.as_str()) {
                    Some(d) if d.params.is_empty() => self.conjuncts(&d.body, &None, out),
                    _ => {
                        out.push((e, env.clone()));
                        Ok(())
                    }
                }
            }
            Ast::Apply(n, args) => match self.user_call(env, n, args)? {
                Some((body, e2)) => self.conjuncts(body, &e2, out),
                None => {
                    out.push((e, env.clone()));
                    Ok(())
                }
            },
            Ast::Let(defs, body) => {
                let env2 = self.bind_let(env, defs);
                self.conjuncts(body, &env2, out)
            }
            _ => {
                out.push((e, env.clone()));
                Ok(())
            }
        }
    }
}

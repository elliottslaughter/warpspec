//! `I == INSTANCE M WITH x <- e, ...`, by rewriting
//!
//! Every definition D of M (and of the modules M extends) becomes a definition `I!D` of the
//! instantiating module, its body renamed so that
//! - a reference to another definition of M is to its `I!` copy
//! - a constant or variable x of M named in WITH is a reference to a new zero-argument
//!   definition `I!__sub_x == e`, evaluated in the instantiating module's scope, so nothing M
//!   binds can capture a name in e (and `x'` is `e'`: e evaluated in the next state)
//! - a constant or variable of M not named in WITH is left as it is: the same name in the
//!   instantiating module (TLA+'s implicit substitution)
//! - names M binds (parameters, quantifiers, LET) shadow all of the above
//!
//! A bare `INSTANCE M` does the same with no `I!` prefix, naming its substitutions
//! `M!__sub_x`. A parameterized instance's parameters are left to the caller. An operator
//! constant `F(_)` or `_ ++ _` of M that WITH substitutes, other than by `F <- F`, cannot be
//! expanded where M applies it or passes it on, since `I!__sub_F` takes no arguments; that is
//! an error. So is an instance brought from a LET whose implicit substitution would take a
//! name bound around it, which module level cannot see

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::{Ast, Bound, Def, Instance, Module, PathEl};

/// The definitions and assumptions an instance brings into the instantiating module
#[derive(Debug)]
pub struct Expanded {
    /// The substitutions' definitions `I!__sub_x`, then each renamed definition of the group
    pub defs: Vec<Rc<Def>>,
    /// The group's assumptions, renamed
    pub assumes: Vec<Ast>,
    /// Each renamed definition: its new name, then its module of origin and its name there
    pub origins: Vec<(String, (String, String))>,
}

struct Rewrite {
    prefix: String,
    defs: HashSet<String>,
    subs: HashMap<String, String>,
    /// The operator constants substituted other than by themselves
    operators: HashSet<String>,
    /// The names substituted by themselves, `F <- F`, whose applications keep naming the
    /// instantiating module's F, as TLA+ means
    identity: HashSet<String>,
    /// The first substituted name found applied to arguments, and the definition applying it
    applied: RefCell<Option<(String, String)>>,
    /// The definition being rewritten, for that error
    current: RefCell<String>,
}

impl Rewrite {
    fn name(&self, n: &str, bound: &[String]) -> Option<String> {
        if bound.iter().any(|b| b == n) {
            return None;
        }
        if let Some(s) = self.subs.get(n) {
            return Some(s.clone());
        }
        if self.defs.contains(n) {
            return Some(format!("{}{n}", self.prefix));
        }
        None
    }

    fn def(&self, d: &Def, bound: &mut Vec<String>, name: String) -> Rc<Def> {
        let n = bound.len();
        bound.extend(d.params.iter().cloned());
        let body = self.ast(&d.body, bound);
        bound.truncate(n);
        Rc::new(Def {
            name,
            params: d.params.clone(),
            op_arity: d.op_arity.clone(),
            body,
        })
    }

    fn bound(&self, b: &Bound, bound: &mut Vec<String>) -> Bound {
        Bound {
            names: b.names.clone(),
            tuple: b.tuple,
            set: self.ast(&b.set, bound),
        }
    }

    /// A binder: the sets are rewritten outside the scope they open
    fn scoped(&self, bs: &[Bound], body: &Ast, bound: &mut Vec<String>) -> (Vec<Bound>, Ast) {
        let bs: Vec<Bound> = bs.iter().map(|b| self.bound(b, bound)).collect();
        let n = bound.len();
        bound.extend(bs.iter().flat_map(|b| b.names.iter().cloned()));
        let body = self.ast(body, bound);
        bound.truncate(n);
        (bs, body)
    }

    fn all(&self, v: &[Ast], bound: &mut Vec<String>) -> Vec<Ast> {
        v.iter().map(|x| self.ast(x, bound)).collect()
    }

    /// Records that the definition being rewritten uses the substituted operator `n`
    fn operator_use(&self, n: &str, bound: &[String]) {
        if !bound.iter().any(|b| b == n) && !self.identity.contains(n) {
            let mut applied = self.applied.borrow_mut();
            if applied.is_none() {
                *applied = Some((n.to_owned(), self.current.borrow().clone()));
            }
        }
    }

    fn ast(&self, a: &Ast, bound: &mut Vec<String>) -> Ast {
        let b = |x: Ast| Box::new(x);
        match a {
            Ast::Num(_) | Ast::Str(_) | Ast::Bool(_) | Ast::At => a.clone(),
            Ast::Ident(n) => {
                // an operator constant passed as an argument
                if self.operators.contains(n) {
                    self.operator_use(n, bound);
                }
                Ast::Ident(self.name(n, bound).unwrap_or_else(|| n.clone()))
            }
            Ast::Apply(n, args) => {
                // `I!__sub_F` takes no arguments, so an applied F cannot become it
                let renamed = if self.subs.contains_key(n) {
                    self.operator_use(n, bound);
                    None
                } else {
                    self.name(n, bound)
                };
                Ast::Apply(renamed.unwrap_or_else(|| n.clone()), self.all(args, bound))
            }
            Ast::Prime(x) => Ast::Prime(b(self.ast(x, bound))),
            Ast::Unchanged(x) => Ast::Unchanged(b(self.ast(x, bound))),
            Ast::Not(x) => Ast::Not(b(self.ast(x, bound))),
            Ast::Neg(x) => Ast::Neg(b(self.ast(x, bound))),
            Ast::And(v) => Ast::And(self.all(v, bound)),
            Ast::Or(v) => Ast::Or(self.all(v, bound)),
            Ast::Bin(op, l, r) => {
                if self.subs.contains_key(*op) {
                    self.operator_use(op, bound);
                }
                Ast::Bin(op, b(self.ast(l, bound)), b(self.ast(r, bound)))
            }
            Ast::Product(v) => Ast::Product(self.all(v, bound)),
            Ast::Prefix(op, x) => Ast::Prefix(op, b(self.ast(x, bound))),
            Ast::If(c, t, e) => Ast::If(
                b(self.ast(c, bound)),
                b(self.ast(t, bound)),
                b(self.ast(e, bound)),
            ),
            Ast::Case(arms, other) => Ast::Case(
                arms.iter()
                    .map(|(p, e)| (self.ast(p, bound), self.ast(e, bound)))
                    .collect(),
                other.as_ref().map(|o| b(self.ast(o, bound))),
            ),
            Ast::Let(defs, body) => {
                let n = bound.len();
                bound.extend(defs.iter().map(|d| d.name.clone()));
                let defs = defs
                    .iter()
                    .map(|d| self.def(d, bound, d.name.clone()))
                    .collect();
                let body = self.ast(body, bound);
                bound.truncate(n);
                Ast::Let(defs, b(body))
            }
            Ast::Quant(forall, bs, body) => {
                let (bs, body) = self.scoped(bs, body, bound);
                Ast::Quant(*forall, bs, b(body))
            }
            Ast::Choose(bd, body) | Ast::SetFilter(bd, body) => {
                let (mut bs, body) = self.scoped(std::slice::from_ref(&**bd), body, bound);
                let bd = Box::new(bs.pop().expect("one bound in, one bound out"));
                if matches!(a, Ast::Choose(..)) {
                    Ast::Choose(bd, b(body))
                } else {
                    Ast::SetFilter(bd, b(body))
                }
            }
            Ast::SetMap(body, bs) => {
                let (bs, body) = self.scoped(bs, body, bound);
                Ast::SetMap(b(body), bs)
            }
            Ast::FuncCons(bs, body) => {
                let (bs, body) = self.scoped(bs, body, bound);
                Ast::FuncCons(bs, b(body))
            }
            Ast::SetEnum(v) => Ast::SetEnum(self.all(v, bound)),
            Ast::FuncSet(d, r) => Ast::FuncSet(b(self.ast(d, bound)), b(self.ast(r, bound))),
            Ast::Record(fs) => Ast::Record(
                fs.iter()
                    .map(|(f, e)| (f.clone(), self.ast(e, bound)))
                    .collect(),
            ),
            Ast::RecordSet(fs) => Ast::RecordSet(
                fs.iter()
                    .map(|(f, e)| (f.clone(), self.ast(e, bound)))
                    .collect(),
            ),
            Ast::Except(f, ups) => Ast::Except(
                b(self.ast(f, bound)),
                ups.iter()
                    .map(|(path, v)| {
                        let path = path
                            .iter()
                            .map(|el| match el {
                                PathEl::Idx(ix) => PathEl::Idx(self.all(ix, bound)),
                                PathEl::Field(f) => PathEl::Field(f.clone()),
                            })
                            .collect();
                        (path, self.ast(v, bound))
                    })
                    .collect(),
            ),
            Ast::App(f, args) => Ast::App(b(self.ast(f, bound)), self.all(args, bound)),
            Ast::Field(r, f) => Ast::Field(b(self.ast(r, bound)), f.clone()),
            Ast::Tuple(v) => Ast::Tuple(self.all(v, bound)),
            Ast::Lambda(ps, body) => {
                let n = bound.len();
                bound.extend(ps.iter().cloned());
                let body = self.ast(body, bound);
                bound.truncate(n);
                Ast::Lambda(ps.clone(), b(body))
            }
            Ast::BoxAction(x, v) => Ast::BoxAction(b(self.ast(x, bound)), b(self.ast(v, bound))),
            Ast::Temporal(k, v) => Ast::Temporal(k, self.all(v, bound)),
        }
    }
}

/// Expands `inst` over `group`: the instantiated module and the modules it extends, each with
/// its own instances already expanded into its definitions
///
/// Fails when WITH substitutes a name that no module of the group declares as a constant or
/// variable, when it substitutes an operator constant that the group applies or passes on,
/// other than by itself (`F <- F`), and when the instance comes from a LET and its implicit
/// substitutions would take a name bound around it ([`Instance::bound`]). The instance's parameters are not threaded through the definitions; a caller
/// that supports parameterized instances adds them
pub fn expand(inst: &Instance, group: &[Module]) -> Result<Expanded, String> {
    let prefix = if inst.name.is_empty() {
        String::new()
    } else {
        format!("{}!", inst.name)
    };
    let declared: HashSet<&str> = group
        .iter()
        .flat_map(|m| m.constants.iter().chain(m.variables.iter()))
        .map(String::as_str)
        .collect();
    let owner = if inst.name.is_empty() {
        &inst.module
    } else {
        &inst.name
    };
    // a LET instance's implicit substitutions would take the names bound around it
    if let Some(x) = group
        .iter()
        .flat_map(|m| m.constants.iter().chain(m.variables.iter()))
        .find(|x| inst.bound.binary_search(x).is_ok() && !inst.subs.iter().any(|(y, _)| y == *x))
    {
        return Err(format!(
            "INSTANCE {} in a LET: {x} would be substituted by the {x} bound around it, which module level cannot see",
            inst.module
        ));
    }
    let mut subs = HashMap::new();
    let mut defs = Vec::new();
    for (x, e) in &inst.subs {
        if !declared.contains(x.as_str()) {
            return Err(format!(
                "INSTANCE {}: {x} is not a constant or variable of {}",
                inst.module, inst.module
            ));
        }
        let name = format!("{owner}!__sub_{x}");
        defs.push(Rc::new(Def {
            name: name.clone(),
            params: vec![],
            op_arity: vec![],
            body: e.clone(),
        }));
        subs.insert(x.clone(), name);
    }
    let identity: HashSet<String> = inst
        .subs
        .iter()
        .filter(|(x, e)| matches!(e, Ast::Ident(y) if y == x))
        .map(|(x, _)| x.clone())
        .collect();
    let operators = inst
        .subs
        .iter()
        .map(|(x, _)| x)
        .filter(|x| !identity.contains(*x))
        .filter(|x| group.iter().any(|m| m.constant_arity.contains_key(*x)))
        .cloned()
        .collect();
    let rw = Rewrite {
        prefix: prefix.clone(),
        defs: group
            .iter()
            .flat_map(|m| m.defs.iter().map(|d| d.name.clone()))
            .collect(),
        subs,
        operators,
        identity,
        applied: RefCell::new(None),
        current: RefCell::new(String::new()),
    };
    let mut origins = Vec::new();
    for m in group {
        for d in &m.defs {
            *rw.current.borrow_mut() = d.name.clone();
            let name = format!("{prefix}{}", d.name);
            let origin = m
                .origins
                .get(&d.name)
                .cloned()
                .unwrap_or_else(|| (m.name.clone(), d.name.clone()));
            origins.push((name.clone(), origin));
            defs.push(rw.def(d, &mut Vec::new(), name));
        }
    }
    *rw.current.borrow_mut() = "an ASSUME".to_owned();
    let assumes = group
        .iter()
        .flat_map(|m| m.assumes.iter())
        .map(|a| rw.ast(a, &mut Vec::new()))
        .collect();
    if let Some((x, def)) = rw.applied.into_inner() {
        return Err(format!(
            "INSTANCE {}: WITH substitutes {x}, which {def} uses as an operator",
            inst.module
        ));
    }
    Ok(Expanded {
        defs,
        assumes,
        origins,
    })
}

//! Parameterized instances, `P(x) == INSTANCE M`, which tla-mc's parser refuses
//!
//! Before parsing, the definition loses its parameters and each use `P(a)!Op(b)` becomes
//! `P!Op(a, b)`; after parsing, `M`'s definitions expand as for `P == INSTANCE M` and each takes
//! the instance's parameters first, and `P(a)!Thm` names the statement of a theorem `Thm` of `M`.
//! A parameter is either a constant of `M` that the `WITH` clause does not substitute, so `M`'s
//! own definitions read it and cannot bind it, or a name `M` does not declare, which only the
//! `WITH` clause reads, and which `M` may then use for names of its own. The definitions take
//! the parameters under names no TLA+ source can write (`param_name`), so neither meaning
//! captures the other. `M` may declare variables: the definition `P!__sub_v` of a
//! substitution `v <- e` takes the parameters too when `e` reads one, so `v` reads `e` with the
//! instance's arguments, `v' = e2` assigns the variable `e` names through them, and
//! `UNCHANGED v` keeps it

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tla_mc::ast::{Ast, Def, Instance, Module};
use tla_mc::instance::Expanded;
use tla_mc::lexer::{Tok, Token};

/// The parameters of each parameterized instance a module defines, by instance name
pub type Params = HashMap<String, Vec<String>>;

fn is_op(t: Option<&Token>, op: &str) -> bool {
    matches!(t, Some(Token { tok: Tok::Op(o), .. }) if *o == op)
}

fn ident(t: Option<&Token>) -> Option<&str> {
    match t {
        Some(Token {
            tok: Tok::Ident(s), ..
        }) => Some(s),
        _ => None,
    }
}

/// The index of the `)` that closes the `(` at `open`
fn closing(toks: &[Token], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (i, t) in toks.iter().enumerate().skip(open) {
        if is_op(Some(t), "(") {
            depth += 1;
        } else if is_op(Some(t), ")") {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// The name a parameterized instance `P` with `n` parameters is parsed under, `P/n`; no TLA+
/// name holds a `/`, so a use with the wrong number of arguments names nothing
fn arity_name(name: &str, n: usize) -> String {
    format!("{name}/{n}")
}

/// How many expressions the tokens `toks` (an argument list without its parentheses) hold, as
/// tla-mc parses them
fn count_args(toks: &[Token]) -> Option<usize> {
    let (first, last) = (toks.first()?, toks.last()?);
    let at = |t: &Token, tok: Tok| Token {
        tok,
        line: t.line,
        col: t.col,
    };
    let mut tuple = vec![at(first, Tok::Op("<<"))];
    tuple.extend(toks.iter().cloned());
    tuple.push(at(last, Tok::Op(">>")));
    tuple.push(at(last, Tok::Eof));
    let mut p = tla_mc::parser::Parser::new(tuple);
    // the list's parentheses were matched, so the tuple ends at the closing `>>`
    match p.expr(0) {
        Ok(Ast::Tuple(xs)) => Some(xs.len()),
        _ => None,
    }
}

/// Rewrites a module's tokens so tla-mc parses its parameterized instances: each module-level
/// definition `P(x, y) == INSTANCE M` becomes `P/2 == INSTANCE M`, its parameters returned, and
/// each use `P(a)!Op` or `P(a)!Op(b)` becomes `P/1!Op(a)` or `P/1!Op(a, b)`. A use whose result is
/// itself instance-qualified, such as `P(a)!Q(b)!Op`, or that is itself qualified, such as
/// `I!P(a)!Op`, or whose arguments do not parse, is an error
pub fn rewrite(toks: &mut Vec<Token>) -> Result<Params, String> {
    let mut params = Params::new();
    let mut i = 0;
    while i < toks.len() {
        // a module-level definition `[LOCAL] P(x, y) == INSTANCE`, whose parameters are plain
        // names; one inside a LET is left for the parser to refuse
        let line_start = |j: usize| j == 0 || toks[j - 1].line != toks[j].line;
        let unit = (line_start(i) && toks[i].col == 0)
            || (i > 0
                && ident(toks.get(i - 1)) == Some("LOCAL")
                && line_start(i - 1)
                && toks[i - 1].col == 0);
        if unit
            && let (Some(name), true) = (ident(toks.get(i)), is_op(toks.get(i + 1), "("))
            && let Some(close) = closing(toks, i + 1)
            && is_op(toks.get(close + 1), "==")
            && ident(toks.get(close + 2)) == Some("INSTANCE")
        {
            let inner = &toks[i + 2..close];
            let names: Vec<String> = inner
                .iter()
                .step_by(2)
                .filter_map(|t| ident(Some(t)).map(str::to_string))
                .collect();
            let commas = inner.iter().skip(1).step_by(2).all(|t| is_op(Some(t), ","));
            if inner.len() % 2 == 1 && commas && names.len() == inner.len().div_ceil(2) {
                let key = arity_name(name, names.len());
                // TLA+ gives a name one definition whatever its arity, as the P/n names do not
                if params
                    .keys()
                    .any(|k| k.rsplit_once('/').map(|(b, _)| b) == Some(name))
                {
                    return Err(format!("parameterized instance {name} is defined twice"));
                }
                if let Some(p) = names
                    .iter()
                    .enumerate()
                    .find_map(|(k, p)| names[..k].contains(p).then_some(p))
                {
                    return Err(format!(
                        "parameterized instance {name} declares the parameter {p} twice"
                    ));
                }
                toks[i].tok = Tok::Ident(key.clone());
                params.insert(key, names);
                toks.drain(i + 1..=close);
                i += 1;
                continue;
            }
        }
        i += 1;
    }
    let mut i = 0;
    while i < toks.len() {
        // a use `P(a)!Op`, `P(a)!Op(b)`
        if let Some(name) = ident(toks.get(i))
            && is_op(toks.get(i + 1), "(")
            && let Some(close) = closing(toks, i + 1)
            && is_op(toks.get(close + 1), "!")
            && ident(toks.get(close + 2)).is_some()
        {
            let t = &toks[i];
            if i > 0 && is_op(toks.get(i - 1), "!") {
                return Err(format!(
                    "line {} col {}: an instance-qualified parameterized instance is not supported",
                    t.line, t.col
                ));
            }
            let n = count_args(&toks[i + 2..close]).ok_or_else(|| {
                format!(
                    "line {} col {}: the arguments of parameterized instance {name} do not parse",
                    t.line, t.col
                )
            })?;
            let head = Token {
                tok: Tok::Ident(arity_name(name, n)),
                line: t.line,
                col: t.col,
            };
            let bang = toks[close + 1].clone();
            let op = toks[close + 2].clone();
            // the moved `!Op` sits where the `(` was, so it stays inside any junction item
            let at = |t: &Token, tok: Tok| Token {
                tok,
                line: t.line,
                col: t.col,
            };
            let open = &toks[i + 1];
            let mut out = vec![
                head,
                at(open, bang.tok),
                at(open, op.tok),
                toks[i + 1].clone(),
            ];
            out.extend(toks[i + 2..close].iter().cloned());
            let end = if is_op(toks.get(close + 3), "(") {
                let close2 = closing(toks, close + 3)
                    .ok_or_else(|| format!("line {}: unclosed (", toks[close + 3].line))?;
                if close2 > close + 4 {
                    out.push(at(&toks[close], Tok::Op(",")));
                    out.extend(toks[close + 4..close2].iter().cloned());
                }
                out.push(toks[close2].clone());
                close2
            } else {
                out.push(toks[close].clone());
                close + 2
            };
            if is_op(toks.get(end + 1), "!") && ident(toks.get(end + 2)).is_some() {
                return Err(format!(
                    "line {} col {}: a parameterized instance whose operator is itself an instance is not supported",
                    toks[i].line, toks[i].col
                ));
            }
            let n = out.len();
            toks.splice(i..=end, out);
            i += n;
            continue;
        }
        i += 1;
    }
    Ok(params)
}

/// Every name `a` binds: quantified, CHOOSE, set and function variables, LAMBDA parameters, and
/// LET definitions with their parameters
fn bound_names(a: &Ast, out: &mut HashSet<String>) {
    let mut bs = |v: &[tla_mc::ast::Bound]| out.extend(v.iter().flat_map(|b| b.names.clone()));
    match a {
        Ast::Quant(_, v, _) | Ast::SetMap(_, v) | Ast::FuncCons(v, _) => bs(v),
        Ast::Choose(b, _) | Ast::SetFilter(b, _) => bs(std::slice::from_ref(&**b)),
        Ast::Lambda(ps, _) => out.extend(ps.iter().cloned()),
        Ast::Let(ds, _) => {
            for d in ds {
                out.insert(d.name.clone());
                out.extend(d.params.iter().cloned());
            }
        }
        _ => {}
    }
    for c in tla_mc::compile::children(a) {
        bound_names(c, out);
    }
}

/// Whether `a` calls `n` with arguments
fn applies(a: &Ast, n: &str) -> bool {
    matches!(a, Ast::Apply(x, _) if x == n)
        || tla_mc::compile::children(a)
            .into_iter()
            .any(|c| applies(c, n))
}

/// Refuses a WITH that names something other than a constant or variable of `M`, or one twice,
/// and an instance that substitutes a variable of `M` by an action or temporal formula,
/// written in WITH or, when WITH leaves the variable out, the definition of its name in
/// `outer`, the definitions the instantiating module sees. TLA+ rejects such a module, so
/// unlike `check_group` this holds whether the instance is used or not
pub fn check_with(
    inst: &Instance,
    group: &[Module],
    outer: &HashMap<&str, &Def>,
    cdot: bool,
) -> Result<(), String> {
    let m = &inst.module;
    // WITH names each constant or variable of M at most once
    for (k, (x, _)) in inst.subs.iter().enumerate() {
        if !group
            .iter()
            .any(|g| g.constants.contains(x) || g.variables.contains(x))
        {
            return Err(format!(
                "INSTANCE {m}: WITH {x} <- e names no constant or variable of {m}"
            ));
        }
        if inst.subs[..k].iter().any(|(y, _)| y == x) {
            return Err(format!("INSTANCE {m}: WITH substitutes {x} twice"));
        }
    }
    // a variable stands for a state function, so its substitution cannot prime or be temporal
    let vars: HashSet<&str> = group
        .iter()
        .flat_map(|g| g.variables.iter().map(String::as_str))
        .collect();
    if let Some((x, _)) = inst.subs.iter().find(|(x, e)| {
        vars.contains(x.as_str()) && action_level(e, outer, cdot, &mut HashSet::new())
    }) {
        return Err(format!(
            "INSTANCE {m}: WITH {x} <- e substitutes a variable by an action or temporal formula"
        ));
    }
    // a variable WITH leaves out is substituted by the definition of that name, if any
    if let Some(v) = vars.iter().find(|v| {
        !inst.subs.iter().any(|(x, _)| x == *v)
            && outer.get(*v).is_some_and(|d| {
                d.params.is_empty() && action_level(&d.body, outer, cdot, &mut HashSet::new())
            })
    }) {
        return Err(format!(
            "INSTANCE {m}: the definition {v} that substitutes {m}'s variable {v} is an action or temporal formula"
        ));
    }
    Ok(())
}

/// Refuses an instance whose expansion by tla-mc would not mean what TLA+ does: a definition
/// name two of `M`'s modules share (a LOCAL one, which tla-mc does not keep apart), one that
/// clashes with tla-mc's `__sub_` helpers, a WITH substitution for an operator constant other
/// than by the operator of the same name, which tla-mc substitutes only where it is not
/// applied, and, for a named instance, an infix or prefix operator, which is looked up by its
/// symbol rather than through the instance
pub fn check_group(inst: &Instance, group: &[Module]) -> Result<(), String> {
    let m = &inst.module;
    let mut seen: HashMap<&str, String> = HashMap::new();
    for d in group.iter().flat_map(|g| &g.defs) {
        let sig = format!("{:?}|{:?}|{:?}", d.params, d.op_arity, d.body);
        if let Some(prev) = seen.insert(d.name.as_str(), sig.clone())
            && prev != sig
        {
            return Err(format!("INSTANCE {m}: {} is defined twice", d.name));
        }
        if d.name.starts_with("__sub_") {
            return Err(format!("INSTANCE {m}: {} is a reserved name", d.name));
        }
        let symbolic = !d
            .name
            .starts_with(|c: char| c.is_alphanumeric() || c == '_');
        if !inst.name.is_empty() && symbolic {
            return Err(format!(
                "INSTANCE {m}: the operator {} cannot be scoped to the instance",
                d.name
            ));
        }
        // `x <- x` leaves an applied x naming the instantiating module's operator, which is
        // what TLA+ means by it
        if let Some((x, _)) = inst
            .subs
            .iter()
            .find(|(x, e)| !matches!(e, Ast::Ident(y) if y == x) && applies(&d.body, x))
        {
            return Err(format!(
                "INSTANCE {m}: WITH substitutes {x}, which {} applies as an operator",
                d.name
            ));
        }
    }
    Ok(())
}

/// Whether `a` writes a prime, UNCHANGED, action composition (when a module writes `\cdot`,
/// read as `act::CDOT`) or a temporal operator, directly or through the definitions `defs` it
/// names; `ENABLED` of an action is a state predicate
fn action_level(
    a: &Ast,
    defs: &HashMap<&str, &Def>,
    cdot: bool,
    seen: &mut HashSet<String>,
) -> bool {
    match a {
        Ast::Prime(_) | Ast::Unchanged(_) | Ast::BoxAction(..) => return true,
        Ast::Bin(op, ..) if cdot && *op == crate::act::CDOT => return true,
        Ast::Temporal(k, _) => return *k != "ENABLED",
        Ast::Ident(n) | Ast::Apply(n, _)
            if seen.insert(n.clone())
                && defs
                    .get(n.as_str())
                    .is_some_and(|d| action_level(&d.body, defs, cdot, seen)) =>
        {
            return true;
        }
        _ => {}
    }
    tla_mc::compile::children(a)
        .into_iter()
        .any(|c| action_level(c, defs, cdot, seen))
}

/// Whether `a` holds the name `n` anywhere, bound or free
fn mentions(a: &Ast, n: &str) -> bool {
    matches!(a, Ast::Ident(x) | Ast::Apply(x, _) if x == n)
        || tla_mc::compile::children(a)
            .into_iter()
            .any(|c| mentions(c, n))
}

/// The name the definitions of the parameterized instance `inst` take its parameter `p`
/// under, which no TLA+ source can write, bind or define
fn param_name(inst: &Instance, p: &str) -> String {
    format!("{}!/{p}", inst.name)
}

/// The definitions `P(x)!Op` of the parameterized instance `inst` of the modules `group`, each
/// taking the instance's parameters `ps` before its own; `M`'s ASSUMEs are dropped, since they
/// read the parameters and TLC checks only the root module's and those it extends
pub fn expand(inst: &Instance, ps: &[String], group: &[Module]) -> Result<Expanded, String> {
    let m = &inst.module;
    let consts: HashSet<&str> = group
        .iter()
        .flat_map(|g| g.constants.iter().map(String::as_str))
        .collect();
    let vars: HashSet<&str> = group
        .iter()
        .flat_map(|g| g.variables.iter().map(String::as_str))
        .collect();
    for p in ps {
        // `P(v) == INSTANCE M` for a variable v of M substitutes v by the parameter, whose
        // priming under ENABLED TLC treats as a variable of M's own
        if vars.contains(p.as_str()) {
            return Err(format!(
                "parameter {p} of INSTANCE {m} is a variable of {m}; substitute it with WITH {p} <- e"
            ));
        }
        if inst.subs.iter().any(|(x, _)| x == p) {
            return Err(format!(
                "parameter {p} of INSTANCE {m} is also substituted by WITH"
            ));
        }
    }
    check_group(inst, group)?;
    // M cannot bind a constant's name, but tla-mc does not check that; the renaming below
    // relies on it
    for d in group.iter().flat_map(|g| &g.defs) {
        let mut bound: HashSet<String> = d.params.iter().cloned().collect();
        bound_names(&d.body, &mut bound);
        if let Some(p) = ps
            .iter()
            .find(|p| consts.contains(p.as_str()) && bound.contains(*p))
        {
            return Err(format!(
                "{} of INSTANCE {m} binds the parameter {p}, a constant of {m}",
                d.name
            ));
        }
    }
    // a substitution that reads no parameter stays a nullary definition, so its variable is
    // assigned, kept and primed under ENABLED as for an unparameterized instance
    let constant_subs: HashSet<String> = inst
        .subs
        .iter()
        .filter(|(_, e)| !ps.iter().any(|p| mentions(e, p)))
        .map(|(x, _)| format!("{}!__sub_{x}", inst.name))
        .collect();
    let x = tla_mc::instance::expand(inst, group)?;
    let arity: HashMap<String, usize> = x
        .defs
        .iter()
        .filter(|d| !constant_subs.contains(&d.name))
        .map(|d| (d.name.clone(), d.params.len()))
        .collect();
    let subs: HashSet<String> = inst
        .subs
        .iter()
        .map(|(x, _)| format!("{}!__sub_{x}", inst.name))
        .collect();
    let qs: Vec<String> = ps.iter().map(|p| param_name(inst, p)).collect();
    let mut defs = Vec::new();
    for d in &x.defs {
        if constant_subs.contains(&d.name) {
            defs.push(d.clone());
            continue;
        }
        // a substitution reads each parameter, and M's definitions read only those that are
        // constants of M; a name M binds for itself stays its own
        let mut body = d.body.clone();
        for p in ps {
            if subs.contains(&d.name) || consts.contains(p.as_str()) {
                body = crate::rename(&body, p, &param_name(inst, p))
                    .map_err(|w| format!("{}: {w}", d.name))?;
            }
        }
        let mut err = None;
        let body = thread(&body, &qs, &arity, &mut err);
        if let Some(e) = err {
            return Err(format!("{}: {e}", d.name));
        }
        defs.push(Rc::new(Def {
            name: d.name.clone(),
            params: qs.iter().cloned().chain(d.params.iter().cloned()).collect(),
            op_arity: std::iter::repeat_n(0, ps.len())
                .chain(d.op_arity.iter().copied())
                .collect(),
            body,
        }));
    }
    // `P(x)!Thm` for a theorem `Thm == e` of M is e; tla-mc names the statement `Thm!:`
    let names: HashSet<String> = defs.iter().map(|d| d.name.clone()).collect();
    let thms: Vec<Rc<Def>> = defs
        .iter()
        .filter_map(|d| {
            let base = d.name.strip_suffix("!:")?;
            (!names.contains(base)).then(|| {
                Rc::new(Def {
                    name: base.to_string(),
                    params: d.params.clone(),
                    op_arity: d.op_arity.clone(),
                    body: d.body.clone(),
                })
            })
        })
        .collect();
    defs.extend(thms);
    Ok(Expanded {
        defs,
        assumes: vec![],
        origins: x.origins,
    })
}

/// `a` with the parameters passed first to every call of an instance definition; such a name
/// is never bound inside `a`, since it holds a `!`
fn thread(a: &Ast, ps: &[String], arity: &HashMap<String, usize>, err: &mut Option<String>) -> Ast {
    let args = |rest: Vec<Ast>| -> Vec<Ast> {
        ps.iter()
            .map(|p| Ast::Ident(p.clone()))
            .chain(rest)
            .collect()
    };
    match a {
        Ast::Ident(n) if arity.contains_key(n) => {
            if arity[n] > 0 {
                // an operator passed as an argument would need the parameters bound in
                err.get_or_insert(format!("operator {n} is passed as an argument"));
            }
            Ast::Apply(n.clone(), args(vec![]))
        }
        Ast::Apply(n, xs) if arity.contains_key(n) => Ast::Apply(
            n.clone(),
            args(xs.iter().map(|x| thread(x, ps, arity, err)).collect()),
        ),
        _ => tla_mc::compile::map_children(a, &mut |x| thread(x, ps, arity, err)),
    }
}

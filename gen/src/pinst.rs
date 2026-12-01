//! Parameterized instances, `P(x) == INSTANCE M`, which tla-mc's parser refuses
//!
//! Before parsing, the definition loses its parameters and each use `P(a)!Op(b)` becomes
//! `P!Op(a, b)`; after parsing, `M`'s definitions expand as for `P == INSTANCE M` and each takes
//! the instance's parameters first, and `P(a)!Thm` names the statement of a theorem `Thm` of `M`.
//! A parameter must be a constant of `M` that the `WITH` clause
//! does not substitute, so `M`'s own definitions read it and cannot bind its name, and `M` must
//! declare no variables, which TLC does not support either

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

/// Rewrites a module's tokens so tla-mc parses its parameterized instances: each definition
/// `P(x, y) == INSTANCE M` loses its parameters, which are returned, and each use `P(a)!Op` or
/// `P(a)!Op(b)` becomes `P!Op(a)` or `P!Op(a, b)`. A use whose result is itself instance-qualified,
/// such as `P(a)!Q(b)!Op`, or that is itself qualified, such as `I!P(a)!Op`, is an error
pub fn rewrite(toks: &mut Vec<Token>) -> Result<Params, String> {
    let mut params = Params::new();
    let mut i = 0;
    while i < toks.len() {
        // a definition `P(x, y) == INSTANCE`, whose parameters are plain names
        if let (Some(name), true) = (ident(toks.get(i)), is_op(toks.get(i + 1), "("))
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
                params.insert(name.to_string(), names);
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
        if ident(toks.get(i)).is_some()
            && is_op(toks.get(i + 1), "(")
            && let Some(close) = closing(toks, i + 1)
            && is_op(toks.get(close + 1), "!")
            && ident(toks.get(close + 2)).is_some()
        {
            if i > 0 && is_op(toks.get(i - 1), "!") {
                let t = &toks[i];
                return Err(format!(
                    "line {} col {}: an instance-qualified parameterized instance is not supported",
                    t.line, t.col
                ));
            }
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
                toks[i].clone(),
                at(open, bang.tok),
                at(open, op.tok),
                toks[i + 1].clone(),
            ];
            out.extend(toks[i + 2..close].iter().cloned());
            let end = if is_op(toks.get(close + 3), "(") {
                let close2 = closing(toks, close + 3)
                    .ok_or_else(|| format!("line {}: unclosed (", toks[close + 3].line))?;
                if close2 > close + 4 {
                    // `P()!Op(b)` has no instance arguments, so no comma joins them
                    if close > i + 2 {
                        out.push(at(&toks[close], Tok::Op(",")));
                    }
                    out.extend(toks[close + 4..close2].iter().cloned());
                }
                out.push(toks[close2].clone());
                close2
            } else {
                out.push(toks[close].clone());
                close + 2
            };
            if is_op(toks.get(end + 1), "!") && ident(toks.get(end + 2)).is_some() {
                let t = &toks[i];
                return Err(format!(
                    "line {} col {}: a parameterized instance whose operator is itself an instance is not supported",
                    t.line, t.col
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

/// The definitions `P(x)!Op` of the parameterized instance `inst` of the modules `group`, each
/// taking the instance's parameters `ps` before its own; `M`'s ASSUMEs are dropped, since they
/// read the parameters and TLC checks only the root module's and those it extends
pub fn expand(inst: &Instance, ps: &[String], group: &[Module]) -> Result<Expanded, String> {
    let m = &inst.module;
    if let Some(v) = group.iter().flat_map(|g| &g.variables).next() {
        return Err(format!(
            "parameterized INSTANCE {m} declares variable {v}; only constant modules are supported"
        ));
    }
    let consts: HashSet<&str> = group
        .iter()
        .flat_map(|g| g.constants.iter().map(String::as_str))
        .collect();
    for p in ps {
        if !consts.contains(p.as_str()) {
            return Err(format!(
                "parameter {p} of INSTANCE {m} is not a constant of {m}"
            ));
        }
        if inst.subs.iter().any(|(x, _)| x == p) {
            return Err(format!(
                "parameter {p} of INSTANCE {m} is also substituted by WITH"
            ));
        }
    }
    let x = tla_mc::instance::expand(inst, group)?;
    let arity: HashMap<String, usize> = x
        .defs
        .iter()
        .map(|d| (d.name.clone(), d.params.len()))
        .collect();
    let mut defs = Vec::new();
    for d in &x.defs {
        let mut err = None;
        let body = thread(&d.body, ps, &arity, &mut err);
        if let Some(e) = err {
            return Err(format!("{}: {e}", d.name));
        }
        defs.push(Rc::new(Def {
            name: d.name.clone(),
            params: ps.iter().cloned().chain(d.params.iter().cloned()).collect(),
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

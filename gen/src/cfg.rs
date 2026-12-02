//! The TLC config: tla-mc's parser, plus the module of each `X = [M]v`, which it reads as a
//! plain `X = v`
//!
//! TLC reads `X = [M]v` as the value v for the definition X of module M, which replaces X's
//! body wherever M is extended or instantiated, as `X <-[M] Y` replaces it by the definition Y

use std::rc::Rc;
use tla_mc::ast::{Ast, Def, Module};
use tla_mc::lexer::{Tok, Token};
use tla_mc::parser::{self, CfgVal};

/// `X = [M]v`: the value v of module M's definition X
#[derive(Debug, Clone)]
pub struct ScopedValue {
    pub module: String,
    pub name: String,
    pub value: CfgVal,
}

/// A parsed cfg: tla-mc's, without the scoped values, which are kept apart
pub struct Cfg {
    pub base: parser::Cfg,
    pub scoped_values: Vec<ScopedValue>,
}

/// The cfg's section keywords, as tla-mc's `parse_cfg` reads them
const SECTIONS: &[&str] = &[
    "CONSTANT",
    "CONSTANTS",
    "INIT",
    "NEXT",
    "SPECIFICATION",
    "INVARIANT",
    "INVARIANTS",
    "PROPERTY",
    "PROPERTIES",
    "CONSTRAINT",
    "CONSTRAINTS",
    "ACTION_CONSTRAINT",
    "ACTION_CONSTRAINTS",
    "SYMMETRY",
    "VIEW",
    "CHECK_DEADLOCK",
    "ALIAS",
    "POSTCONDITION",
];

/// Parses the cfg text `src`
pub fn parse(src: &str) -> Result<Cfg, String> {
    let mut toks = tla_mc::lexer::lex(src)?;
    let scopes = take_scopes(&mut toks)?;
    let mut base = parser::parse_cfg(toks)?;
    let mut scoped_values = Vec::new();
    let mut constants = Vec::new();
    for (k, (name, value)) in std::mem::take(&mut base.constants).into_iter().enumerate() {
        match scopes.iter().find(|(i, _)| *i == k) {
            Some((_, module)) => scoped_values.push(ScopedValue {
                module: module.clone(),
                name,
                value,
            }),
            None => constants.push((name, value)),
        }
    }
    base.constants = constants;
    Ok(Cfg {
        base,
        scoped_values,
    })
}

/// Removes the `[M]` of each `X = [M]v` in a CONSTANT section from `toks`, returning the
/// position of its assignment among the section's `X = v` assignments, which `parse_cfg`
/// lists in that order, and M. It reads the cfg as `parse_cfg` does, so a section keyword
/// that a value or substitution holds, as in `Tag = {NEXT}`, starts no section
fn take_scopes(toks: &mut Vec<Token>) -> Result<Vec<(usize, String)>, String> {
    let ident = |t: Option<&Token>| match t.map(|t| &t.tok) {
        Some(Tok::Ident(s)) => Some(s.clone()),
        _ => None,
    };
    let op = |t: Option<&Token>, o: &str| matches!(t.map(|t| &t.tok), Some(Tok::Op(x)) if *x == o);
    let (mut out, mut k, mut constant) = (Vec::new(), 0, false);
    let mut i = 0;
    while i < toks.len() {
        let Some(s) = ident(toks.get(i)) else {
            i += 1;
            continue;
        };
        if SECTIONS.contains(&s.as_str()) {
            constant = s.starts_with("CONSTANT");
            // CHECK_DEADLOCK's TRUE or FALSE
            i += if s == "CHECK_DEADLOCK" { 2 } else { 1 };
            continue;
        }
        i += 1;
        if !constant {
            continue;
        }
        let scope = |i: usize| {
            (op(toks.get(i), "[") && op(toks.get(i + 2), "]"))
                .then(|| ident(toks.get(i + 1)))
                .flatten()
        };
        if op(toks.get(i), "<-") {
            i += 1;
            if scope(i).is_some() {
                i += 3;
            }
            i += 1;
        } else if op(toks.get(i), "=") {
            i += 1;
            if let Some(m) = scope(i) {
                out.push((k, m));
                toks.drain(i..i + 3);
            }
            k += 1;
            i = skip_value(toks, i)?;
        }
    }
    Ok(out)
}

/// The position after the cfg value at `i`, read as `parse_cfg`'s `cfg_val` reads it, except
/// that the members of a set or tuple must be separated by commas, as TLC requires and
/// `cfg_val` does not
fn skip_value(toks: &[Token], i: usize) -> Result<usize, String> {
    let is = |i: usize, o: &str| matches!(toks.get(i).map(|t| &t.tok), Some(Tok::Op(x)) if *x == o);
    Ok(match toks.get(i).map(|t| &t.tok) {
        Some(Tok::Op("-")) => i + 2,
        Some(Tok::Op(o @ ("{" | "<<"))) => {
            let close = if *o == "{" { "}" } else { ">>" };
            let mut i = i + 1;
            while i < toks.len() && !is(i, close) {
                i = skip_value(toks, i)?;
                if is(i, ",") {
                    i += 1;
                } else if !is(i, close) {
                    let at = toks.get(i).map_or(String::new(), |t| {
                        format!(" at line {} col {}", t.line, t.col)
                    });
                    return Err(format!("cfg: expected , or {close} in a value{at}"));
                }
            }
            i + 1
        }
        _ => i + 1,
    })
}

/// The name the definition X of module M reads its cfg value under; no TLA+ name holds a `[`
pub fn value_name(module: &str, name: &str) -> String {
    format!("[{module}]{name}")
}

/// Replaces the body of module `s.module`'s definition `s.name`, in every module that
/// extends or instantiates it, by a read of the constant `value_name(..)`. M must define the
/// name without parameters, as TLC requires
pub fn scope_value(modules: &mut [Module], s: &ScopedValue) -> Result<(), String> {
    let (m, x) = (&s.module, &s.name);
    let mut found = false;
    for md in modules.iter_mut() {
        for d in md.defs.iter_mut() {
            let ours = match md.origins.get(&d.name) {
                Some((om, on)) => om == m && on == x,
                None => md.name == *m && d.name == *x,
            };
            if !ours {
                continue;
            }
            // a definition of a parameterized instance `P/n!X` takes the n parameters first
            if d.params.len() != instance_params(&d.name) {
                return Err(format!(
                    "CONSTANT {x} = [{m}]: {} takes arguments, so it cannot be given a value",
                    d.name
                ));
            }
            found = true;
            *d = Rc::new(Def {
                name: d.name.clone(),
                params: d.params.clone(),
                op_arity: d.op_arity.clone(),
                body: Ast::Ident(value_name(m, x)),
            });
        }
    }
    if !found {
        let loaded = modules
            .iter()
            .any(|md| md.name == *m || md.origins.values().any(|(om, _)| om == m));
        let elsewhere = modules.iter().any(|md| {
            md.defs.iter().any(|d| match md.origins.get(&d.name) {
                Some((_, on)) => on == x,
                None => d.name == *x,
            })
        });
        // TLC also reaches a definition M takes from a module it extends or instantiates,
        // which the definitions' origins do not tell apart from that module's own
        return Err(if loaded && elsewhere {
            format!(
                "CONSTANT {x} = [{m}]: {m} does not define {x} itself; a value for a definition {m} takes from another module is not supported"
            )
        } else {
            format!("CONSTANT {x} = [{m}]: no loaded module {m} defines {x}")
        });
    }
    Ok(())
}

/// How many parameters the parameterized instances in the qualified name `n` add, as
/// `pinst` names them: `P/2!Q/1!X` takes 3
fn instance_params(n: &str) -> usize {
    let mut parts: Vec<&str> = n.split('!').collect();
    parts.pop();
    parts
        .iter()
        .filter_map(|p| p.rsplit_once('/')?.1.parse::<usize>().ok())
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_values_are_kept_apart_in_order() {
        let c = parse(
            "CONSTANTS\n  A = 1\n  B = [M]b\n  F <- G\n  C = [N]{1, 2}\n  D = {x}\nCONSTANT E = [M]2\n  T = {NEXT, <<-1, INIT>>}\n  N = NEXT\n  V = [M]3\nINIT Init\nNEXT Next\n",
        )
        .unwrap();
        let plain: Vec<String> = c
            .base
            .constants
            .iter()
            .map(|(n, v)| format!("{n}={v:?}"))
            .collect();
        assert_eq!(
            plain,
            vec![
                "A=Int(1)".to_string(),
                "D=Set([Model(\"x\")])".to_string(),
                "T=Set([Model(\"NEXT\"), Tuple([Int(-1), Model(\"INIT\")])])".to_string(),
                "N=Model(\"NEXT\")".to_string(),
            ]
        );
        let scoped: Vec<String> = c
            .scoped_values
            .iter()
            .map(|s| format!("{}.{}={:?}", s.module, s.name, s.value))
            .collect();
        assert_eq!(
            scoped,
            vec![
                "M.B=Model(\"b\")".to_string(),
                "N.C=Set([Int(1), Int(2)])".to_string(),
                "M.E=Int(2)".to_string(),
                "M.V=Int(3)".to_string(),
            ]
        );
        assert_eq!(c.base.substitutions, vec![("F".into(), "G".into())]);
        assert_eq!(c.base.init.as_deref(), Some("Init"));
        let err = parse("CONSTANT Val = [M]{1 2}\nINIT Init\n").err().unwrap();
        assert!(err.contains("expected , or }"), "{err}");
    }
}

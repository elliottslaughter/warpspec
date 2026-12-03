//! `warpspec_lir::opt` against the interpreter: every checked-in model (model/gen) gives the
//! same fingerprint, invariant code, successors, sink calls and panics, optimized or not, on
//! reachable states and on those states with random bits flipped; and a set of functions
//! written to hit each rewrite (a fold, a forwarded local, an identity, a constant branch,
//! dead code) gives the same results on every argument while the rewrite visibly happens

use std::collections::{HashSet, VecDeque};
use std::path::Path;

use warpspec_lir::interp::{self, Interp, Value};
use warpspec_lir::ir::{Block, Expr, ExprKind, Int, Module, Stmt};
use warpspec_lir::opt::{optimize, simplify};

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

fn models() -> Vec<(String, Module)> {
    let mut paths: Vec<_> = std::fs::read_dir(root().join("model/gen"))
        .expect("model/gen")
        .map(|e| e.expect("an entry").path())
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|p| {
            let name = p
                .file_stem()
                .expect("a name")
                .to_string_lossy()
                .into_owned();
            let src = std::fs::read_to_string(p).expect("read the model");
            let m = warpspec_lir::lower(&src).unwrap_or_else(|b| panic!("{name}: {b}"));
            (name, m)
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum Call {
    Generated,
    Overflow,
    Emit(Value),
}

#[derive(Default)]
struct Rec(Vec<Call>);

impl interp::Sink for Rec {
    fn generated(&mut self) {
        self.0.push(Call::Generated);
    }
    fn overflow(&mut self) {
        self.0.push(Call::Overflow);
    }
    fn emit(&mut self, s: Value) {
        self.0.push(Call::Emit(s));
    }

    fn pruned(&mut self, _: u32) {
        unreachable!("a model lowered without its pruned checks reports no pruned state")
    }
}

fn state(s: &[u64]) -> Value {
    Value::Array(
        s.iter()
            .map(|&w| Value::Int(Int::U64, i128::from(w)))
            .collect(),
    )
}

/// Everything a state gives under one module: each entry point's value or error, and the
/// sink calls of `successors` in order
type Outcome = Vec<(Result<Value, interp::Error>, Vec<Call>)>;

fn outcome(it: &Interp, s: &[u64]) -> Outcome {
    ["fingerprint", "invariants_hold", "successors"]
        .iter()
        .map(|f| {
            let mut rec = Rec::default();
            let sink = (*f == "successors").then_some(&mut rec as &mut dyn interp::Sink);
            let r = it.call(f, &mut [state(s)], sink);
            (r, rec.0)
        })
        .collect()
}

/// Up to `n` states reachable from Init, then each with a pseudo-random bit flipped
fn sample(m: &Module, it: &Interp, n: usize) -> Vec<Vec<u64>> {
    let w = m.meta.words as usize;
    let mut seen = HashSet::new();
    let mut queue: VecDeque<Vec<u64>> = m.meta.init.chunks(w).map(<[u64]>::to_vec).collect();
    let mut out = Vec::new();
    while let Some(s) = queue.pop_front() {
        if out.len() >= n {
            break;
        }
        if !seen.insert(s.clone()) {
            continue;
        }
        let mut rec = Rec::default();
        if it
            .call("successors", &mut [state(&s)], Some(&mut rec))
            .is_ok()
        {
            for c in rec.0 {
                if let Call::Emit(Value::Array(ws)) = c {
                    queue.push_back(
                        ws.iter()
                            .map(|v| v.bits().expect("a word") as u64)
                            .collect(),
                    );
                }
            }
        }
        out.push(s);
    }
    let mut x = 0x2545_f491_4f6c_dd1du64;
    let flipped: Vec<Vec<u64>> = out
        .iter()
        .map(|s| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let mut t = s.clone();
            let bit = x % (64 * w as u64);
            t[(bit / 64) as usize] ^= 1 << (bit % 64);
            t
        })
        .collect();
    out.extend(flipped);
    out
}

/// Expressions and statements in a block, at every depth
fn size(b: &Block) -> usize {
    fn expr(e: &Expr) -> usize {
        1 + match &e.kind {
            ExprKind::Unary(_, x)
            | ExprKind::Cast(x)
            | ExprKind::Field(x, _)
            | ExprKind::Fill(x) => expr(x),
            ExprKind::Binary(_, a, b) | ExprKind::Index(a, b) => expr(a) + expr(b),
            ExprKind::Select(c, a, b) => expr(c) + expr(a) + expr(b),
            ExprKind::Intrinsic(_, xs) | ExprKind::Array(xs) | ExprKind::Tuple(xs) => {
                xs.iter().map(expr).sum()
            }
            ExprKind::Block { body, .. } => size(body),
            _ => 0,
        }
    }
    b.stmts
        .iter()
        .map(|s| {
            1 + match s {
                Stmt::Let { init: e, .. } | Stmt::Expr(e) | Stmt::Assign { value: e, .. } => {
                    expr(e)
                }
                Stmt::If { cond, then, els } => {
                    expr(cond) + size(then) + els.as_ref().map_or(0, size)
                }
                Stmt::While { cond, body } => expr(cond) + size(body),
                Stmt::Loop { body } | Stmt::Labeled { body, .. } | Stmt::Block(body) => size(body),
                Stmt::Return(Some(e)) | Stmt::Exit { value: Some(e), .. } => expr(e),
                Stmt::Switch { scrutinee, arms } => {
                    expr(scrutinee) + arms.iter().map(|a| size(&a.body)).sum::<usize>()
                }
                _ => 0,
            }
        })
        .sum()
}

fn module_size(m: &Module) -> usize {
    m.funcs.iter().map(|f| size(&f.body)).sum()
}

#[test]
fn every_model_means_the_same_optimized() {
    let (mut failed, mut states, mut shrunk) = (Vec::new(), 0, 0);
    let all = models();
    assert!(all.len() >= 30, "{} models", all.len());
    for (name, m) in &all {
        let o = optimize(m);
        if module_size(&simplify(m)) < module_size(m) {
            shrunk += 1;
        }
        let (a, b) = (
            Interp::new(m).expect("an interpreter"),
            Interp::new(&o).expect("an interpreter of the optimized module"),
        );
        for s in sample(m, &a, 150) {
            states += 1;
            let (want, got) = (outcome(&a, &s), outcome(&b, &s));
            if want != got {
                failed.push(format!("{name} {s:x?}:\n  {want:?}\n  {got:?}"));
                break;
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert!(states > 8000, "{states} states");
    // the generated models are full of what simplify removes
    assert_eq!(shrunk, all.len(), "{shrunk} of {} models shrank", all.len());
}

/// A function per rewrite, each with what it must leave and the arguments it runs on
const CASES: &str = r#"
pub const W: usize = 1;
pub const CHECK_DEADLOCK: bool = false;
pub const INIT_GENERATED: u64 = 0;
pub const INV_EVAL_ERROR: u32 = 1 << 30;
pub const INV_OVERFLOW: u32 = 1 << 29;
pub type State = [u64; W];
pub trait Sink {
    fn generated(&mut self);
    fn emit(&mut self, s: &State);
    fn overflow(&mut self);
}
pub fn successors<S: Sink>(s: &State, sink: &mut S) -> u32 {
    0
}
pub fn invariants_hold(s: &State) -> u32 {
    0
}
pub fn fingerprint(s: &State) -> u64 {
    s[0]
}

const K: u32 = 7;
const ON: bool = true;
const MASK: u64 = u64::MAX;

fn helper(x: u32) -> u32 {
    if x > 3 { x / (x - 4) } else { x }
}

pub fn folds(x: u32) -> u32 {
    let a = K * 3 + 1;
    let b = a;
    let c = (b << 32) | 0;
    x + c - 0
}

pub fn identities(x: u64, y: i32) -> u64 {
    let m = x & MASK;
    let n = (m ^ 0) * 1;
    let k = n >> 64;
    k / 1 + ((y as i32) as u64)
}

pub fn branches(x: u32) -> u32 {
    let mut r = x;
    if ON {
        r = r + 1;
    } else {
        r = helper(r);
    }
    while !ON {
        r = 0;
    }
    if r == 0 && ON {
        return 9;
    }
    r
}

pub fn keeps_panics(x: u32) -> u32 {
    // the division can panic, so neither the product nor the unread local may go
    let unread = 10 / x;
    let zero = (100 / x) * 0;
    let shortcut = false && helper(x) == 0;
    let called = helper(x) == 0 || ON;
    zero + (shortcut as u32) + (called as u32)
}

pub fn dead(x: u32) -> u32 {
    let unused = x * 5 + 3;
    let mut w = x;
    w = w + 1;
    let t = [x, x + 1, x + 2];
    let i = t[2];
    return i;
    w
}

// stores nothing reads, at indices that fold to literals: those out of range must still
// panic, and only the one in range may go
pub fn dead_oob(x: u64) -> u64 {
    let mut a = [0u64; 1];
    a[((x & 0) + 1) as usize] = 42;
    7
}

pub fn dead_oob_outer(x: u64) -> u64 {
    let mut g = [[0u64; 2]; 1];
    g[((x & 0) + 1) as usize][0] = 1;
    7
}

pub fn dead_oob_inner(x: u64) -> u64 {
    let mut g = [[0u64; 2]; 1];
    g[0][((x & 0) + 2) as usize] = 1;
    7
}

pub fn dead_in_bounds(x: u64) -> u64 {
    let mut g = [[0u64; 2]; 1];
    g[0][((x & 0) + 1) as usize] = x;
    7
}

// reads at a literal index out of range panic only where Rust reaches them: no guard may
// compute one early, and no truth table may fold one away
pub fn guarded_oob(x: u64) -> u64 {
    let a = [0u64; 1];
    let c = x != 0 && a[((x & 0) + 1) as usize] == 0;
    if c { 1 } else { 0 }
}

pub fn tabled_oob(x: u64) -> u64 {
    let a = [0u64; 1];
    let c = (a[((x & 0) + 1) as usize] == 0) && false;
    if c { 1 } else { 0 }
}

pub fn negations(x: i16, b: bool) -> i16 {
    let n = -(-x);
    let m = !(!x);
    let c = (b == true) != false;
    if !(!c) { n } else { m }
}
"#;

#[test]
fn each_rewrite_keeps_the_meaning() {
    let m = warpspec_lir::lower(CASES).expect("the cases lower");
    let o = simplify(&m);
    let (a, b) = (Interp::new(&m).unwrap(), Interp::new(&o).unwrap());
    let size_of = |m: &Module, f: &str| size(&m.func(f).expect("a function").body);
    let ints = |i: Int| -> Vec<i128> {
        let (lo, hi) = (i.min(), i.max().expect("a bounded type"));
        [lo, lo + 1, -2, -1, 0, 1, 2, 3, 4, 5, 255, hi - 1, hi]
            .into_iter()
            .filter(|v| i.holds(*v))
            .collect()
    };
    let cases: [(&str, Vec<Vec<Value>>); 6] = [
        (
            "folds",
            ints(Int::U32)
                .into_iter()
                .map(|v| vec![Value::int(Int::U32, v)])
                .collect(),
        ),
        (
            "identities",
            ints(Int::U64)
                .into_iter()
                .flat_map(|x| ints(Int::I32).into_iter().map(move |y| (x, y)))
                .map(|(x, y)| vec![Value::int(Int::U64, x), Value::int(Int::I32, y)])
                .collect(),
        ),
        (
            "branches",
            ints(Int::U32)
                .into_iter()
                .map(|v| vec![Value::int(Int::U32, v)])
                .collect(),
        ),
        (
            "keeps_panics",
            ints(Int::U32)
                .into_iter()
                .map(|v| vec![Value::int(Int::U32, v)])
                .collect(),
        ),
        (
            "dead",
            ints(Int::U32)
                .into_iter()
                .map(|v| vec![Value::int(Int::U32, v)])
                .collect(),
        ),
        (
            "negations",
            ints(Int::I16)
                .into_iter()
                .flat_map(|x| [false, true].map(move |b| (x, b)))
                .map(|(x, b)| vec![Value::int(Int::I16, x), Value::Bool(b)])
                .collect(),
        ),
    ];
    for (f, rows) in cases {
        for row in rows {
            let want = a.call(f, &mut row.clone(), None);
            let got = b.call(f, &mut row.clone(), None);
            assert_eq!(want, got, "{f}({row:?})");
        }
        if f != "keeps_panics" {
            assert!(
                size_of(&o, f) < size_of(&m, f),
                "{f}: {} -> {}",
                size_of(&m, f),
                size_of(&o, f)
            );
        }
    }
    // the literals fold all the way: `folds` adds x to one constant
    let body = &o.func("folds").unwrap().body;
    assert_eq!(body.stmts.len(), 1, "{body:?}");
    // a division that may panic stays, with the product over it and its unread local, while
    // the short-circuited call goes
    let kept = format!("{:?}", o.func("keeps_panics").unwrap().body);
    assert_eq!(kept.matches("Div").count(), 2, "{kept}");
    assert_eq!(kept.matches("Mul").count(), 1, "{kept}");
    assert_eq!(kept.matches("helper").count(), 1, "{kept}");
    // nothing after the return, and no unread `let` of a value that cannot panic
    let dead = &o.func("dead").unwrap().body;
    assert!(
        matches!(dead.stmts.last(), Some(Stmt::Return(_))),
        "{dead:?}"
    );
    assert!(!format!("{dead:?}").contains("Mul"), "{dead:?}");
    // `helper` itself has nothing to fold
    assert_eq!(size_of(&o, "helper"), size_of(&m, "helper"));

    // a dead store out of its array's range panics before and after, at either level
    for f in ["dead_oob", "dead_oob_outer", "dead_oob_inner"] {
        for x in [0, 4, u64::MAX] {
            let arg = || vec![Value::int(Int::U64, i128::from(x))];
            for (it, which) in [(&a, "lowered"), (&b, "simplified")] {
                let r = it.call(f, &mut arg(), None);
                assert!(
                    matches!(r, Err(interp::Error::Panic(_))),
                    "{f}({x}) {which}: {r:?}"
                );
            }
        }
        let kept = format!("{:?}", o.func(f).unwrap().body);
        assert!(kept.contains("Assign"), "{f}: {kept}");
    }
    // and one in range goes, with its array
    let gone = format!("{:?}", o.func("dead_in_bounds").unwrap().body);
    assert!(!gone.contains("Assign") && !gone.contains("Fill"), "{gone}");
    assert_eq!(
        b.call("dead_in_bounds", &mut [Value::int(Int::U64, 4)], None),
        Ok(Value::int(Int::U64, 7))
    );

    // a read out of range panics where Rust reaches it, after the truth tables too
    let tabled = optimize(&m);
    let t = Interp::new(&tabled).unwrap();
    for f in ["guarded_oob", "tabled_oob"] {
        for x in [0, 4, u64::MAX] {
            let arg = || vec![Value::int(Int::U64, i128::from(x))];
            let want = a.call(f, &mut arg(), None);
            let panics = f == "tabled_oob" || x != 0;
            assert_eq!(
                matches!(want, Err(interp::Error::Panic(_))),
                panics,
                "{f}({x}): {want:?}"
            );
            assert_eq!(t.call(f, &mut arg(), None), want, "{f}({x}) optimized");
        }
    }
}

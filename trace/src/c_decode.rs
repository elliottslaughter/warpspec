//! A layout's decoder as C99: the model ABI's `decode_var` for a model library a C compiler
//! builds, which decodes a state exactly as [`Layout::decode_var`] does
//!
//! [`Layout::c_decoder`] writes `ws_decode_var` and the helpers it calls. It needs the model
//! ABI's declarations (host/include/model_abi.h: `ws_str`, `ws_value_visitor`, `WS_KIND_*`)
//! before it, and visits a value depth first as the runner's `ValueVisitor` reads it: a
//! compound value opens, a record names each field before its value, a function gives each
//! key before its value, and every compound value closes

use std::fmt::Write as _;

use crate::layout::{Dom, Field, KeyPart, Lay, Layout, Map, Pos, Ty};
use crate::value::Val;

/// The fixed helpers: a packed value of up to 128 bits as two words, and `bits` over it
const HELPERS: &str = r#"/* a packed value of up to 128 bits */
typedef struct {
    uint64_t lo, hi;
} ws_raw;

static inline ws_raw ws_raw_of(uint64_t lo, uint64_t hi) {
    ws_raw r;
    r.lo = lo;
    r.hi = hi;
    return r;
}

/* bits off..off + width of x, 0 for an empty field or one past the value */
static inline ws_raw ws_bits(ws_raw x, uint64_t off, uint64_t width) {
    ws_raw r = ws_raw_of(0, 0);
    if (width == 0 || off >= 128) {
        return r;
    }
    if (off >= 64) {
        r.lo = x.hi >> (off - 64);
    } else if (off > 0) {
        r.lo = (x.lo >> off) | (x.hi << (64 - off));
        r.hi = x.hi >> off;
    } else {
        r = x;
    }
    if (width < 64) {
        r.lo &= (((uint64_t)1) << width) - 1;
        r.hi = 0;
    } else if (width < 128) {
        r.hi &= (width == 64) ? 0 : ((((uint64_t)1) << (width - 64)) - 1);
    }
    return r;
}

/* x's bits in reverse order */
static inline uint64_t ws_decode_rev64(uint64_t x) {
    x = ((x >> 1) & 0x5555555555555555ULL) | ((x & 0x5555555555555555ULL) << 1);
    x = ((x >> 2) & 0x3333333333333333ULL) | ((x & 0x3333333333333333ULL) << 2);
    x = ((x >> 4) & 0x0f0f0f0f0f0f0f0fULL) | ((x & 0x0f0f0f0f0f0f0f0fULL) << 4);
    x = ((x >> 8) & 0x00ff00ff00ff00ffULL) | ((x & 0x00ff00ff00ff00ffULL) << 8);
    x = ((x >> 16) & 0x0000ffff0000ffffULL) | ((x & 0x0000ffff0000ffffULL) << 16);
    return (x >> 32) | (x << 32);
}

static inline int ws_bit(ws_raw x, uint64_t i) {
    return ws_bits(x, i, 1).lo != 0;
}

static inline ws_str ws_text(const char *p, size_t n) {
    ws_str s;
    s.ptr = p;
    s.len = n;
    return s;
}
"#;

impl Layout {
    /// C99 defining `static uint32_t ws_decode_var(const uint64_t *s, size_t var,
    /// const ws_value_visitor *v, void *user)`, which visits variable `var` of state `s` and
    /// returns 0, or 1 for a variable past the last
    pub fn c_decoder(&self) -> String {
        let mut e = Emitter {
            out: String::new(),
            next: 0,
            univs: &self.univs,
        };
        let mut out = String::from(HELPERS);
        for (u, members) in self.univs.iter().enumerate() {
            writeln!(
                out,
                "\nstatic inline void ws_univ_{u}(ws_raw i, const ws_value_visitor *v, void *user) {{"
            )
            .unwrap();
            out.push_str("    switch (i.hi != 0 ? (uint64_t)-1 : i.lo) {\n");
            for (k, m) in members.iter().enumerate() {
                writeln!(out, "    case {k}u: {{").unwrap();
                let mut body = Emitter {
                    out: String::new(),
                    next: 0,
                    univs: &self.univs,
                };
                body.val(m, 2);
                out.push_str(&body.out);
                out.push_str("        break;\n    }\n");
            }
            // a code past the universe is no value the encoding writes
            out.push_str("    default:\n        v->model_value(user, ws_text(\"?\", 1));\n");
            out.push_str("    }\n}\n");
        }
        out.push_str(
            "\nstatic uint32_t ws_decode_var(const uint64_t *s, size_t var, const ws_value_visitor *v, void *user) {\n    switch (var) {\n",
        );
        for (i, var) in self.vars.iter().enumerate() {
            writeln!(e.out, "    case {i}: {{").unwrap();
            e.lay(&var.lay, 2);
            e.out.push_str("        return 0;\n    }\n");
        }
        out.push_str(&e.out);
        out.push_str("    default:\n        return 1;\n    }\n}\n");
        out
    }
}

/// A C string literal of `s`'s bytes and its length: every byte outside plain ASCII
/// letters, digits and a few safe marks as a three-digit octal escape, which no later
/// character can extend and no trigraph can start
fn c_text(s: &str) -> String {
    let mut lit = String::from("\"");
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b" _-.,:;<>=+*/()[]{}|&^%$#@!~'".contains(&b) {
            lit.push(b as char);
        } else {
            write!(lit, "\\{b:03o}").unwrap();
        }
    }
    lit.push('"');
    format!("ws_text({lit}, {})", s.len())
}

/// The `ws_raw` of `p`'s bits of word `p.word` of the state
fn leaf(p: &Pos) -> String {
    format!(
        "ws_bits(ws_raw_of(s[{}], 0), {}, {})",
        p.word, p.off, p.width
    )
}

struct Emitter<'a> {
    out: String,
    /// The next fresh variable's number
    next: u32,
    univs: &'a [Vec<Val>],
}

impl Emitter<'_> {
    fn line(&mut self, ind: usize, s: &str) {
        for _ in 0..ind {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn fresh(&mut self, stem: &str) -> String {
        self.next += 1;
        format!("{stem}{}", self.next)
    }

    /// Visits the constant `v`
    fn val(&mut self, v: &Val, ind: usize) {
        match v {
            Val::Int(i) => {
                let lit = if *i == i64::MIN {
                    "(-9223372036854775807LL - 1)".to_string()
                } else {
                    format!("{i}LL")
                };
                self.line(ind, &format!("v->int_(user, (int64_t){lit});"));
            }
            Val::Bool(b) => self.line(ind, &format!("v->boolean(user, {b});")),
            Val::Str(s) => self.line(ind, &format!("v->string(user, {});", c_text(s))),
            Val::Model(s) => self.line(ind, &format!("v->model_value(user, {});", c_text(s))),
            Val::Set(xs) | Val::Seq(xs) => {
                let kind = if matches!(v, Val::Set(_)) {
                    "SET"
                } else {
                    "SEQ"
                };
                self.line(ind, &format!("v->open(user, WS_KIND_{kind});"));
                xs.iter().for_each(|x| self.val(x, ind));
                self.line(ind, "v->close(user);");
            }
            Val::Rec(fs) => {
                self.line(ind, "v->open(user, WS_KIND_REC);");
                for (n, x) in fs {
                    self.line(ind, &format!("v->field(user, {});", c_text(n)));
                    self.val(x, ind);
                }
                self.line(ind, "v->close(user);");
            }
            Val::Fun(ps) => {
                self.line(ind, "v->open(user, WS_KIND_FUN);");
                for (k, x) in ps {
                    self.val(k, ind);
                    self.val(x, ind);
                }
                self.line(ind, "v->close(user);");
            }
        }
    }

    /// Opens a function-like value as `m` prints, visiting each member with `member`, whose
    /// second argument is the member's index
    fn map<T>(&mut self, m: &Map<T>, ind: usize, mut member: impl FnMut(&mut Self, &T, usize)) {
        match m {
            Map::Seq(xs) => {
                self.line(ind, "v->open(user, WS_KIND_SEQ);");
                for (k, x) in xs.iter().enumerate() {
                    member(self, x, k);
                }
            }
            Map::Rec(xs) => {
                self.line(ind, "v->open(user, WS_KIND_REC);");
                for (k, (n, x)) in xs.iter().enumerate() {
                    self.line(ind, &format!("v->field(user, {});", c_text(n)));
                    member(self, x, k);
                }
            }
            Map::Fun(xs) => {
                self.line(ind, "v->open(user, WS_KIND_FUN);");
                for (k, (key, x)) in xs.iter().enumerate() {
                    self.val(key, ind);
                    member(self, x, k);
                }
            }
        }
        self.line(ind, "v->close(user);");
    }

    /// Visits the value of type `ty` packed in the `ws_raw` expression `raw`
    fn ty(&mut self, ty: &Ty, raw: &str, ind: usize) {
        match ty {
            // the generated decoder adds in i64, which wraps
            Ty::Int { lo } => self.line(
                ind,
                &format!(
                    "v->int_(user, (int64_t)(({raw}).lo + (uint64_t){}ULL));",
                    *lo as u64
                ),
            ),
            Ty::Bool => self.line(
                ind,
                &format!("{{ ws_raw b = {raw}; v->boolean(user, b.lo != 0 || b.hi != 0); }}"),
            ),
            Ty::Enum { univ } => self.line(ind, &format!("ws_univ_{univ}({raw}, v, user);")),
            Ty::Set { univ, len } => {
                let (r, i) = (self.fresh("r"), self.fresh("i"));
                self.line(ind, "{");
                self.line(ind + 1, &format!("ws_raw {r} = {raw};"));
                self.line(ind + 1, "v->open(user, WS_KIND_SET);");
                self.line(
                    ind + 1,
                    &format!(
                        "for (uint64_t {i} = 0; {i} < {len}u; {i}++) if (ws_bit({r}, {i})) ws_univ_{univ}(ws_raw_of({i}, 0), v, user);"
                    ),
                );
                self.line(ind + 1, "v->close(user);");
                self.line(ind, "}");
            }
            Ty::Seq {
                elem,
                cap,
                len_bits,
                elem_bits,
            } => {
                let (r, n, i) = (self.fresh("r"), self.fresh("n"), self.fresh("i"));
                self.line(ind, "{");
                self.line(ind + 1, &format!("ws_raw {r} = {raw};"));
                self.line(
                    ind + 1,
                    &format!("ws_raw {n}r = ws_bits({r}, 0, {len_bits});"),
                );
                self.line(
                    ind + 1,
                    &format!(
                        "uint64_t {n} = ({n}r.hi != 0 || {n}r.lo > {cap}ULL) ? {cap}ULL : {n}r.lo;"
                    ),
                );
                self.line(ind + 1, "v->open(user, WS_KIND_SEQ);");
                self.line(
                    ind + 1,
                    &format!("for (uint64_t {i} = 0; {i} < {n}; {i}++) {{"),
                );
                // the offset fits in 64 bits, and one past the value reads as 0
                let at = format!("(uint64_t){elem_bits}u * {i} + {len_bits}u");
                self.ty(elem, &format!("ws_bits({r}, {at}, {elem_bits})"), ind + 2);
                self.line(ind + 1, "}");
                self.line(ind + 1, "v->close(user);");
                self.line(ind, "}");
            }
            Ty::Var { tag_bits, fields } => {
                let (r, k) = (self.fresh("r"), self.fresh("k"));
                self.line(ind, "{");
                self.line(ind + 1, &format!("ws_raw {r} = {raw};"));
                self.line(
                    ind + 1,
                    &format!("ws_raw {k} = ws_bits({r}, 0, {tag_bits});"),
                );
                self.line(ind + 1, "v->open(user, WS_KIND_REC);");
                let mut off = *tag_bits;
                for f in fields {
                    let shapes: Vec<String> = f
                        .shapes
                        .iter()
                        .map(|s| format!("{k}.lo == {s}ULL"))
                        .collect();
                    let cond = if shapes.is_empty() {
                        "0".to_string()
                    } else {
                        format!("{k}.hi == 0 && ({})", shapes.join(" || "))
                    };
                    self.line(ind + 1, &format!("if ({cond}) {{"));
                    self.line(ind + 2, &format!("v->field(user, {});", c_text(&f.name)));
                    self.ty(&f.ty, &format!("ws_bits({r}, {off}, {})", f.bits), ind + 2);
                    self.line(ind + 1, "}");
                    off = off.saturating_add(f.bits);
                }
                self.line(ind + 1, "v->close(user);");
                self.line(ind, "}");
            }
            Ty::Map(m) => {
                let r = self.fresh("r");
                self.line(ind, "{");
                self.line(ind + 1, &format!("ws_raw {r} = {raw};"));
                let offs = offsets(m);
                self.map(m, ind + 1, |e, f: &Field, k| {
                    e.ty(
                        &f.ty,
                        &format!("ws_bits({r}, {}, {})", offs[k], f.bits),
                        ind + 1,
                    )
                });
                self.line(ind, "}");
            }
            Ty::Dom(d) => {
                let r = self.fresh("r");
                let n = self.univs[d.univ].len() as u64;
                let bits = d.val.bits;
                self.line(ind, "{");
                self.line(ind + 1, &format!("ws_raw {r} = {raw};"));
                let has: Vec<String> = (0..n).map(|i| format!("ws_bit({r}, {i}u)")).collect();
                // the offset fits in 64 bits, and one past the value reads as 0
                let vals: Vec<String> = (0..n)
                    .map(|i| format!("ws_bits({r}, {}u, {bits})", n + u64::from(bits) * i))
                    .collect();
                self.dom(d.univ, &d.names, &has, &vals, &d.val.ty, ind + 1);
                self.line(ind, "}");
            }
        }
    }

    /// Opens a function whose domain varies, as `Layout::dom` decodes it: `has[i]` and
    /// `vals[i]` are C expressions for whether key `i` of universe `univ` is in the domain
    /// and the `ws_raw` of its value of type `ty`
    fn dom(
        &mut self,
        univ: usize,
        names: &[bool],
        has: &[String],
        vals: &[String],
        ty: &Ty,
        ind: usize,
    ) {
        let keys = self.univs[univ].clone();
        let mut pre = Vec::new();
        while let Some(i) = keys
            .iter()
            .position(|k| *k == Val::Int(pre.len() as i64 + 1))
        {
            pre.push(i);
        }
        let (n, q) = (self.fresh("n"), self.fresh("q"));
        let count: Vec<String> = has.iter().map(|h| format!("({h} ? 1u : 0u)")).collect();
        let count = if count.is_empty() {
            "0u".to_string()
        } else {
            count.join(" + ")
        };
        self.line(ind, &format!("uint64_t {n} = {count};"));
        let mut seq = vec![format!("{n} <= {}u", pre.len())];
        seq.extend(
            pre.iter()
                .enumerate()
                .map(|(j, &i)| format!("({n} <= {j}u || {})", has[i])),
        );
        self.line(ind, &format!("int {q} = {};", seq.join(" && ")));
        self.line(ind, &format!("if ({q}) {{"));
        self.line(ind + 1, "v->open(user, WS_KIND_SEQ);");
        for &i in &pre {
            self.line(ind + 1, &format!("if ({}) {{", has[i]));
            self.ty(ty, &vals[i], ind + 2);
            self.line(ind + 1, "}");
        }
        self.line(ind + 1, "v->close(user);");
        self.line(ind, "} else {");
        // a record when every key in the domain is a name
        let odd: Vec<&str> = (0..keys.len())
            .filter(|&i| !names[i])
            .map(|i| has[i].as_str())
            .collect();
        let named: Vec<usize> = (0..keys.len()).filter(|&i| names[i]).collect();
        let all: Vec<usize> = (0..keys.len()).collect();
        let parts = DomParts {
            keys: &keys,
            has,
            vals,
            ty,
        };
        if odd.is_empty() {
            self.pairs(&parts, true, &named, ind + 1);
        } else if named.is_empty() {
            self.pairs(&parts, false, &all, ind + 1);
        } else {
            self.line(ind + 1, &format!("if (!({})) {{", odd.join(" || ")));
            self.pairs(&parts, true, &named, ind + 2);
            self.line(ind + 1, "} else {");
            self.pairs(&parts, false, &all, ind + 2);
            self.line(ind + 1, "}");
        }
        self.line(ind, "}");
    }

    /// Visits a function whose domain varies, over the keys at indices `ix`, as a record
    /// (`rec`) or as `k :> v` pairs
    fn pairs(&mut self, d: &DomParts, rec: bool, ix: &[usize], ind: usize) {
        let DomParts {
            keys,
            has,
            vals,
            ty,
        } = d;
        let kind = if rec { "REC" } else { "FUN" };
        self.line(ind, &format!("v->open(user, WS_KIND_{kind});"));
        for &i in ix {
            let k = &keys[i];
            self.line(ind, &format!("if ({}) {{", has[i]));
            match (rec, k) {
                (true, Val::Str(name)) => {
                    self.line(ind + 1, &format!("v->field(user, {});", c_text(name)))
                }
                (true, other) => self.line(
                    ind + 1,
                    &format!("v->field(user, {});", c_text(&other.to_string())),
                ),
                (false, k) => self.val(k, ind + 1),
            }
            self.ty(ty, &vals[i], ind + 1);
            self.line(ind, "}");
        }
        self.line(ind, "v->close(user);");
    }

    /// Visits the value laid out as `lay` in the state `s`
    fn lay(&mut self, lay: &Lay, ind: usize) {
        match lay {
            Lay::Leaf { at, ty } => self.ty(ty, &leaf(at), ind),
            Lay::Wide { lo, hi, ty } => {
                let raw = format!("ws_raw_of(s[{}], {}.lo)", lo.word, leaf(hi));
                self.ty(ty, &raw, ind)
            }
            Lay::Set { univ, chunks } => {
                self.line(ind, "v->open(user, WS_KIND_SET);");
                for (c, p) in chunks.iter().enumerate() {
                    let (b, i) = (self.fresh("b"), self.fresh("i"));
                    self.line(ind, "{");
                    self.line(ind + 1, &format!("ws_raw {b} = {};", leaf(p)));
                    self.line(
                        ind + 1,
                        &format!(
                            "for (uint64_t {i} = 0; {i} < {}u; {i}++) if (ws_bit({b}, {i})) ws_univ_{univ}(ws_raw_of({}ULL + {i}, 0), v, user);",
                            p.width,
                            64 * c as u64
                        ),
                    );
                    self.line(ind, "}");
                }
                self.line(ind, "v->close(user);");
            }
            Lay::Sparse {
                count,
                slots,
                key,
                ty,
            } => {
                self.line(ind, "v->open(user, WS_KIND_SET);");
                // C99 has no empty array, and a set with no slots has no member
                if !slots.is_empty() {
                    self.sparse(count, slots, key, ty, ind);
                }
                self.line(ind, "v->close(user);");
            }
            Lay::Map(m) => self.map(m, ind, |e, x: &Lay, _| e.lay(x, ind)),
            Lay::Dom { dom, chunks, vals } => {
                let Dom { univ, names, val } = dom;
                let n = self.univs[*univ].len();
                let has: Vec<String> = (0..n)
                    .map(|i| format!("ws_bit({}, {}u)", leaf(&chunks[i / 64]), i % 64))
                    .collect();
                let vals: Vec<String> = vals.iter().map(leaf).collect();
                self.line(ind, "{");
                self.dom(*univ, names, &has, &vals, val, ind + 1);
                self.line(ind, "}");
            }
        }
    }

    /// Visits the members of a sparse set: the first `count` slots, each key mapped back to
    /// the member's packed bits as `Layout::member_bits` maps it
    fn sparse(&mut self, count: &Pos, slots: &[Pos], key: &[KeyPart], ty: &Ty, ind: usize) {
        let (n, w, o, b, i, k, m) = (
            self.fresh("n"),
            self.fresh("w"),
            self.fresh("o"),
            self.fresh("b"),
            self.fresh("i"),
            self.fresh("k"),
            self.fresh("m"),
        );
        let list = |f: &dyn Fn(&Pos) -> String| slots.iter().map(f).collect::<Vec<_>>().join(", ");
        let len = slots.len();
        self.line(ind, "{");
        self.line(ind + 1, &format!("uint64_t {n} = {}.lo;", leaf(count)));
        self.line(
            ind + 1,
            &format!(
                "static const uint64_t {w}[{len}] = {{{}}}, {o}[{len}] = {{{}}}, {b}[{len}] = {{{}}};",
                list(&|p| format!("{}u", p.word)),
                list(&|p| format!("{}u", p.off)),
                list(&|p| format!("{}u", p.width)),
            ),
        );
        self.line(
            ind + 1,
            &format!("for (uint64_t {i} = 0; {i} < {len}u && {i} < {n}; {i}++) {{"),
        );
        self.line(
            ind + 2,
            &format!("uint64_t {k} = ws_bits(ws_raw_of(s[{w}[{i}]], 0), {o}[{i}], {b}[{i}]).lo;"),
        );
        self.line(ind + 2, &format!("uint64_t {m} = 0;"));
        // an empty part adds no bits, and its offset may be 64, past any shift
        for p in key.iter().filter(|p| p.width > 0) {
            let part = format!("ws_bits(ws_raw_of({k}, 0), {}, {}).lo", p.key_off, p.width);
            let part = if p.set {
                let mask = u64::MAX >> (64 - p.width);
                format!(
                    "(ws_decode_rev64(~{part} & {mask:#x}ULL) >> {})",
                    64 - p.width
                )
            } else {
                part
            };
            self.line(ind + 2, &format!("{m} |= {part} << {};", p.off));
        }
        self.ty(ty, &format!("ws_raw_of({m}, 0)"), ind + 2);
        self.line(ind + 1, "}");
        self.line(ind, "}");
    }
}

/// A function whose domain varies, as C expressions: per key of its universe, whether the key
/// is in its domain and the `ws_raw` of its value of type `ty`
struct DomParts<'b> {
    keys: &'b [Val],
    has: &'b [String],
    vals: &'b [String],
    ty: &'b Ty,
}

/// Each member's bit offset in a packed record or function, as `Layout::ty` walks them
fn offsets(m: &Map<Field>) -> Vec<u32> {
    let fields: Vec<&Field> = match m {
        Map::Seq(xs) => xs.iter().collect(),
        Map::Rec(xs) => xs.iter().map(|(_, f)| f).collect(),
        Map::Fun(xs) => xs.iter().map(|(_, f)| f).collect(),
    };
    let mut off = 0u32;
    fields
        .iter()
        .map(|f| {
            let at = off;
            off = off.saturating_add(f.bits);
            at
        })
        .collect()
}

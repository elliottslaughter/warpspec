//! `Layout::c_decoder` built by the system C compiler (`$CC`, else `cc`) with the sanitizers,
//! against `Layout::decode_var` on random states of a layout that uses every kind of value
//! and placement: the same visitor calls, value for value

#![cfg(unix)]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Command;

use warpspec_trace::Val;
use warpspec_trace::layout::{Dom, Field, KeyPart, Lay, Layout, Map, Pos, Ty, Var, VarField};

fn pos(word: usize, off: u32, width: u32) -> Pos {
    Pos { word, off, width }
}

/// A layout of 5 words over four universes, with every `Ty` and `Lay` variant
fn layout() -> Layout {
    let procs = vec![
        Val::Model("p1".into()),
        Val::Str("a \"quoted\"\\ name\n??=".into()),
        Val::Int(i64::MIN),
        Val::Rec(vec![
            ("x".into(), Val::Int(-3)),
            (
                "y".into(),
                Val::Set(vec![Val::Bool(true), Val::Bool(false)]),
            ),
        ]),
        Val::Fun(vec![(Val::Int(1), Val::Seq(vec![Val::Model("m".into())]))]),
    ];
    let small = vec![Val::Int(7), Val::Str("ünïcode".into())];
    let vars = vec![
        Var {
            name: "i".into(),
            lay: Lay::Leaf {
                at: pos(0, 0, 7),
                ty: Ty::Int { lo: -40 },
            },
        },
        Var {
            name: "b".into(),
            lay: Lay::Leaf {
                at: pos(0, 7, 1),
                ty: Ty::Bool,
            },
        },
        Var {
            name: "e".into(),
            lay: Lay::Leaf {
                at: pos(0, 8, 3),
                ty: Ty::Enum { univ: 0 },
            },
        },
        Var {
            name: "s".into(),
            lay: Lay::Leaf {
                at: pos(0, 11, 5),
                ty: Ty::Set { univ: 0, len: 5 },
            },
        },
        Var {
            name: "q".into(),
            lay: Lay::Leaf {
                at: pos(0, 16, 14),
                ty: Ty::Seq {
                    elem: Box::new(Ty::Enum { univ: 1 }),
                    cap: 5,
                    len_bits: 4,
                    elem_bits: 2,
                },
            },
        },
        Var {
            name: "m".into(),
            lay: Lay::Leaf {
                at: pos(0, 30, 6),
                ty: Ty::Var {
                    tag_bits: 2,
                    fields: vec![
                        VarField {
                            name: "a".into(),
                            shapes: vec![0, 1, 3],
                            bits: 2,
                            ty: Ty::Int { lo: 0 },
                        },
                        VarField {
                            name: "b".into(),
                            shapes: vec![1],
                            bits: 1,
                            ty: Ty::Bool,
                        },
                        VarField {
                            name: "c".into(),
                            shapes: vec![],
                            bits: 1,
                            ty: Ty::Bool,
                        },
                    ],
                },
            },
        },
        Var {
            name: "r".into(),
            lay: Lay::Leaf {
                at: pos(0, 36, 12),
                ty: Ty::Map(Map::Rec(vec![
                    (
                        "u".into(),
                        Field {
                            bits: 4,
                            ty: Ty::Int { lo: 9 },
                        },
                    ),
                    (
                        "v".into(),
                        Field {
                            bits: 8,
                            ty: Ty::Map(Map::Fun(vec![
                                (
                                    Val::Model("k".into()),
                                    Field {
                                        bits: 3,
                                        ty: Ty::Set { univ: 1, len: 2 },
                                    },
                                ),
                                (
                                    Val::Int(-1),
                                    Field {
                                        bits: 5,
                                        ty: Ty::Map(Map::Seq(vec![
                                            Field {
                                                bits: 2,
                                                ty: Ty::Int { lo: 0 },
                                            },
                                            Field {
                                                bits: 3,
                                                ty: Ty::Enum { univ: 0 },
                                            },
                                        ])),
                                    },
                                ),
                            ])),
                        },
                    ),
                ])),
            },
        },
        // a sequence straddling two words, with a length past its cap possible
        Var {
            name: "w".into(),
            lay: Lay::Wide {
                lo: pos(1, 0, 64),
                hi: pos(2, 0, 40),
                ty: Ty::Seq {
                    elem: Box::new(Ty::Int { lo: i64::MAX }),
                    cap: 12,
                    len_bits: 4,
                    elem_bits: 8,
                },
            },
        },
        // sparse sets whose count may pass their slots, with every kind of key part: a plain
        // one, a complemented reversed bitset, an empty one at the word's end and one a whole
        // word wide
        Var {
            name: "sp".into(),
            lay: Lay::Sparse {
                count: pos(0, 48, 3),
                slots: (0..5).map(|k| pos(k % 4, 7 + 9 * k as u32, 9)).collect(),
                key: vec![
                    KeyPart {
                        key_off: 0,
                        off: 5,
                        width: 4,
                        set: false,
                    },
                    KeyPart {
                        key_off: 4,
                        off: 0,
                        width: 5,
                        set: true,
                    },
                    KeyPart {
                        key_off: 64,
                        off: 64,
                        width: 0,
                        set: true,
                    },
                ],
                ty: Ty::Map(Map::Rec(vec![
                    (
                        "a".into(),
                        Field {
                            bits: 5,
                            ty: Ty::Set { univ: 0, len: 5 },
                        },
                    ),
                    (
                        "n".into(),
                        Field {
                            bits: 4,
                            ty: Ty::Int { lo: -2 },
                        },
                    ),
                ])),
            },
        },
        Var {
            name: "spw".into(),
            lay: Lay::Sparse {
                count: pos(0, 51, 2),
                slots: vec![pos(1, 0, 64), pos(2, 0, 64)],
                key: vec![KeyPart {
                    key_off: 0,
                    off: 0,
                    width: 64,
                    set: true,
                }],
                ty: Ty::Int { lo: 5 },
            },
        },
        Var {
            name: "spe".into(),
            lay: Lay::Sparse {
                count: pos(0, 53, 2),
                slots: vec![],
                key: vec![],
                ty: Ty::Bool,
            },
        },
        Var {
            name: "big".into(),
            lay: Lay::Set {
                univ: 0,
                chunks: vec![pos(2, 40, 24), pos(3, 0, 3)],
            },
        },
        Var {
            name: "f".into(),
            lay: Lay::Map(Map::Fun(vec![
                (
                    Val::Str("x".into()),
                    Lay::Leaf {
                        at: pos(3, 3, 64 - 3),
                        ty: Ty::Int { lo: 0 },
                    },
                ),
                (
                    Val::Bool(true),
                    Lay::Map(Map::Seq(vec![Lay::Leaf {
                        at: pos(3, 10, 2),
                        ty: Ty::Enum { univ: 1 },
                    }])),
                ),
            ])),
        },
        // maps whose domains vary: keys 1 and 2 decode as a sequence when they are the domain
        Var {
            name: "dm".into(),
            lay: Lay::Leaf {
                at: pos(4, 0, 9),
                ty: Ty::Dom(Dom {
                    univ: 2,
                    names: vec![false; 3],
                    val: Box::new(Field {
                        bits: 2,
                        ty: Ty::Int { lo: 0 },
                    }),
                }),
            },
        },
        Var {
            name: "dr".into(),
            lay: Lay::Dom {
                dom: Dom {
                    univ: 3,
                    names: vec![true; 2],
                    val: Ty::Bool,
                },
                chunks: vec![pos(4, 9, 2)],
                vals: vec![pos(4, 11, 1), pos(4, 12, 1)],
            },
        },
        Var {
            name: "dl".into(),
            lay: Lay::Dom {
                dom: Dom {
                    univ: 2,
                    names: vec![false; 3],
                    val: Ty::Enum { univ: 1 },
                },
                chunks: vec![pos(4, 13, 3)],
                vals: vec![pos(4, 16, 1), pos(4, 17, 1), pos(4, 18, 1)],
            },
        },
        // a record only where the domain holds names alone
        Var {
            name: "dx".into(),
            lay: Lay::Dom {
                dom: Dom {
                    univ: 4,
                    names: vec![false, true],
                    val: Ty::Bool,
                },
                chunks: vec![pos(4, 19, 2)],
                vals: vec![pos(4, 21, 1), pos(4, 22, 1)],
            },
        },
    ];
    let keys = vec![Val::Int(2), Val::Model("z".into()), Val::Int(1)];
    let names = vec![Val::Str("a".into()), Val::Str("b".into())];
    let mixed = vec![Val::Int(0), Val::Str("a".into())];
    Layout::new(
        5,
        vars,
        vec!["A".into()],
        vec![procs, small, keys, names, mixed],
    )
    .expect("a valid layout")
}

/// The visitor calls for `v`, one per line, strings as hex
fn calls(v: &Val, out: &mut String) {
    let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    match v {
        Val::Int(i) => writeln!(out, "I {i}").unwrap(),
        Val::Bool(b) => writeln!(out, "B {}", u8::from(*b)).unwrap(),
        Val::Str(s) => writeln!(out, "S {}", hex(s)).unwrap(),
        Val::Model(s) => writeln!(out, "M {}", hex(s)).unwrap(),
        Val::Set(xs) | Val::Seq(xs) => {
            writeln!(out, "O {}", if matches!(v, Val::Set(_)) { 0 } else { 1 }).unwrap();
            xs.iter().for_each(|x| calls(x, out));
            out.push_str("C\n");
        }
        Val::Rec(fs) => {
            out.push_str("O 2\n");
            for (n, x) in fs {
                writeln!(out, "F {}", hex(n)).unwrap();
                calls(x, out);
            }
            out.push_str("C\n");
        }
        Val::Fun(ps) => {
            out.push_str("O 3\n");
            for (k, x) in ps {
                calls(k, out);
                calls(x, out);
            }
            out.push_str("C\n");
        }
    }
}

const DRIVER: &str = r#"
#include <stdio.h>
#include <inttypes.h>

static void hex(ws_str s) {
    for (size_t i = 0; i < s.len; i++) printf("%02x", (unsigned char)s.ptr[i]);
    printf("\n");
}
static void v_int(void *u, int64_t v) { (void)u; printf("I %" PRId64 "\n", v); }
static void v_bool(void *u, bool v) { (void)u; printf("B %d\n", v ? 1 : 0); }
static void v_str(void *u, ws_str s) { (void)u; printf("S "); hex(s); }
static void v_model(void *u, ws_str s) { (void)u; printf("M "); hex(s); }
static void v_open(void *u, uint32_t k) { (void)u; printf("O %u\n", (unsigned)k); }
static void v_field(void *u, ws_str s) { (void)u; printf("F "); hex(s); }
static void v_close(void *u) { (void)u; printf("C\n"); }

int main(void) {
    ws_value_visitor v = { v_int, v_bool, v_str, v_model, v_open, v_field, v_close };
    uint64_t s[5];
    while (scanf("%" SCNx64 " %" SCNx64 " %" SCNx64 " %" SCNx64 " %" SCNx64, &s[0], &s[1], &s[2], &s[3], &s[4]) == 5) {
        for (size_t var = 0;; var++) {
            if (ws_decode_var(s, var, &v, NULL) != 0) break;
        }
        printf("=\n");
    }
    return 0;
}
"#;

#[test]
fn c_decoder_matches_the_layout() {
    let l = layout();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("c_decoder");
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("decode.c");
    std::fs::write(
        &src,
        format!("#include \"model_abi.h\"\n{}\n{DRIVER}", l.c_decoder()),
    )
    .unwrap();
    let exe = dir.join("decode");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let res = Command::new(&cc)
        .args(["-std=c99", "-Wall", "-Wextra", "-Werror", "-O1", "-g"])
        .args([
            "-fsanitize=undefined,address",
            "-fno-sanitize-recover=all",
            "-I",
        ])
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../host/include"))
        .arg(&src)
        .arg("-o")
        .arg(&exe)
        .output()
        .unwrap_or_else(|e| panic!("run {cc}: {e}"));
    assert!(
        res.status.success(),
        "{cc}: {}",
        String::from_utf8_lossy(&res.stderr)
    );

    // splitmix64, so the states are the same on every run
    let mut x = 0x0123_4567_89ab_cdefu64;
    let mut next = || {
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    };
    let mut states: Vec<[u64; 5]> = vec![[0; 5], [u64::MAX; 5]];
    states.extend((0..3000).map(|_| [next(), next(), next(), next(), next()]));
    let mut input = String::new();
    let mut want = String::new();
    for s in &states {
        writeln!(
            input,
            "{:x} {:x} {:x} {:x} {:x}",
            s[0], s[1], s[2], s[3], s[4]
        )
        .unwrap();
        let mut i = 0;
        while let Some(v) = l.decode_var(s, i) {
            calls(&v, &mut want);
            i += 1;
        }
        assert_eq!(i, 17, "every variable decodes");
        want.push_str("=\n");
    }
    // a file rather than a pipe, which would fill while the decoder's stdout waits
    let states_file = dir.join("states.txt");
    std::fs::write(&states_file, &input).unwrap();
    let out = Command::new(&exe)
        .stdin(std::fs::File::open(&states_file).unwrap())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let got = String::from_utf8(out.stdout).unwrap();
    for (k, (g, w)) in got.split("=\n").zip(want.split("=\n")).enumerate() {
        assert_eq!(g, w, "state {k}: {:x?}", states.get(k));
    }
    assert_eq!(got.len(), want.len());
}

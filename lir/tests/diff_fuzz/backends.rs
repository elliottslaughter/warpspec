//! The five backends a batch of cases runs on: rustc (the ground truth), the reference
//! interpreter, and the MSL, CUDA C++ and C the emitter writes, built for the host with UBSan
//! and ASan. Each gives every (case, row) result as the value's bits in a u128, a signed
//! value sign-extended

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use warpspec_lir::interp::{Interp, Value};
use warpspec_lir::ir::{Int, Module, Ty};
use warpspec_lir::{Dialect, emit};

use crate::case::{Case, PRELUDE, Ret, rust_name};

/// Each (case, row)'s result bits, or why there are none
pub type Results = BTreeMap<(usize, usize), Result<u128, String>>;

/// The device text every backend builds: the prelude and each case
pub fn device_source(cases: &[Case]) -> String {
    let mut s = String::from(PRELUDE);
    for c in cases {
        s.push('\n');
        s.push_str(&c.src);
        s.push('\n');
    }
    s
}

fn hi_lo(v: i128) -> (u64, u64) {
    let u = v as u128;
    ((u >> 64) as u64, u as u64)
}

/// The batch's scratch directory under the test target dir, emptied first
pub fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch dir");
    dir
}

/// Parses a driver's output, `case row bits` per line
fn parse(out: &str) -> Result<Results, String> {
    let mut r = Results::new();
    for line in out.lines() {
        let mut it = line.split_whitespace();
        let (Some(c), Some(k), Some(b)) = (it.next(), it.next(), it.next()) else {
            return Err(format!("a driver line {line:?}"));
        };
        let c = c.parse().map_err(|_| format!("a driver line {line:?}"))?;
        let k = k.parse().map_err(|_| format!("a driver line {line:?}"))?;
        let b = u128::from_str_radix(b, 16).map_err(|_| format!("a driver line {line:?}"))?;
        r.insert((c, k), Ok(b));
    }
    Ok(r)
}

fn run(exe: &Path, what: &str) -> Result<String, String> {
    let out = Command::new(exe)
        .env("UBSAN_OPTIONS", "print_stacktrace=1:halt_on_error=1")
        .env("ASAN_OPTIONS", "detect_leaks=0")
        .output()
        .map_err(|e| format!("run the {what} build: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let head: String = err.lines().take(40).collect::<Vec<_>>().join("\n");
        return Err(format!("the {what} build failed ({}):\n{head}", out.status));
    }
    String::from_utf8(out.stdout).map_err(|e| e.to_string())
}

/// rustc's results: the device text and a driver, built with `-C opt-level=2` and no
/// overflow checks, Rust's release semantics
pub fn rustc(cases: &[Case], dir: &Path) -> Result<Results, String> {
    let mut d = String::from(
        "\n#[cfg(not(target_arch = \"nvptx64\"))]\nmod host {\n    use super::*;\n    use std::hint::black_box;\n    use std::io::Write;\n\n    fn arg(hi: u64, lo: u64) -> u128 {\n        black_box(((hi as u128) << 64) | lo as u128)\n    }\n\n    pub fn run() {\n        let mut out = std::io::BufWriter::new(std::io::stdout().lock());\n",
    );
    for (ci, c) in cases.iter().enumerate() {
        let n = c.params.len();
        let rows: Vec<String> = c
            .rows
            .iter()
            .map(|r| {
                let words: Vec<String> = r
                    .iter()
                    .flat_map(|&v| {
                        let (h, l) = hi_lo(v);
                        [format!("{h:#x}"), format!("{l:#x}")]
                    })
                    .collect();
                format!("[{}]", words.join(", "))
            })
            .collect();
        let args: Vec<String> = c
            .params
            .iter()
            .enumerate()
            .map(|(j, p)| format!("arg(r[{}], r[{}]) as {}", 2 * j, 2 * j + 1, rust_name(*p)))
            .collect();
        let bits = match c.ret {
            Ret::Int(i) if i.signed() => "v as i128 as u128",
            _ => "v as u128",
        };
        writeln!(
            d,
            "        {{\n            let rows: &[[u64; {w}]] = &[{rows}];\n            for (k, r) in rows.iter().enumerate() {{\n                let v = {name}({args});\n                writeln!(out, \"{ci} {{k}} {{:032x}}\", {bits}).unwrap();\n            }}\n        }}",
            w = 2 * n,
            rows = rows.join(", "),
            name = c.name,
            args = args.join(", "),
        )
        .unwrap();
    }
    d.push_str(
        "    }\n}\n\n#[cfg(not(target_arch = \"nvptx64\"))]\nfn main() {\n    host::run();\n}\n",
    );
    let src = dir.join("cases.rs");
    std::fs::write(&src, device_source(cases) + &d).unwrap();
    let exe = dir.join("cases-rustc");
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let out = Command::new(&rustc)
        .args([
            "--edition",
            "2024",
            "-C",
            "opt-level=2",
            "-C",
            "debug-assertions=off",
            "-C",
            "overflow-checks=off",
            "-C",
            "codegen-units=16",
            "-A",
            "warnings",
            "-o",
        ])
        .arg(&exe)
        .arg(&src)
        .output()
        .map_err(|e| format!("run {rustc}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "rustc refused the cases:\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    parse(&run(&exe, "rustc")?)
}

/// The interpreter's results
pub fn interp(m: &Module, cases: &[Case]) -> Results {
    let it = Interp::new(m).expect("the module's constants evaluate");
    let mut r = Results::new();
    for (ci, c) in cases.iter().enumerate() {
        for (k, row) in c.rows.iter().enumerate() {
            let mut args: Vec<Value> = row
                .iter()
                .zip(&c.params)
                .map(|(&v, &p)| Value::int(p, v))
                .collect();
            let v = it
                .call(&c.name, &mut args, None)
                .map_err(|e| e.to_string())
                .and_then(|v| v.bits().ok_or_else(|| format!("an aggregate result {v:?}")));
            r.insert((ci, k), v);
        }
    }
    r
}

/// The type a dialect spells `i` with
fn c_int(d: Dialect, i: Int) -> &'static str {
    match (d, i) {
        (Dialect::Msl, Int::I8) => "char",
        (Dialect::Msl, Int::I16) => "short",
        (Dialect::Msl, Int::I32) => "int",
        (Dialect::Msl, Int::I64) => "long",
        (Dialect::Msl, Int::U8) => "uchar",
        (Dialect::Msl, Int::U16) => "ushort",
        (Dialect::Msl, Int::U32) => "uint",
        (Dialect::Msl, Int::U64) => "ulong",
        (_, Int::I8) => "ws_i8",
        (_, Int::I16) => "ws_i16",
        (_, Int::I32) => "ws_i32",
        (_, Int::I64) => "ws_i64",
        (_, Int::I128) => "ws_i128",
        (_, Int::U8) => "ws_u8",
        (_, Int::U16) => "ws_u16",
        (_, Int::U32) => "ws_u32",
        (_, Int::U64) => "ws_u64",
        (_, Int::U128) => "ws_u128",
    }
}

fn host_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The text before a dialect's emitted code in a host build: the MSL shim and prelude, the
/// host CUDA prelude, or nothing for C, whose text carries its own prelude
pub fn c_head(d: Dialect, words: u64) -> String {
    match d {
        Dialect::Msl => {
            let prelude: String = std::fs::read_to_string(root().join("metal/msl/prelude.metal"))
                .expect("the MSL prelude")
                .lines()
                .filter(|l| {
                    !l.starts_with("#include <metal_stdlib>") && !l.starts_with("using namespace")
                })
                .map(|l| format!("{l}\n"))
                .collect();
            format!(
                "#include <cstdio>\n#include \"{}\"\n#define WS_W {words}\n{prelude}\n",
                host_dir().join("msl_shim.h").display()
            )
        }
        Dialect::Cuda => format!(
            "#include <cstdio>\n#define WS_W {words}\n#include \"{}\"\n",
            host_dir().join("cuda_prelude.h").display()
        ),
        Dialect::C => String::new(),
    }
}

/// The host C compiler: `CC`, else cc
pub fn cc() -> String {
    std::env::var("CC").unwrap_or_else(|_| "cc".into())
}

/// Builds the C translation unit `tu` as C99 with UBSan and ASan, every finding fatal, and
/// runs it
pub fn sanitized_c(tu: &str, dir: &Path, name: &str) -> Result<String, String> {
    let (src, exe) = (dir.join(format!("{name}.c")), dir.join(name));
    std::fs::write(&src, tu).unwrap();
    let cc = cc();
    let out = Command::new(&cc)
        .args([
            "-std=c99",
            "-O1",
            "-g",
            "-w",
            "-fsanitize=undefined,address",
            "-fno-sanitize-recover=all",
            "-fno-omit-frame-pointer",
            "-o",
        ])
        .arg(&exe)
        .arg(&src)
        .output()
        .map_err(|e| format!("run {cc} (set CC to a C99 compiler): {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let head: String = err.lines().take(60).collect::<Vec<_>>().join("\n");
        return Err(format!("{cc} refused {}:\n{head}", src.display()));
    }
    run(&exe, name)
}

/// The argument rows of a case as a C initializer, two u64 halves per argument
fn c_rows(c: &Case, suffix: &str) -> String {
    let rows: Vec<String> = c
        .rows
        .iter()
        .map(|r| {
            let words: Vec<String> = r
                .iter()
                .flat_map(|&v| {
                    let (h, l) = hi_lo(v);
                    [format!("{h:#x}{suffix}"), format!("{l:#x}{suffix}")]
                })
                .collect();
            format!(
                "{{{}}}",
                if words.is_empty() {
                    "0".into()
                } else {
                    words.join(", ")
                }
            )
        })
        .collect();
    rows.join(", ")
}

/// C's results: the emitted module and a C driver, built and run under the sanitizers
fn c_dialect(m: &Module, cases: &[Case], dir: &Path) -> Result<Results, String> {
    let code = emit(m, Dialect::C).map_err(|e| format!("C: emit: {e}"))?;
    let mut drv = String::from(
        "\n#include <stdio.h>\nstatic ws_u128 ws_arg(uint64_t hi, uint64_t lo) {\n    return ((ws_u128)hi << 64) | lo;\n}\n\nstatic void ws_put(unsigned c, unsigned k, ws_u128 b) {\n    printf(\"%u %u %016llx%016llx\\n\", c, k, (unsigned long long)(b >> 64), (unsigned long long)b);\n}\n\nint main(void) {\n",
    );
    for (ci, c) in cases.iter().enumerate() {
        let args: Vec<String> = c
            .params
            .iter()
            .enumerate()
            .map(|(j, p)| {
                format!(
                    "({})ws_arg(r[{}], r[{}])",
                    c_int(Dialect::C, *p),
                    2 * j,
                    2 * j + 1
                )
            })
            .collect();
        let call = format!("m_{}({})", c.name, args.join(", "));
        // a signed result's bits sign-extended, as rustc's driver prints them
        let bits = match c.ret {
            Ret::Int(i) if i.signed() => format!("(ws_u128)(ws_i128){call}"),
            _ => format!("(ws_u128){call}"),
        };
        writeln!(
            drv,
            "    {{\n        static const uint64_t rows[][{w}] = {{{rows}}};\n        unsigned k;\n        for (k = 0; k < sizeof rows / sizeof rows[0]; k++) {{\n            const uint64_t *r = rows[k];\n            (void)r;\n            ws_put({ci}u, k, {bits});\n        }}\n    }}",
            w = 2 * c.params.len().max(1),
            rows = c_rows(c, "ull"),
        )
        .unwrap();
    }
    drv.push_str("    return 0;\n}\n");
    parse(&sanitized_c(&format!("{code}\n{drv}"), dir, "cases-c")?)
}

/// The host C++ compiler: `CXX`, else clang++, else c++
pub fn cxx() -> String {
    if let Ok(c) = std::env::var("CXX") {
        return c;
    }
    let has = |c: &str| Command::new(c).arg("--version").output().is_ok();
    if has("clang++") {
        "clang++".into()
    } else {
        "c++".into()
    }
}

/// Builds the translation unit `tu` with UBSan and ASan, every finding fatal, and runs it
pub fn sanitized(tu: &str, dir: &Path, name: &str) -> Result<String, String> {
    let (src, exe) = (dir.join(format!("{name}.cpp")), dir.join(name));
    std::fs::write(&src, tu).unwrap();
    let cxx = cxx();
    // MSL's char is signed, which AArch64 Linux's C++ char is not
    let out = Command::new(&cxx)
        .args([
            "-std=c++17",
            "-O1",
            "-w",
            "-fsigned-char",
            "-fsanitize=undefined,address",
            "-fno-sanitize-recover=all",
            "-fno-omit-frame-pointer",
            "-o",
        ])
        .arg(&exe)
        .arg(&src)
        .output()
        .map_err(|e| format!("run {cxx} (set CXX to a C++17 compiler): {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let head: String = err.lines().take(60).collect::<Vec<_>>().join("\n");
        return Err(format!("{cxx} refused {}:\n{head}", src.display()));
    }
    run(&exe, name)
}

/// A dialect's results: the emitted module and a driver, built and run under the sanitizers
pub fn c_family(d: Dialect, m: &Module, cases: &[Case], dir: &Path) -> Result<Results, String> {
    if d == Dialect::C {
        return c_dialect(m, cases, dir);
    }
    let code = emit(m, d).map_err(|e| format!("{d:?}: emit: {e}"))?;
    let mut drv = String::from(
        "\nstatic unsigned __int128 ws_arg(unsigned long long hi, unsigned long long lo) {\n    return ((unsigned __int128)hi << 64) | lo;\n}\n\ntemplate <typename T> static void ws_put(unsigned c, unsigned k, T v) {\n    unsigned __int128 b = (T)-1 < (T)0 ? (unsigned __int128)(__int128)v : (unsigned __int128)v;\n    printf(\"%u %u %016llx%016llx\\n\", c, k, (unsigned long long)(b >> 64), (unsigned long long)b);\n}\n\nint main() {\n",
    );
    for (ci, c) in cases.iter().enumerate() {
        let n = c.params.len().max(1);
        let rows: Vec<String> = c
            .rows
            .iter()
            .map(|r| {
                let words: Vec<String> = r
                    .iter()
                    .flat_map(|&v| {
                        let (h, l) = hi_lo(v);
                        [format!("{h:#x}ull"), format!("{l:#x}ull")]
                    })
                    .collect();
                format!(
                    "{{{}}}",
                    if words.is_empty() {
                        "0".into()
                    } else {
                        words.join(", ")
                    }
                )
            })
            .collect();
        let args: Vec<String> = c
            .params
            .iter()
            .enumerate()
            .map(|(j, p)| format!("({})ws_arg(r[{}], r[{}])", c_int(d, *p), 2 * j, 2 * j + 1))
            .collect();
        writeln!(
            drv,
            "    {{\n        static const unsigned long long rows[][{w}] = {{{rows}}};\n        for (unsigned k = 0; k < sizeof rows / sizeof rows[0]; k++) {{\n            const unsigned long long* r = rows[k];\n            (void)r;\n            ws_put({ci}u, k, m_{name}({args}));\n        }}\n    }}",
            w = 2 * n,
            rows = rows.join(", "),
            name = c.name,
            args = args.join(", "),
        )
        .unwrap();
    }
    drv.push_str("    return 0;\n}\n");
    let tu = format!("{}{code}\n{drv}", c_head(d, m.meta.words));
    let name = match d {
        Dialect::Msl => "cases-msl",
        Dialect::Cuda => "cases-cuda",
        Dialect::C => unreachable!("C has its own driver"),
    };
    parse(&sanitized(&tu, dir, name)?)
}

/// Whether a type needs 128-bit integers, which MSL lacks
pub fn wide(t: &Ty) -> bool {
    match t {
        Ty::Int(i) => i.bits() == 128,
        Ty::Array(e, _) => wide(e),
        Ty::Tuple(ts) => ts.iter().any(wide),
        Ty::Bool | Ty::Unit => false,
    }
}

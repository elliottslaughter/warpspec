//! A store nothing reads, at an index out of its array's range, panics in Rust, so the
//! compiled code must trap on it after the optimizer has folded the index to a literal. A trap
//! ends the process, so the test runs the call in a child process of this test binary

use std::process::Command;

use warpspec_cranelift::compile_functions;

const SRC: &str = r#"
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

pub fn dead_oob(x: u64) -> u64 {
    let mut a = [0u64; 1];
    a[((x & 0) + 1) as usize] = 42;
    7
}

pub fn dead_in_bounds(x: u64) -> u64 {
    let mut g = [[0u64; 2]; 1];
    g[0][((x & 0) + 1) as usize] = x;
    7
}
"#;

/// The child's side: calls `name` with 4 and prints what it returns
const CALL: &str = "WARPSPEC_CRANELIFT_TRAP_CALL";

fn call(name: &str) -> u64 {
    let m = warpspec_lir::lower(SRC).expect("lowers");
    let jit = compile_functions(&m, &[name]).unwrap_or_else(|e| panic!("{e}"));
    let ptr = jit.ptr(name).expect("compiled");
    // SAFETY: the function takes one u64 and returns one, the signature it was compiled with,
    // and `jit` outlives the call
    let f = unsafe { std::mem::transmute::<*const u8, extern "C" fn(u64) -> u64>(ptr) };
    f(4)
}

#[test]
fn a_dead_store_out_of_range_traps() {
    if let Ok(name) = std::env::var(CALL) {
        println!("returned {}", call(&name));
        return;
    }
    assert_eq!(call("dead_in_bounds"), 7);
    let out = Command::new(std::env::current_exe().expect("this test binary"))
        .args(["--exact", "a_dead_store_out_of_range_traps", "--nocapture"])
        .env(CALL, "dead_oob")
        .output()
        .expect("run the child");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !out.status.success() && !stdout.contains("returned"),
        "{:?}: {stdout}",
        out.status
    );
}

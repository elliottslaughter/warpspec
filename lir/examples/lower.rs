//! Lowers generated models to a C-family dialect: `lower msl|cuda OUT_DIR MODEL.rs...` writes
//! OUT_DIR/MODEL.metal or OUT_DIR/MODEL.cu with its metadata in OUT_DIR/MODEL.json, or
//! OUT_DIR/MODEL.err with the reason it refused

use std::path::Path;

use warpspec_lir::Dialect;
use warpspec_lir::ir::Meta;

/// The metadata as JSON, the keys gen/src/emit_msl.rs writes
fn meta_json(m: &Meta) -> String {
    let list = |v: Vec<String>| v.join(",");
    format!(
        "{{\"words\":{},\"init\":[{}],\"init_generated\":{},\"check_deadlock\":{},\"invariant_names\":[{}],\"inv_eval_error\":{},\"inv_overflow\":{},\"live\":{},\"symmetry\":{}}}",
        m.words,
        list(m.init.iter().map(u64::to_string).collect()),
        m.init_generated,
        m.check_deadlock,
        // Rust's escaping of a plain name is JSON's
        list(m.invariant_names.iter().map(|n| format!("{n:?}")).collect()),
        m.inv_eval_error,
        m.inv_overflow,
        m.live,
        m.symmetry,
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dialect, out, models @ ..] = args.as_slice() else {
        eprintln!("usage: lower msl|cuda OUT_DIR MODEL.rs...");
        std::process::exit(2);
    };
    let (d, ext) = match dialect.as_str() {
        "msl" => (Dialect::Msl, "metal"),
        "cuda" => (Dialect::Cuda, "cu"),
        other => {
            eprintln!("unknown dialect {other}");
            std::process::exit(2);
        }
    };
    let out = Path::new(out);
    std::fs::create_dir_all(out).expect("create the output directory");
    let (mut ok, mut refused) = (0, 0);
    for m in models {
        let path = Path::new(m);
        let stem = path.file_stem().expect("a model file").to_string_lossy();
        let src = std::fs::read_to_string(path).expect("read the model");
        let lowered = warpspec_lir::lower(&src)
            .and_then(|module| Ok((warpspec_lir::emit(&module, d)?, meta_json(&module.meta))));
        match lowered {
            Ok((code, meta)) => {
                std::fs::write(out.join(format!("{stem}.{ext}")), code).expect("write");
                std::fs::write(out.join(format!("{stem}.json")), meta).expect("write");
                ok += 1;
            }
            Err(e) => {
                std::fs::write(out.join(format!("{stem}.err")), e.to_string()).expect("write");
                refused += 1;
            }
        }
    }
    eprintln!("{ok} lowered, {refused} refused");
}

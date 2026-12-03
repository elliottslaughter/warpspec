# tla-mc 0.2.2, vendored

`src/`, `modules/Bags.tla` and `LICENSE` are tla-mc 0.2.2 as published on crates.io
(https://github.com/ddalton/tla-mc, tag `v0.2.2`, commit `00c2ef6`), without its binary
(`src/main.rs`), tests and docs. `Cargo.toml` keeps the published library's metadata and
dependencies. The workspace's `[patch.crates-io]` builds `tla-gpu-gen` against this copy.

One patch, so `tla-gpu-gen` builds for Windows (`x86_64-pc-windows-msvc`):

- `src/store.rs` reads and writes its spill files with Unix's `FileExt::read_exact_at` and
  `write_all_at`, which Windows lacks. A `windows_file_ext` module at the end of the file
  provides both from Windows' `seek_read` and `seek_write`, looping over short reads and
  writes, and is imported where the Unix trait is.

Drop this copy once a tla-mc release builds on Windows and `gen/` moves to it.

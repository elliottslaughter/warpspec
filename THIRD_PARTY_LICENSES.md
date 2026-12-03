# Third-party licenses

This repository is licensed under Apache-2.0 (see `LICENSE`). It also contains, or links against, the third-party material below, which keeps its own license.

## Included in this repository

### tlaplus/Examples specifications (MIT)

Files under `specs/` were copied from [tlaplus/Examples](https://github.com/tlaplus/Examples) at commit `ca16805`. The `results/examples-*.tsv` files are derived from that repository's `manifest.json` files.

- Unmodified copies: `specs/ewd998/{EWD998,AsyncTerminationDetection}.tla`, `specs/ewd998-tlamc/AsyncTerminationDetection.tla`, `specs/lamport_mutex/{LamportMutex.tla,MCLamportMutex.tla,MCLamportMutex.cfg}`, `specs/paxos_commit/{PaxosCommit.tla,PaxosCommit.cfg,TCommit.tla}`, `specs/kvs/{KeyValueStore.tla,MCKVS.tla,MCKVSSafety{Small,Medium,Large}.cfg}`, and everything under `specs/sym/`.
- Modified: `specs/ewd998-tlamc/EWD998.tla` (its `Sum` is rewritten as a recursive fold).
- The other configs and modules in `specs/` (`*_safety.cfg`, `MC_c*.cfg`, `MC_n4_c*.cfg`, `MC_EWD998_big*`, `MC_EWD998_p5_N4.cfg`, `PaxosCommit_{a4,rm3}.cfg`, `MCKVSSafetyMediumNoSym.cfg`) and `specs/regress/` are original to this repository.

```
MIT License

Copyright (c) 2016: The TLA+ project and other contributors:
https://github.com/tlaplus/Examples/graphs/contributors

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

### TLA+ modules built into the generator (MIT, BSD-2-Clause)

The generator compiles these module sources into its binary (`gen/src/bundled.rs`), so specs that extend them need no `--lib`. Their licenses and copyright notices are in [`gen/modules/NOTICE.md`](gen/modules/NOTICE.md) [`gen/modules/CommunityModules/LICENSE`](gen/modules/CommunityModules/LICENSE) and [`gen/modules/tlapm/LICENSE`](gen/modules/tlapm/LICENSE).

- `gen/modules/Bags.tla` is the standard module from the [TLA+ tools](https://github.com/tlaplus/tlaplus), with `EXTENDS TLC` added, as vendored by tla-mc 0.2.2.
- `gen/modules/tla2tools/{TLCExt,Randomization}.tla` are unmodified copies of the standard modules in `tla2tools.jar` v1.8.0 (rev `40a7882`) from the TLA+ tools.
- `gen/modules/CommunityModules/*.tla` are unmodified copies of the non-theorem modules of [CommunityModules](https://github.com/tlaplus/CommunityModules), and of its theorem modules `SequencesExtTheorems` and `FunctionTheorems`, at commit `cbf7a66`, MIT licensed, Copyright (c) 2019 TLA+.
- `gen/modules/tlapm/*.tla` are unmodified copies of the proof modules `TLAPS`, `NaturalsInduction`, `WellFoundedInduction`, `FiniteSetTheorems` and `SequenceTheorems` from the `library/` directory of [tlapm](https://github.com/tlaplus/tlapm) at commit `8759f9c`, BSD-2-Clause licensed, Copyright (c) 2008 INRIA and Microsoft Corporation, Copyright (c) 2023 Linux Foundation.

### The SANY port and its standard modules (MIT)

`syntax/` ports SANY's grammar and operator tables from the [TLA+ tools](https://github.com/tlaplus/tlaplus) (rev `40a7882`) to Rust, and `syntax/stdlib/*.tla` are unmodified copies of the standard modules in `tla2tools.jar` v1.8.0 (rev `40a7882`). The license and copyright notices are in [`syntax/NOTICE.md`](syntax/NOTICE.md).

### Committed PTX (Apache-2.0)

`kernels/ptx/tla_gpu.sm_120.ptx` is compiler output built from `kernels/` together with the `cuda-device` crate of [NVIDIA/cuda-rust](https://github.com/NVIDIA/cuda-rust) at `8d82548`, which is licensed under Apache-2.0.

## Dependencies fetched at build time (not included)

- [NVIDIA/cuda-rust](https://github.com/NVIDIA/cuda-rust) (Apache-2.0), a git dependency of `kernels/`.
- Other crates.io dependencies, such as `clap`, `color-eyre`, `serde_json` and `cudarc`, are under permissive licenses (MIT, Apache-2.0, ISC, Unlicense, Zlib, 0BSD and Unicode-3.0, most of them dual MIT/Apache-2.0). Run `cargo metadata` in a crate directory to list them.

## Tools used only for oracle runs (not included)

The scripts that produce reference counts expect these in the gitignored `tools/` and `third_party/` directories: `tla2tools.jar` v1.8.0 from [tlaplus/tlaplus](https://github.com/tlaplus/tlaplus) (MIT), [CommunityModules](https://github.com/tlaplus/CommunityModules) (MIT), and the [tlapm](https://github.com/tlaplus/tlapm) `library/` modules.

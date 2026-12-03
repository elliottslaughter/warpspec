# Differential fuzzing with FuzzTLA

[FuzzTLA](https://github.com/tlaplus/model-checker-hardening) generates random TLA+ modules and checks each one with several model checkers, then flags the modules on which they disagree. warpspec plugs into it as FuzzTLA's *generic checker*, a third checker beside TLC and Apalache. Every generated module is checked by all three, and `cargo xtask fuzz report` compares warpspec's answer with TLC's.

FuzzTLA, Maven, and the JDK it builds with are dev-time oracles. `cargo xtask fuzz setup` downloads them into `~/.cache/tla-gpu/fuzztla`, and nothing warpspec ships uses them.

## Running a campaign

```sh
# once: Temurin JDK 25, Maven 3.9.11 (both checked against their published digests) and
# FuzzTLA at the pinned commit, built with `mvn -DskipTests package`
cargo xtask fuzz setup

# the warpspec binaries the adapter runs
CARGO_TARGET_DIR=~/.cache/tla-gpu/target-fuzz cargo build --release -p warpspec -p tla-gpu-gen

# a pbt corpus that runs TLC, Apalache and warpspec on every entry
cargo xtask fuzz init --corpus ~/.cache/tla-gpu/fuzz-corpora/c1 --max-entries 6000 --seed 1

# hours of CPU time: submit it with `homebased task run` rather than running it in a shell
cargo xtask fuzz run --corpus ~/.cache/tla-gpu/fuzz-corpora/c1 --max-cpus 6

# classify every entry and write results/fuzz/c1/
cargo xtask fuzz report --corpus ~/.cache/tla-gpu/fuzz-corpora/c1

# rerun TLC and warpspec on the candidates TLC rejected a FALSE invariant or property on
cargo xtask fuzz recheck --corpus ~/.cache/tla-gpu/fuzz-corpora/c1

# the module and cfg warpspec checked for one entry, to reproduce or reduce it
cargo xtask fuzz extract --corpus ~/.cache/tla-gpu/fuzz-corpora/c1 6a93c60e ~/.cache/tla-gpu/repro
```

`fuzz init` passes FuzzTLA a `[generic]` table whose executable is the xtask binary itself, running `cargo xtask fuzz adapter`. FuzzTLA copies that binary into the corpus's `tools/`, and `init` copies warpspec and `tla-gpu-gen` into `<corpus>-bin/`, so rebuilding the checkout during a run cannot change the checker. Beyond FuzzTLA's defaults, `init` sets:

- `checkers = ["tlc", "apalache", "generic"]`.
- `apalache = false` in the generic table, because warpspec reads neither the `Apalache` nor the `Variants` module. FuzzTLA then generates no folds or variants for any checker.
- `label` in `[generator] ignore`, unless `--labels` is passed. Labels with parameters (`l(p) :: e`), which FuzzTLA generates inside quantifiers and actions, were 10 of the 17 refusals in a 20-entry trial run, when warpspec's generator still parsed with `tla-mc`. It now parses them as SANY does, so `--labels` puts them back in the comparison.
- A warpspec limit per check (`--warpspec-timeout`, default 240 s) below FuzzTLA's own limit for the generic stage, and a memory scope of 8 GB per invocation, because each check builds a runner with rustc.
- `--archive <corpus>-warpspec-checked` for the adapter (see below).

## The adapter

FuzzTLA writes each module and its TLC cfg (`SPECIFICATION Spec`, `INVARIANT Inv`, and `PROPERTY Prop` when its generator made a property) into a fresh directory and runs:

```sh
xtask fuzz adapter --warpspec <bin> --cache-dir <dir> --timeout 240 --archive <dir> FuzzInput.cfg FuzzInput.tla
```

The adapter replaces any `CHECK_DEADLOCK` line with `CHECK_DEADLOCK FALSE`, because FuzzTLA runs TLC with `-deadlock`. It then runs `warpspec check --cpu --threads 1 --json --no-trace --no-cache --slots 2^24`, with `WARPSPEC_GEN` set to the `tla-gpu-gen` next to `--warpspec` (a bare name is looked up on `PATH` first, as a shell would, skipping files this user may not execute) so the generator is the one built with it, whatever the environment names, and turns the JSON report into what FuzzTLA reads from a TLC-compatible tool. It trusts the report only when warpspec exits with the code the report names:

| warpspec result | Adapter exit status | FuzzTLA verdict |
|---|---:|---|
| `ok` | 0, plus TLC's `N states generated, M distinct states found, 0 states left on queue.` line | `pass`, with M compared against TLC's distinct states |
| false assumption | 10 | `counterexample` |
| deadlock | 11 | `counterexample` |
| invariant or `[]P` property violated | 12 | `counterexample` |
| temporal, initial-state or action property violated | 13 | `counterexample` |
| an invariant whose evaluation failed | 76 | `fail` (spec_eval) |
| a spec SANY rejects, or a cfg TLC rejects (`error.kind` `spec` or `config`) | 150 or 151 | `fail` |
| `encoding_overflow`: a successor value outside the state encoding, or an action whose evaluation failed; or a generation stop on an initial value outside the encoding (`initial value N does not fit …`) | 5 | `crash`: never compared |
| refused: generation error, full table | 1 | `crash`: never compared |
| generator crash: a generation stop whose message is a Rust panic, or none (`no error message`, as after a signal) | 3 | `crash`: never compared, reported as a `fault` |
| warpspec fault: build failure, runner crash, unreadable output, or an exit status other than the one its report names (such as a signal after a complete report) | 3 | `crash`: never compared |
| ran past the adapter's limit | 4 | `crash`: never compared |

warpspec raises `encoding_overflow` both for a successor value outside its state encoding and for an action whose evaluation failed, and it does not tell the two apart. So an encoding stop is never passed on as a TLC failure, which FuzzTLA would compare with TLC's evaluation errors. `fuzz report` sorts it out from the tag line. An initial value outside the encoding is the same stop in the first state: Init produced the value, so the range or shape warpspec inferred is wrong, and filing it as a refusal would hide a wrong encoding (such as a range tightened from an invariant that Init already violates). `fuzz report` also reads an older adapter's `refused unsupported: initial value … does not fit …` tag this way.

FuzzTLA treats an exit status outside TLC's table as a crash and leaves that entry out of every comparison, so a refusal can never count as agreement. The adapter's first output line is a tag such as `warpspec-fuzz: refused unsupported: <message>` or `warpspec-fuzz: encoding: <message>`. FuzzTLA saves that line in the entry's `.stacktrace` file, and `fuzz report` reads it back.

FuzzTLA keeps no copy of the cfg it wrote, and whether it names `PROPERTY Prop` follows its generator's state, which the module does not show (a module can name `Prop == TRUE` as its property). One module text can therefore be checked under two cfgs. With `--archive`, the adapter keeps each check under a digest of the module's text and then of the cfg's, together with the verdict FuzzTLA records for it (`verdict`). Both digests take the text as checked, layout included, since indentation decides which conjunction list a TLA+ line belongs to and a line break ends a cfg comment. Only the module's `EXTENDS` line is left out, because `fuzztla print` names more modules there than the file FuzzTLA checks. `fuzz extract` and `fuzz report` copy an entry's module and cfg from there. If several cfgs were checked with the module, they take the one whose recorded verdict matches the entry's warpspec verdict. When that still leaves several, the extract fails rather than guess, and `summary.json` lists the entry with an `extract_error`.

## Classes

`fuzz report` merges every copy of an entry across the corpus's directories and compares warpspec's record with TLC's:

| Class | Meaning |
|---|---|
| `agree` | Same verdict as TLC, on the evidence both records hold (`agree_by_basis` in `summary.json`). There are four bases. `states`: both passed with the same number of distinct states. `code`: both exited with the same counterexample code. `failure_class`: both failed in the same class, either rejecting the spec (codes 150 and 151) or failing an evaluation (codes 75 to 77); the codes within a class may differ, as TLC and warpspec number errors differently. `category`: the verdict alone; FuzzTLA keeps no exit code for a counterexample, so a safety violation (12) and a liveness violation (13) are not told apart there. A pass without TLC's distinct-state count is `tlc_inconclusive`, and one without warpspec's is a `fault` |
| `refused/unsupported`, `refused/capacity` | warpspec declined the module. A documented limit, not agreement |
| `encoding_unconfirmed` | warpspec stopped on `encoding_overflow` where TLC's evaluation failed. Plausibly the same error, but warpspec cannot say, so it is not agreement either |
| `disagree` | A different verdict, failures of different kinds, different distinct-state counts, different counterexample codes, an encoding stop where TLC gave a verdict, or an answer TLC gave no verdict to compare with. Every one is a candidate bug |
| `fault` | warpspec itself failed: a build error, a runner or generator crash, or output the adapter could not read. A bug in warpspec |
| `timeout` | The check ran past the adapter's limit |
| `tlc_inconclusive` | warpspec answered but TLC crashed or timed out, so there is nothing to compare against |
| `unchecked` | warpspec never saw the entry: the parser rejected it, it matched a FuzzTLA known-defect signature, or the run stopped first |

Each `disagree` entry also gets a triage label:

| Triage | Meaning |
|---|---|
| `tlc_rejects_false_invariant` | TLC fails with code 150 ("The invariant of Inv is equal to FALSE") before the search, and warpspec reports a counterexample, an evaluation error or an encoding stop. Apalache's counterexample does not settle it, because Apalache's may violate the invariant where warpspec's violates the property. `fuzz recheck` compares the two without that invariant, and an empty set of reachable states makes warpspec's counterexample wrong |
| `tlc_rejects_false_property` | The same for a property ("The property of Prop is equal to FALSE", or "The spec is trivially false because FALSE is false." for one TLC reduces to FALSE). TLC then gives no verdict on the invariant either, and FuzzTLA records no detail of warpspec's answer, so a wrong `Inv` result could hide here. `fuzz recheck` compares the two without the property |
| `tlc_integer_limit` | TLC fails with "TLC can't handle a number this big" or "Overflow when computing …" (its integers are 32-bit). warpspec's wider integers may carry on, or it may fail too; TLC's overflow is no evidence either way, so even a warpspec failure is not counted as agreement. No oracle; check by hand |
| `encoding_stop` | warpspec stopped on `encoding_overflow` where TLC passed, found a counterexample or rejected the spec |
| `verdict` | Any other verdict mismatch, including a warpspec pass against a FALSE invariant or property TLC rejected |
| `state_count` | Both pass with different distinct-state counts |
| `violation_kind` | Both found a counterexample, with different codes, such as a safety violation (12) against a liveness one (13) |
| `failure_kind` | Both fail, but one rejected the spec before the search where the other's evaluation failed |

The report writes `summary.json` (counts, refusals by TLC's verdict, the commonest refusal messages, and the candidate bugs), `entries.tsv` (one row per entry with its class, triage, each checker's verdict, exit code and distinct count), and, for each candidate bug (every `disagree` entry and `fault`), the checked module and cfg under `bugs/<hash prefix>/`, a directory each run rebuilds. Apalache's verdict appears as a column for context only, because TLC and Apalache already differ on many generated modules (FuzzTLA's [conformance reports](https://github.com/tlaplus/model-checker-hardening/tree/main/conformance) list the known differences).

`fuzz recheck` runs on the report's `bugs/`. It takes each `tlc_rejects_false_invariant` or `tlc_rejects_false_property` candidate and removes the rejected `INVARIANT` or `PROPERTY` line (every `PROPERTY` for "trivially false"). TLC names one constantly FALSE invariant or property at a time, with code 150 in FuzzTLA and 151 on its command line. So while TLC rejects another one, recheck removes that line too and runs TLC again. The `removed` column of `recheck.tsv` lists every line it took out.

It then runs both checkers again:

- TLC is the build FuzzTLA copied into the corpus and ran in the campaign (`<corpus>/tools/tla2tools.jar`, with `-deadlock`). That snapshot bundles neither mailapi, which TLC's command line loads at startup, nor Gson, so `fuzz setup` fetches both from Maven Central with pinned digests into `<tools>/tlc-deps/`.
- The adapter runs the warpspec build `fuzz init` pinned in `<corpus>-bin/`.

It classifies the pair as `fuzz report` would and writes `recheck.tsv`, with TLC's version line in each row. TLC's command line exits 255 on some evaluation errors that FuzzTLA's in-process TLC reports as 75, so those rechecks come out `tlc_inconclusive`.

## Results

The results of each campaign are in `results/fuzz/<corpus>/`.

| Campaign | Checked | Agree | Refused | Encoding unconfirmed | Candidates | Confirmed bugs | Fault | Timeout |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [cpu-2026-12-02-v2](../results/fuzz/cpu-2026-12-02-v2/README.md) | 4,000 | 1,777 | 1,849 | 37 | 326 | 113 | 0 | 0 |
| [cpu-2026-12-02](../results/fuzz/cpu-2026-12-02/README.md) (superseded) | 4,000 | 1,811 | 1,903 | (in agree) | 88 | 48 | 0 | 3 |

The second campaign reran the first one's seed with the current adapter and report. Its 326 candidates break down as follows:

- 113 confirmed bugs;
- 197 that agree once TLC's rejected FALSE invariant or property is removed;
- 2 where both answers are real (evaluation order);
- 11 with no answer on recheck;
- 3 with no TLC verdict (an integer overflow).

The 1,777 agreements rest on the same distinct-state count (606), the same failure class (132), or, for 1,039 counterexamples, the verdict alone, since FuzzTLA keeps no counterexample code. Of the 1,788 entries where both checkers gave a verdict, 99.4% agree. That base leaves out the encoding stops; counting them as answers too gives 1,911 entries, of which 93.0% agree and 5.0% are confirmed bugs.

The 113 bugs fall into six families, each with a minimal regress candidate in `results/fuzz/cpu-2026-12-02-v2/regress-candidates/`. The largest was an integer range tightened from an invariant bound that excluded the violating state (71 entries; in 53 of them that state was the initial one, which the first campaign filed as a refusal). That family has since been fixed: 64 of the 71 entries now report the violation TLC reports, and the other 7 are refusals. The empty-`CHOOSE` and empty-`\E`-domain soundness families are also fixed on their regress candidates, and an evaluation error inside `ENABLED` now fails in the same class as TLC (evaluation error, exit 76 against TLC's 75; see the campaign README).

Three of the families are soundness bugs, where warpspec reports a pass or a violation that TLC does not:

- a `CHOOSE` with no witness;
- an evaluation error inside an empty `\E` domain;
- an evaluation error inside `ENABLED`.

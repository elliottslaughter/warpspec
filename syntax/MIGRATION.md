# Moving `gen/` from `tla-mc` to `warpspec-syntax`

This guide maps each use of the `tla-mc` crate (0.2.2) in `gen/src` to `warpspec-syntax`, so the swap can be done mechanically. `warpspec_syntax::lower` builds the same expression tree `tla-mc`'s parser built, with the same type and variant names, so the generator's evaluator (`stage.rs`, `act.rs`, `liveness.rs`) needs only its imports changed. Most of the work is in the loader (`main.rs` `load`), the parameterized-instance pass (`pinst.rs`) and the cfg reader (`cfg.rs`), where the workarounds for `tla-mc`'s parser go away.

## Imports

| `tla-mc` | `warpspec-syntax` |
| --- | --- |
| `tla_mc::ast::{Ast, Bound, Def, PathEl, Module, Instance, Decl}` | `warpspec_syntax::lower::{Ast, Bound, Def, PathEl, Module, Instance, Decl}` |
| `tla_mc::compile::children` | `warpspec_syntax::lower::children` |
| `tla_mc::compile::map_children` | `warpspec_syntax::lower::map_children` |
| `tla_mc::instance::{expand, Expanded}` | `warpspec_syntax::lower::{expand, Expanded}` |
| `tla_mc::parser::CfgVal` | `warpspec_syntax::cfg::Value` |
| `tla_mc::parser::Cfg`, `parse_cfg` | `warpspec_syntax::cfg::{Config, parse, parse_file}` |
| `tla_mc::lexer::{lex_module, Tok, Token}`, `parser::Parser::module` | `warpspec_syntax::check_file` then `lower::lower` (no token-level access) |

Files that touch `tla_mc`: `act.rs`, `bundled.rs`, `liveness.rs` and `stage.rs` (types, `children` and `map_children` only); `main.rs`, `pinst.rs` and `cfg.rs` (as below).

## The tree

`lower::Ast`, `Bound`, `Def` and `PathEl` have `tla-mc`'s variants and fields. `Def` still has exactly `name`, `params`, `op_arity` and `body`, so the places that build one (`main.rs` theorems, `cfg::scope_value`, `pinst`) compile unchanged. `Ast` also derives `PartialEq`. The same names mean the same things: `$unbounded` (`lower::UNBOUNDED`) for unbounded `CHOOSE` and quantifiers, `$decimal` (`lower::DECIMAL`), `$l`/`$r` lambdas for an operator passed as an argument, `f!app($arg)` plus `f` for every function definition (`FUNCTION_APP`, `FUNCTION_ARG`), and `T!:` (`THEOREM_STATEMENT`) for `THEOREM T == e`. `children` and `map_children` visit children in `tla-mc`'s order, including `SetMap`'s body before its sets.

What changes:

- `Instance` gains `params` (a parameterized instance's parameters, in order), `local`, and `bound` (for an instance brought from a LET, the names bound in the definition around it).
- `Module` gains `constant_arity` (the arity of each constant declared with arguments) and `inner`, the modules nested in it, each lowered on its own. `gen` never saw nested modules; `check_file` resolves names in them.
- Operators keep SANY's canonical spelling, except for the synonyms `lower::spelling` folds into `tla-mc`'s (`#`, `<=`, `>=`, `<=>`, `\cup`, `\cap`, `\X`, `/\`, `\/`, `~`). Two operators `tla-mc` could not lex now come through as written: `\cdot` is `Bin("\\cdot", ..)` and Bitwise's `|` is `Bin("|", ..)`, with a definition named `|`.
- A qualified name with arguments on any part, `P(a)!Op(b)`, is `Apply("P!Op", [a, b])`, the form `pinst::rewrite` produced, but under the instance's own name rather than `P/1`.
- A LET-level `I == INSTANCE M` (no WITH, no parameters) is brought to module level as an `Instance` named `I`, as `tla-mc` did. One with WITH or parameters fails to lower, and so do two LET instances of one name that instantiate different modules, which `tla-mc` merged into one set of `I!D` definitions.
- `lower::expand` fails where `tla-mc`'s expanded wrongly:
  - on a WITH substitution `F <- G` for an operator constant (`F(_)` or `_ ++ _`) that the instantiated module applies, uses infix or passes to another operator, which `gen`'s `pinst::check_group` refuses today only for an application (`F <- F` still expands);
  - on a LET instance whose implicit substitution would take a name bound around it, as in `LET C == 1  I == INSTANCE M IN I!D` for a constant `C` of `M`, since module level cannot see that `C`.

## Loading a spec

Replace `main.rs`'s `load` front half (reading the file, `rewrite_cdot`, `lex_module`, the `|` rewrite, `end_theorem_statements`, `pinst::rewrite`, `Parser::module`) with one `check_file` call, then lower each module it loaded:

```rust
use warpspec_syntax::{Library, check_file, lower};

let mut library = Library::new(args.lib.clone());
for (name, src) in bundled::all() {
    library = library.with_module(name, src);
}
let checked = check_file(&args.spec, &library);
if !checked.accepted() {
    // every error, SANY's message and location
    bail!(checked.errors().iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"));
}
let mut lowered = Vec::new();
for file in checked.sources() {
    if STANDARD.contains(&&*file.name) {
        continue; // the generator evaluates these natively, as before
    }
    // a module copied out of the root file has the root file's path
    let shown = file.path.as_ref().map_or_else(
        || format!("(built-in) {}.tla", file.name),
        |p| p.display().to_string(),
    );
    if bundled::is_builtin_text(&file.name, &file.text) {
        uses.builtin_text.insert(file.name.to_string());
    }
    lowered.push(lower::lower(&file.module).map_err(|e| eyre!("{shown}: {e}"))?);
}
```

- **Order.** `sources()` lists every module once, dependencies first, the root module last. Each `SourceFile` has `name`, the parsed `module`, `standard` (true only for the 21 modules built into the crate, `syntax/stdlib`), `path` (the file read, which for a module copied out of the root file, as TLC's trace files keep them, is the root file; `None` for an in-memory or standard module) and `text`, which keeps `bundled::is_builtin_text`, the check that enables the native Bitwise helpers, working as before. `gen`'s own recursion over `extends` and `instances` can then look modules up by name in `lowered` instead of reading files.
- **Search order.** `Library` looks in the root module's directory, then each library directory (`--lib`), then the in-memory modules from `with_module`, then the standard modules. That is `gen`'s order ("a spec or --lib copy wins" over a built-in module); a bundled module also wins over a standard module of the same name, so `gen`'s `Bags` (with `EXTENDS TLC`) and CommunityModules' `Json` replace SANY's. `bundled.rs` needs a public iterator over `SOURCES` for the loop above.
- **Proof modules.** `gen` never loads the modules in its `STANDARD` list. `check_file` loads every module the spec names, and the proof modules are not built into `warpspec-syntax`. Bundle them with `with_module`, as the CommunityModules are: `TLAPS`, `NaturalsInduction`, `WellFoundedInduction`, `FiniteSetTheorems` and `SequenceTheorems` from `tools/tlapm-lib`, and `SequencesExtTheorems` and `FunctionTheorems` from `third_party/CommunityModules/modules`. Otherwise a spec that extends one of them fails with a missing module. The modules they extend are bundled already or built in.
- **Rejections.** SANY's semantic and level errors now come from `check_file`. A missing or unparsable module is an error there, where `gen` skipped an INSTANCE it could not load (`note: INSTANCE M not loaded`); TLC also stops on such a spec. `gen`'s `Rejected` checks (an implicit substitution with nothing to substitute, a variable substituted by an operator with arguments, a parameter that redeclares a name, a name defined twice) are SANY errors too; keep them until a regress spec shows `check_file` reports each one, then delete them.
- **Resolved facts.** `checked.spec()` (`resolved::Spec`) answers questions `gen` now works out from the tree: each definition's arity, parameters, level and whether it is LOCAL or RECURSIVE, each instance's explicit and implicit substitutions with their levels, and each module's constants, variables and assumptions. Use it where `gen` reimplements SANY (for example the `visible`/`implicit` scan in `load`, or `pinst::action_level`).

## What to delete

| `gen` code | Why it goes |
| --- | --- |
| `main.rs` `rewrite_cdot`, `act::CDOT = "\\oslash"`, `Uses::{cdot, oslash}` text flags and the "`\cdot` and `\oslash`" bail | `\cdot` lowers to `Bin("\\cdot", ..)`. Set `act::CDOT` to `"\\cdot"`, and compute `uses.cdot` by walking the lowered tree for that `Bin` (the TLC note at `main.rs` `g.cdot` stays). |
| the `|` → `\ominus` token rewrite, `Uses::{bar, ominus}` and the "`|` and `\ominus`" bail | `|` lowers to `Bin("|", ..)`, defined as `|`. Rename `bundled.rs`'s native `("Bitwise", "\\ominus", ..)` and `stage.rs`'s `"\\ominus"` match to `"|"`. |
| `end_theorem_statements` | The parser reads proofs, so a theorem's statement never runs into its proof. |
| `pinst::rewrite`, `count_args`, `arity_name` (`P/n`) and the `params.keys().rsplit_once('/')` checks | Parameters are `Instance::params`; the `Params` map is `m.instances.iter().filter(|i| !i.params.is_empty()).map(|i| (i.name.clone(), i.params.clone()))`. SANY rejects a name defined twice and a call with the wrong number of arguments, so no `/n` suffix is needed to tell arities apart. |
| `cfg.rs` `instance_params`, which reads `/n` out of `P/2!Q/1!X` | Sum `params.len()` of the instances named by each prefix of the qualified name, from the `Instance`s `gen` expanded. |
| `cfg.rs` `SECTIONS`, `take_scopes` and `skip_value` | `Config` keeps the module of each `X = [M] v` (`Constant::Value { module: Some(M), .. }`), and `scoped_values()` lists them. |
| `main.rs` `cfg_cv` | Same shape over `cfg::Value` (`Int`, now a `u32`, `Str`, `Bool`, `Model`, `Set`); there is no `Tuple`, since TLC's configs have none. |

## The cfg

`cfg::parse(file, src)` (or `parse_file(path)`) returns a `Config` or a `Diagnostic` with the config's line and column (`Phase::Config`). Each name is a `cfg::Name`, which keeps its range and compares equal to a `str`.

| `tla_mc::parser::Cfg` / `gen::cfg::Cfg` | `cfg::Config` |
| --- | --- |
| `spec`, `init`, `next` | `specification`, `init`, `next` (`Option<Name>`) |
| `invariants`, `properties`, `constraints`, `action_constraints` | same names, `Vec<Name>` |
| `symmetry`, `view`, `alias` | same names, `Option<Name>` |
| (none) | `periodic` (`_PERIODIC`), `Option<Name>`; `postconditions` (`POSTCONDITION(S)`), `Vec<Name>` |
| `check_deadlock: bool` | `check_deadlock()`, true unless `CHECK_DEADLOCK FALSE` (`deadlock: Option<bool>` keeps what was written) |
| `constants: Vec<(String, CfgVal)>` | `values()`: `(&Name, &Value)` for each unscoped `X = v` |
| `substitutions: Vec<(String, String)>` | `replacements()`: `(&Name, &Name)` for each unscoped `X <- Y` |
| `scoped_substitutions: Vec<(M, X, Y)>` | `scoped_replacements()`: `(&Name, &Name, &Name)` |
| `gen::cfg::Cfg::scoped_values` (`ScopedValue { module, name, value }`) | `scoped_values()`: `(&Name, &Name, &Value)` as (M, X, v) |

`constants` keeps every entry in file order, if `gen` needs the interleaving. The parser follows TLC's (`tla2tools.jar` `40a7882`) where `tla-mc`'s did not, so these differences are deliberate:

- `POSTCONDITION(S)` and `_PERIODIC` now parse instead of failing. `gen` does not evaluate them, so refuse a config that lists either (corpus configs such as `EWD998ChanTrace.cfg` and `SIMccfraft.cfg`, which `tla-mc` could not read, then fail with that message instead of a parse error).
- TLC's other entry forms parse too: a qualified name `I!D = v` or `I!D <- Y` (the name is `"I!D"`), an operator symbol as a name (`++ <- R`, `\oplus <- R`, `J!** <- R`), a number as a replacement's name (`N <- 3`, which then names no definition), and an operator constant's table entry `F(a, b) = v` or `F(a, b) = [M] v` (`Constant::Point`). `values()` and `replacements()` leave out points; refuse a config with a `Point` or a qualified name until `gen` supports them, since `tla-mc` failed on both.
- Values are as TLC reads them: natural numbers up to 2147483647, strings without escape sequences, Booleans, model values and sets. A negative number, a tuple, a larger number or an escape sequence is an error. `tla-mc` accepted them; the two Apalache configs `APDisruptor_MPMC.cfg` and `APDisruptor_SPMC.cfg` (`NULL = -1`), which TLC rejects too, now fail.
- A single-name section (`INIT`, `NEXT`, `SPECIFICATION`, `SYMMETRY`, `VIEW`, `ALIAS`, `_PERIODIC`, `CHECK_DEADLOCK`) takes exactly one name, even a keyword (`INIT NEXT` names the operator `NEXT`), and may be given once, where `tla-mc` kept the last; a list section given twice appends.
- `TYPE` and `TYPE_CONSTRAINT` are refused. `CHECK_DEADLOCK` takes only `TRUE` or `FALSE`. The members of a set must be separated by commas, which `gen`'s `skip_value` already demanded.

On the 438 configs under `specs/` and `corpus/examples` that `tla-mc` reads, `Config` holds the same entries, except for the 2 Disruptor configs above.

## Differences in the lowered tree

Lowering every module `tla-mc` also parses (613 of the corpus's 663) gives the same definitions for 529. The others differ where `tla-mc` was wrong:

- **Proofs.** In 124 definitions `tla-mc` read past a theorem's statement into its proof (`<1>1` taken as `<`, `1`, `>`), even with `end_theorem_statements`; the statement now ends where the proof starts. 25 modules gain `T!:` definitions for theorems `tla-mc` lost.
- **`+` and `-`.** SANY gives binary `-` (11) a higher precedence than `+` (10), so `a + b - c` is `a + (b - c)`, where `tla-mc` built `(a + b) - c`. On integers the value is the same.
- **Positional names.** `gen`'s `positional` reads `D!2` as the second item of `D`'s top-level `And` or `Or`, which is SANY's meaning for a bulleted list. An infix chain `A /\ B /\ C` is also one flat `And`, as in `tla-mc`, but SANY reads it as `(A /\ B) /\ C`, so `D!2` is `C` and `D!1` is `A /\ B`. The positional names the corpus's models check select from bulleted lists (others, such as `SafeLemma!2` in `byzpaxos/VoteProof.tla`, sit in proofs and select a theorem's parts, which `positional` does not resolve). Until `gen` tells the two apart, it gives the wrong subformula for a selector into an infix chain, as it does today.
- **Strings.** A string with non-ASCII characters, such as `"▵"` in CCF's `MCAliases`, holds those characters, where `tla-mc` made each UTF-8 byte a character (`"â\u{96}µ"`); 3 modules change.

47 modules that `tla-mc` failed on now lower, and the 2 that only `warpspec-syntax` rejects (`BlockingQueuePoisonPill`, `SIMccfraft`: `SUBSET` and `\` without parentheses) are rejected by SANY as well. Every spec SANY accepts in the repository (622 root modules, 3867 modules with their dependencies) lowers without error; `syntax/tests/lower.rs` checks this.

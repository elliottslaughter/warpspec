# The Rust TLA+ front end

`syntax/` is `warpspec-syntax`, a TLA+ front end written in Rust that needs no Java at run time. It is a port of SANY, the parser and semantic analyzer in the [TLA+ tools](https://github.com/tlaplus/tlaplus) (rev `40a7882`, the `tla2tools.jar` v1.8.0 that the oracle scripts use). The goal is to accept and reject exactly the specs SANY does. The generator in `gen/` does not use it yet.

So far the crate holds the lexer and parser. `warpspec_syntax::parse(module, src)` returns the module's syntax tree (`warpspec_syntax::ast`) or the first error. Errors carry SANY's line and column, where a tab advances the column to the next multiple of 8. As in SANY, a lexical error counts only if the parser gets that far, so a syntax error earlier in the module is the one reported. Two constructs that SANY's parser accepts but its semantic pass rejects, a bare bracket such as `[TRUE]` and an operator as a fairness action, fail with the semantic phase, but only once the whole module has parsed, so a later syntax error still comes first.

## What the parser follows

The parser is hand-written, but each rule follows a production of SANY's JavaCC grammar (`javacc/tla+.jj`), including the places where that grammar is unusual:

- **Tokens.** The longest match wins, and a tie goes to the token SANY declares first. `WF_` and `SF_` split off the front of an identifier. An identifier must contain a letter, so `1_000` is not one. Proof-step labels such as `<1>2.`, `<+>` and `<*>` are tokens. Comments nest. Text before the first `---- MODULE` line is skipped, and lexing stops at the `====` that closes the outermost module, so PlusCal and other text after it is never read.
- **Definition boundaries.** Before each definition, SANY's `belchDEF` scans ahead to the next `==` and inserts a marker in front of the left-hand side, which is how `A == x  B == y` splits into two definitions. The port inserts the same marker at the same points.
- **Operators.** Expressions go through SANY's operator stack, which gives each operator a precedence range (`ops.rs` copies SANY's table). Overlapping ranges with no rule between them are errors, as in SANY: `a /\ b \/ c`, `a = b = c` and `a => b => c` all fail to parse. `-` is unary or binary by position. `\X` takes any number of operands. Function application `f[x]` and record selection `r.f` are postfix operations.
- **Bulleted lists.** A `/\` or `\/` (or `∧`, `∨`) where an expression can start opens a list at its column. Another bullet in the same column continues the list, and any token at or left of the column ends it. As in SANY, every token of an item must sit right of its bullet.
- **Proofs.** Theorems, `ASSUME`/`PROVE`, proof steps with their levels, `USE`/`HIDE`/`BY`, `PICK`, `TAKE`, `WITNESS`, `HAVE`, `CASE`, `SUFFICES`, `QED`, `OBVIOUS` and `OMITTED` all parse. Step numbers take SANY's canonical form: `<*>` and `<+>` become the proof's level, so `BY <*>a` names `<1>a` inside a level-1 proof. Each step also keeps its number as written, which SANY's semantic pass checks.
- **Spellings.** Where SANY tests how a token is spelled rather than which operator it is, the port does too: `\X` may not be an operator argument but `×` may, and `{a \in S : b}` is an error but `{a ∈ S : b}` is not.
- **Unicode.** The unicode forms of the operators SANY accepts (`∧`, `∈`, `≜`, `⟨`, ...) lex as their ASCII forms. `ℕ`, `ℤ` and `ℝ` are identifiers.

## Tests

`cargo test -p warpspec-syntax` runs `syntax/tests/parse.rs`. It parses the 63 fixture modules under `syntax/tests/fixtures/parse` and checks that exactly the 22 that SANY's parser rejects fail to parse. It also checks a set of small modules against the verdict, phase and error position SANY gives for each. It also parses the 21 standard modules in `syntax/stdlib`, which are copies of those in `tla2tools.jar`. A few fixtures parse but fail SANY's semantic checks, such as `x''` or `-` with no `Integers` in scope; those checks belong to the semantic layer.

To parse any set of modules and time it, run:

```sh
cargo build --release -p warpspec-syntax --example parse
target/release/examples/parse $(find -L corpus/examples specs third_party/CommunityModules tools/tlapm-lib -name '*.tla')
```

On the 681 modules in `specs/`, the tlaplus/Examples checkout, CommunityModules and the TLAPS library, the parser fails on 3 Examples modules that SANY's parser also rejects (they mix `SUBSET` and `\` without parentheses) and takes about half a second.

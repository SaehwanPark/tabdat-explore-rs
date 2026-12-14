# Phase 3 language migration evidence

For the current replay, see [MIG-0043](decisions.md). The captured 672
inputs stay fixed. The Rust replay now asserts explicit syntax extensions,
including `predict cost_hat, xb interval`, before comparing the remaining
cases. An empty mismatch ledger means every captured difference has been
addressed or tested as an intentional extension. The counts below refer
to the historical migration steps.

## Slice 1: pinned parser corpus (complete; Phase 3 remains partial)

### Python contract

Oracle: `16b45d9b66b0d80f32d4d220e84d81bc5180bdbe`, tree
`601b236788872323af9277d2276a236154a0f129`; clean sibling checkout verified
before capture, including the manifest's `uv.lock` SHA-256. Recover the actual
inputs exercised by `tests/test_parser.py`, including parametrized errors,
rather than assuming the existing bounded Rust tests cover the whole grammar.

### Rust contract

`tabdat_language::parse_command` must remain backend-independent and return an
owned typed command or deterministic parse diagnostic. This slice compares
acceptance, command variant and exact error messages; full field/expression
comparison is separate evidence and is not implied by variant agreement.

### Test contract

Capture actual oracle calls while running the original pytest suite, retain
successful dataclass fields and errors, and replay each unique command in a
Rust integration test. The capture tool is an external validation utility,
not a runtime dependency. Report mismatches and fix them in bounded follow-up
slices before closing Phase 3 gates.

### Implementation mapping

Safe Rust parser and checked-in synthetic JSON fixtures; Python/pytest only
for explicit oracle regeneration. No backend initialization or runtime command
execution is added. Property/fuzz and canonical script evidence follow this
corpus slice.

### Results and review

The capture ran the original **489 parser tests**, all passing, on Python 3.13.3
with pytest 9.0.3. It recorded **672 unique inputs**: 231 successful typed parses
and 441 errors. The replay agrees on acceptance/variant/exact diagnostic for 623
inputs and explicitly tracks **49 differences** in
`crates/tabdat-language/tests/fixtures/python-parser-gaps.json`. That ledger is
migration debt, not approved deviations or a parity assertion. All successful
Python dataclass fields are retained for subsequent deeper comparisons.

Validation: formatting, locked workspace check/test/all-target Clippy and
`git diff --check` passed. The first 120-second workspace test invocation timed
out during compilation; the complete rerun passed with a 600-second allowance.
No runtime dependency was added; serde_json is test-only and already locked.

Owner review used three separate passes (capture provenance/clean checkout;
replay and exact mismatch accounting; scope/dependency/documentation integrity).
No actionable issues remained. These were local owner reviews, not independent
model or hosted reviews. No additional model-backed workers were launched.

Next slices: reconcile conditional `summarize`/`keep`/`drop`, richer `tabulate`,
and missing `estat` syntax; compare expression/command fields; validate canonical
script behavior; add property/fuzz coverage; then perform the Phase 3 exit review.

## Slice 2: remaining no-option estat diagnostics

**Python contract:** pinned `src/tabdat/parser.py::_parse_estat` accepts residuals,
ovtest, margins, gof, did, drdid, dml and bayes without options; option-bearing
forms fail with `estat <name> does not support options`.

**Rust contract:** extend the finite `EstatSubcommand` enum and existing parser;
no untyped escape hatch or backend dependency. Execution remains unchanged:
only the already implemented VIF path runs, other diagnostics remain deferred.

**Test contract:** new typed-JSON/option-rejection characterization for all eight
forms, plus replay of the entire pinned corpus. The new test failed before the
implementation. Nine captured differences are resolved, leaving 40 explicit
gaps. This does not establish report/spatial syntax or diagnostic execution.

**Implementation mapping:** safe domain enums and language parsing only.
Local formatting, locked workspace check/test/Clippy and diff verification pass.
Three owner review passes covered enum/serialization, parser/error behavior, and
execution/dependency scope; no actionable findings. No delegated review claimed.

## Slice 3: estat report and spatial option syntax

**Python contract:** pinned `_parse_estat` accepts report saving/noopen; spatial
coordinates with positive integer KNN (default 5), or weights file plus required
ID and queen/rook contiguity (default queen). It rejects mutually exclusive
sources and inapplicable options before constructing the command.

**Rust contract:** variant-specific owned fields on `EstatSubcommand` avoid
independently nullable report/coordinate/file options. Existing no-option JSON
representations remain unchanged; new option variants are additive internal
syntax representations. Runtime still supports only VIF.

**Test contract:** failing-before-implementation acceptance tests, retained-field
and default tests, plus full pinned corpus replay. Thirteen more differences
resolved; **27 remain**. No corpus cases are dropped or oracle outputs rewritten.

**Implementation mapping:** safe domain enum and language option validation;
no backend, artifact I/O, statistical or spatial execution added. All root Cargo
checks and diff check passed. Three local owner review passes checked finite
state/JSON, options/diagnostics, and unchanged runtime dispatch; no actionable
issues remained. These are not independent model/hosted reviews.

## Slice 4: conditional summary and row-filter syntax

**Python contract:** pinned `_parse_command_parts`, `_parse_keep` and `_parse_drop`
retain conditions; generic `ParsedCommand` retains summary arguments, conditions,
and options. Row filters cannot combine a variable list with a predicate.

**Rust contract:** `SummarizeQuery` owns variables, optional expression and typed
options; `RowFilter` has a finite keep/drop action and mandatory expression.
Existing no-condition column operations and eager summaries retain their old
representations. Both new variants remain explicitly unsupported by execution,
so parsing cannot silently execute a projection or unconditional summary.

**Test contract:** new tests fail before implementation; typed condition/option
fields, quoted `if`, nested function commas, and Python's accepted trailing comma
on row filters are covered. Obsolete bounded syntax rejections are replaced by
acceptance tests, not silently retained as runtime constraints. Corpus equivalence
explicitly maps Python generic summary/condition-bearing keep/drop to the new
specific Rust variants. Thirteen differences resolved; **14 remain**.

**Implementation mapping:** safe language/domain with conservative metadata;
no new runtime data operation. Runtime tests assert unsupported diagnostics and
no backend initialization. All root Cargo/diff checks pass. Owner reviews found
an expression-argument comma/option-boundary bug during development, fixed with
a depth-aware boundary helper and nested-call regression tests; follow-up checks
pass. Three local owner passes cover AST, errors/boundaries and runtime isolation.
Whole AST equivalence and arbitrary generic option semantics remain later evidence.

## Slice 5: conditional/multidimensional tabulate syntax

**Python contract:** pinned `_parse_tabulate` accepts positional or explicit
rows/columns, predicates and paired values/stat options. Finite statistics are
count/mean/sum/min/max. Validation rejects dimensions duplicated across axes,
value/dimension overlap, incomplete aggregation pairs and percentages on values.
Repeated flags are idempotent; repeated value-bearing options are errors.

**Rust contract:** existing `Tabulate` retains bounded eager frequency execution;
`TabulateQuery` owns richer dimensions/predicate and an optional atomic
value/statistic pair. All new queries remain unsupported by execution.

**Test contract:** failing-before-implementation acceptance, retained dimension/
aggregation fields, repeated flags and complete corpus replay. Eleven differences
resolved; **3 remain**. Historical bounded diagnostics were reconciled with pinned
Python, not accepted as deliberate deviations.

**Implementation mapping:** safe domain metadata and a dedicated syntax validator;
no aggregation or conditional runtime added. Root formatting, locked workspace
check/test/Clippy and diff check passed. Three local owner reviews covered
validation ordering, type/effect isolation and compatibility. Case normalization
was caught by existing uppercase tests and fixed before verification.

## Slice 6: final captured diagnostics

**Python contract:** tokenizer/options reject empty parenthesized values before
command-specific validation; an empty `by:` prefix reports `unknown command: by`.
**Rust contract:** remove obsolete exceptions for empty by/i/j values and preserve
that boundary diagnostic. No commands or runtime effects are added.
**Test contract:** failing-before-implementation diagnostics and reconciled older
bounded tests; all **672 captured inputs now agree on acceptance, equivalent typed
variant and exact error text**. The gap ledger is empty, not a blanket AST or
script parity assertion. **Implementation mapping:** safe syntax validation only.
All root Cargo checks and diff check pass; three owner review passes covered
error precedence, empty option regressions and scope. No independent review claimed.

## Slice 7: generated parser properties and sanitizer fuzzing

**Python contract:** retain the pinned 672 parser calls and their exact diagnostics;
no corpus case changes. Large syntax is now subject to the explicit accepted
safety restriction in [MIG-0004](decisions.md), rather than a parity claim for
Python's interpreter recursion limits.

**Rust contract:** pure syntax parsing rejects expressions above 256 tokens before
recursive parsing/AST construction and rejects recursive command parsing at depth
32. Both expression parsers and both recursive command prefixes share the limits.
SQL/script byte length is not capped by these budgets. AST comparison/drop is
covered as well as parsing; no backend is initialized.

**Test contract:** 4,096 generated Unicode strings (fixed generator seed `0x5eed`)
check deterministic parsing/tokenization/scripts and ordered Unicode-scalar token
offsets. Quoted identifier roundtrips cover escaped backticks, Unicode and keyword
names across case/whitespace forms. Adversarial parentheses, unary/function
recursion, binary chains, `by` and `bayes:` prefixes and exact-budget boundaries
have ordinary regressions. `tools/seed_parser_fuzz.py` seeds all pinned inputs and
ten targeted cases; the standalone target checks command/token/script determinism.

**Implementation mapping:** safe language source/tests plus a separate locked
external libFuzzer validation workspace. Production Cargo dependencies are
unchanged. [ADR 0023](../adr/0023-syntax-resource-budgets-and-fuzz-tooling.md) records
the reproduced stack failure, resource restriction and tooling license obligations.

Validation on macOS Apple Silicon: cargo-fuzz 0.13.2, libfuzzer-sys 0.4.13,
`rustc 1.101.0-nightly (e9bbadf68 2026-10-12)`, AddressSanitizer, seed 24301,
60-second budget, mutated length limit 4096. Two campaigns completed **931,231**
and **508,958** executions in 61 seconds each with no crash; the second replayed
an accumulated 10,335-file corpus including the original 40,014-byte failure and
new seeds. Counts depend on accumulated corpus and hardware. The second raw log
is local `target/phase3-properties-fuzz.log`; crashes/corpus remain ignored.
This is bounded fuzz evidence, not unrestricted input/resource safety or parity.

Review: three local owner passes covered (1) recursion/AST lifecycle and all
recursive dispatch sites, (2) generated/boundary/corpus/fuzz evidence, and (3)
dependency isolation, licenses, documentation and scope. The license pass found
that the package's NCSA obligation was omitted from the initial ADR; corrected
and rechecked against installed package metadata and bundled source headers.
No blocking code findings remain; no independent model/hosted review is claimed.
Full AST/canonical script evidence and whole-phase exit acceptance remain pending.

Final local verification: root `cargo fmt --all -- --check`, locked workspace
`cargo check`, all-target `cargo test` (**737 passed across 108 test binaries**),
and all-target Clippy with `-D warnings` passed. Separate fuzz formatting,
changed-document relative links and `git diff --check` passed. No skill/harness
frontmatter or guidance scenarios were changed. Local test/Clippy logs are
`target/phase3-properties-tests.log` and `target/phase3-properties-clippy.log`.

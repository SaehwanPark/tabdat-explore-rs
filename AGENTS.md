# Working on TabDat Explore Rust

Build a small, fast, terminal-first graduate econometrics application. Target
the empirical analyses in Cameron and Trivedi, *Microeconometrics: Methods and
Applications* (MMA, 2005). Deliver usable preparation, specification, fitting,
diagnostics, interpretation and reporting for the selected analysis.

## Default development workflow

Follow [slice-workflow](.agents/skills/slice-workflow/SKILL.md) for changes
through merge. For Codex, check only weekly usage. Never check five-hour usage
or wait for a session reset.

Work in one context by default. Delegate a bounded independent
question when it saves time or brings relevant expertise. If interrupted by a
real limit, leave the remaining step on the draft PR.

## Evidence and scope

Start with affected source and tests. Read only matching sections and rows.
Use [SPEC](SPEC.md) for executable scope, the [roadmap](docs/TABDAT_RUST_PORT_ROADMAP.md)
for priorities and [architecture](ARCHITECTURE.md) for crate boundaries.
For long references, use `rg -n` for rows or
`python3 tools/doc_section.py docs/reference/microeconometrics-coverage.md 'Figure 4.1'`
for a heading and its children. Exact titles win, ambiguous fragments list
candidates. Consult history only for a specific question.

- Textbook work — select an illustration, sample/design, independent reference
  and failure case from the [MMA ledger](docs/reference/microeconometrics-coverage.md).
  For numbered work, find the [figure or table](docs/reference/mma-illustrations.md)
  and keep its status aligned with the ledger. Update evidence and gaps
  separately from capability claims.
- Estimates or retained models — use [statistical validation](.agents/skills/tabdat-statistical-validation/SKILL.md)
  for sample, design, covariance, degrees of freedom and state. Independently
  check numerical changes and justify tolerances.
- Data, files or session mutations — use [data semantics](.agents/skills/tabdat-data-semantics/SKILL.md).
  Preserve promised order, types, labels and state. Test failure paths.
- Supported commands, scripts or machine contracts — preserve workflows and
  apply [migration](.agents/skills/tabdat-migration/SKILL.md) for compatibility.
- FFI or packaging — use [native backends](.agents/skills/tabdat-native-backends/SKILL.md).
  Prefer existing crates and safe Rust. Keep unsafety local and documented.

Keep DuckDB canonical and production free of Python/R. Use two-space
indentation, follow format conventions and avoid non-breaking spaces.

## Test execution policy

Inspect the branch diff, working tree and affected callers. Run changed and
new tests explicitly, verify counts, then cover affected crates and integration
boundaries. Broaden for shared APIs, cross-cutting changes or uncertain impact.
Reuse passing evidence while code and inputs remain unchanged. See
[local verification](CONTRIBUTING.md#impact-scoped-testing) for commands and
change-specific checks.

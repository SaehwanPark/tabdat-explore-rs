# Documentation

## Use and develop TabDat

- [Project overview and quickstart](../README.md)
- [User manual (GitHub Pages)](https://saehwanpark.github.io/tabdat-explore-rs/)
- [Supported mathematical & statistical features](reference/statistical-features.md)
- [Graduate lab with included data, diagnostics, estimates and exports](../examples/graduate/README.md)
- [Current capabilities and guarantees](../SPEC.md)
- [CLI, scripts and interactive editing](guides/cli-and-editor.md)
- [Command semantics and CLI-v1 result contracts](reference/command-results.md)
- [Propensity score balance and support](commands/psbalance.md)
- [Matched outcomes, reuse and weighting](commands/psmatch.md)
- [Reusable panel `xtsum` command contract](commands/xtsum.md)
- [Explicit-key panel `xtdes` command contract](commands/xtdes.md)
- [Current outcome roadmap](TABDAT_RUST_PORT_ROADMAP.md)
- [MMA figures and tables by printed page and status](reference/mma-illustrations.md)
- [Graduate microeconometrics coverage and textbook replication ledger](reference/microeconometrics-coverage.md)
- [Contributor workflow and local checks](../CONTRIBUTING.md)
- [Architecture and module ownership](../ARCHITECTURE.md)
- [Agent instructions](../AGENTS.md)
- [Responsiveness measurements and PTY tooling](performance/core-workflow.md)

In-session `help <command>` is the packaged syntax/workflow reference. Discovery
also includes parser-only forms; consult SPEC before inferring runtime support.

## Evidence and design references

These records explain particular decisions and validated fixtures. They are not
an ordered implementation backlog or a requirement to repeat every historical gate.

| Location | Purpose |
| --- | --- |
| [Migration](migration/README.md) | Python authority, compatibility policy, decisions and bounded language/script evidence |
| [ADRs](adr/) | Consequential backend, state, safety and interface decisions |
| [Feasibility](feasibility/) | Historical native/backend investigations; start with the [Phase 1 report](feasibility/phase1-final-report.md) |
| [Archived proposal](archive/rust-port-proposal.md) | Original vision; superseded by current instructions and capability map |
| [Archived delivery ledger](archive/delivered-workflows.md) | Completed slices and linked PR/reference evidence from the former long roadmap |
| [Task evidence](../_workspace/README.md) | Historical per-slice contracts, implementation notes and reviews, retained at their original paths |
| [Graduate microeconometrics assessment](artifacts/research/graduate-microeconometrics-gap-assessment.yaml) | Commit-specific capability/gap investigation; priorities and live replication status belong in the roadmap and coverage ledger |
| [Native prototypes](../spikes/README.md) | Isolated feasibility work, not production runtime capabilities |
| [Third-party notices](third-party-notices/) | Notices for referenced or bundled components |

## Optional agent tooling

See [specialist skills](harness/tabdat/team-spec.md) for domain-specific checks
and [subscription budgets](../.agents/skills/slice-workflow/SKILL.md#구독-사용량) for quota-managed work.

Keep entry points brief. Put detailed usage in `guides/`, public result/state
contracts in `reference/`, current priorities in the roadmap and historical
proposals/delivery ledgers in `archive/`. Preserve evidence and stable source/fixture
paths unless a specific migration justifies moving them.

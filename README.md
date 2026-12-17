# TabDat Explore Rust

A fast, terminal-first **exploratory data analysis and graduate microeconometrics** application written in Rust. TabDat pairs Stata-inspired commands with an embedded DuckDB engine and native numerical backends—no Python or R runtime required.

> **User Manual & Command Reference:** [https://saehwanpark.github.io/tabdat-explore-rs/](https://saehwanpark.github.io/tabdat-explore-rs/)
>
> **Supported Math & Statistical Features:** [docs/reference/statistical-features.md](docs/reference/statistical-features.md)

---

## Highlights

- **Interactive & Scriptable**: Persistent terminal REPL with Tab completion and multiline SQL (`sql """ ... """`), plus batch `--text` and versioned `--json` modes.
- **Native Data Engine**: Load local CSV, Parquet, and fixed-width Stata `.dta` files into DuckDB; transform, reshape, join, and export labelled Stata 118, Parquet, or CSV.
- **Graduate Econometrics**: Linear/IV/GMM, panel (FE/RE/GEE/dynamic), binary/multinomial/ordered choice, count/hurdle/ZIP, Tobit/Heckman, quantile regression, survival/competing risks, DiD/matching/DML, complex survey (`svy:`), and Bayesian MCMC/MI.
- **Publication-Ready SVGs**: Native SVG line plots, quantile slope profiles, survival curves, histograms with kernel density overlays, and MCMC diagnostics.

<p align="center">
  <img src="docs/assets/images/terminal-session.png" alt="Interactive TabDat session comparing OLS and 2SLS estimates" width="820">
</p>

<p align="center">
  <img src="docs/assets/images/ols-vs-iv-chart.png" alt="OLS vs 2SLS fitted log hourly pay" width="49%">
  <img src="docs/assets/images/quantile-slope-chart.png" alt="Quantile regression slope of training across quantiles" width="49%">
</p>

---

## Quickstart

Build with [rustup](https://rustup.rs/) using the pinned `rust-toolchain.toml`, or download a prebuilt binary from [GitHub Releases](https://github.com/SaehwanPark/tabdat-explore-rs/releases):

```sh
cargo build --locked --release -p tabdat-explore-rs
./target/release/tabdat-explore-rs
```

Try the included [graduate worker-training lab](examples/graduate/README.md) (OLS, 2SLS, quantiles, logit, Poisson, worker fixed effects, and SVG export):

```sh
lab="$PWD/examples/graduate"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
(cd "$work" && cp "$lab/workers.csv" . && "$bin" --text -f "$lab/analysis.td")
```

Or run an interactive session on your own CSV/Parquet/Stata file:

```text
use data.csv
describe
summarize
regress y x1 x2, robust
predict fitted, xb
exit
```

Batch and machine-readable JSON modes:

```sh
# Human-readable batch output
tabdat-explore-rs --text -c "use data.csv" -c "summarize y"

# Versioned line-delimited JSON
tabdat-explore-rs --json -c "use data.csv" -c "regress y x1 x2"
```

---

## Documentation

| Topic | Link |
| --- | --- |
| **User Manual (Scenarios & Command Reference)** | [GitHub Pages Manual](https://saehwanpark.github.io/tabdat-explore-rs/) |
| **Supported Math & Statistical Features** | [Statistical Features](docs/reference/statistical-features.md) |
| **CLI, Scripts & Interactive Editing** | [CLI & Editor Guide](docs/guides/cli-and-editor.md) |
| **Command Semantics & JSON Contracts** | [Command & JSON Reference](docs/reference/command-results.md) |
| **Product Capability Map** | [SPEC.md](SPEC.md) |
| **Textbook Coverage (Cameron & Trivedi MMA)** | [MMA Coverage Ledger](docs/reference/microeconometrics-coverage.md) · [Illustrations](docs/reference/mma-illustrations.md) |
| **Architecture & Contributing** | [ARCHITECTURE.md](ARCHITECTURE.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [Roadmap](docs/TABDAT_RUST_PORT_ROADMAP.md) |
| **Full Documentation Index** | [docs/README.md](docs/README.md) |

---

## Repository Layout

- `src/`, `crates/` — Binary entry point and production Rust workspace.
- `tests/` — Integration contracts and numerical reference fixtures.
- `examples/` — Reproducible textbook and graduate workflows.
- `docs/` — User manual, reference contracts, ADRs, and roadmap.
- `fuzz/`, `spikes/` — Parser fuzzing and isolated native feasibility prototypes.

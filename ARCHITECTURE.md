# TabDat Rust architecture: current boundaries

This is the production workspace's boundary overview, not a delivery ledger.
The product is not feature complete. A compiled command type is not evidence of runtime support. Consult
[SPEC.md](SPEC.md) for the current capability envelope.

## Physical workspace today

| Component | Ownership |
| --- | --- |
| `tabdat-domain` | Typed commands, results/errors, metadata, session/model state and capabilities |
| `tabdat-language` | Command, expression, tokenizer and script parsing |
| `tabdat-stats` | Pure Rust estimation kernels, covariance and inference, seeded resampling, and hypothesis tests. Supported estimators and limits are listed in [SPEC.md](SPEC.md). |
| `tabdat-io` | Local path/format and script I/O validation, fixed-width Stata decoding to owned values, Stata 118 encoding from two ordered scans, and staged publication of Stata, SVG and tuning reports |
| `tabdat-data` | DuckDB, relations, SQL generation, owned row/cell conversion and SQL scalar functions backed by the normal and Student-t routines in `tabdat-stats`. |
| `tabdat-execution` | Session coordination, data/statistical dispatch, script execution and coordination of SVG and tuning report output |
| `tabdat-reporting` | Help/catalog, bounded structured reporting, core terminal result rendering plain-text tuning grids and pure owned-data scatter/line, bar, histogram, posterior diagnostic and quantile-slope SVG generation |
| `tabdat-shell` | Batch CLI, persistent session I/O; terminal editing through Rustyline's safe facade, plain piped input |
| `tabdat-mcp` | Transport-independent typed tools; **no MCP server** |
| `tabdat-runtime` | Compatibility re-exports and integration entry points |
| Root binary | Delegates to shell; no arguments enter the line session |

All eleven first-party packages currently forbid unsafe Rust. The Rust workspace
is not an instruction to create more crates. Prefer coherent internal modules;
consider merging crates only when actual change patterns justify the cost.

Quantile regression uses Clarabel 0.11.1's Rust sparse dual LP with only its
`serde` feature (upstream requires it even without serialization use); Python,
BLAS and SDP backends are disabled. TabDat constructs owned CSC arrays with
validated dimensions, sorted in-range row indices and matching column pointers,
keeps the solver local, and returns only owned statistical values. Clarabel's
internal QDLDL uses unchecked indexing relying on symbolic-factorization and
matrix-dimension invariants; this is third-party unsafe Rust, not a claim of an
unsafe-free dependency graph. No native solver handle or FFI is introduced.

## Invariants to protect

1. **One meaning per command.** Human output, batch/JSON and future interactive/MCP
   interfaces should share the same execution semantics and typed results.
2. **Backend isolation.** Domain/statistical API types do not expose DuckDB
   connections, rows, pointers or backend-specific lifetimes. DuckDB remains the
   one canonical initial tabular engine.
3. **Deliberate state.** Parse and validate before mutations when possible;
   document and test whether failure leaves session state unchanged. Preserve
   existing explicit exceptions (such as new-estimation-attempt model clearing)
   unless changing them intentionally.
4. **Statistical correctness before implementation reuse.** TabDat owns its
   sample, missingness, covariance, post-estimation and reporting semantics;
   backends supply numerical computation consistent with those contracts.
5. **Safety without premature infrastructure.** Ordinary Rust uses safe APIs.
   Approved FFI wrappers own foreign handles and resource cleanup; do not
   expose raw native state to domain code. Initialize heavy capabilities lazily.

A survey declaration belongs to the active relation, like panel keys.
`tabdat-execution` owns the column names per table and revalidates them on
use. `tabdat-stats` receives owned probability weights and opaque stratum
and PSU identifiers. It computes the one-stage linearized covariance without
depending on DuckDB. Survey summaries preserve the current estimator.
Survey linear, binary and Poisson regressions install an owned fit with its
original declaration, sample and design degrees of freedom. Its linearized covariance feeds
contrasts, adjusted Wald tests and the shared linear prediction routine
independently of the analytic-weight and cluster conventions. A survey GLM
retains its link and fit diagnostics. Logistic odds ratios are a display
transform. Hypotheses and covariance remain on the index scale.

Subset Anderson–Rubin inference borrows the retained 2SLS problem and
checks the original covariance mode in execution. The statistics crate
uses the same partial QR and minimum singular value as first-stage
diagnostics. Analytic inversion shares the quadratic interval solver
with joint projections. Dedicated result variants keep the asymptotic
subset reference and the joint F projection distinguishable.

Linear IV GMM retains the ordered regressor and instrument roles, complete
sample, two-step estimates and both covariance conventions in `LinearGmmFit`.
The original Chapter 22 command keeps its `ClusterGmm` variant and wire shape.
Both paths use the same QR score factors in `tabdat-stats`. Linear inference,
Hansen J and current-row profile limits use the fixed pilot weight. Named GMM
reports preserve those choices, retain the fixed objective when identified
with excess instruments, and copy the original sample. The author-updated
quantities are separate reporting fields for Chapter 22.

Linear panel snapshots use the axes of the retained covariance.
`panel.linear_cluster` records the actual multiplier on the unit sandwich.
The normalized FE intercept is a separate point when only slopes have
cluster uncertainty. Gaussian RE ML reports use the joint sandwich
for standard deviations and its coefficient block for the mean equation.

Each GEE result owns both covariance blocks. An optional `GeeCovariance`
records which one the user selected for postestimation. Execution borrows
the selected coefficients and full matrix from the current fit and calls
the shared normal contrast, Wald and pointwise prediction routines.
The response link comes from the retained model. A named report has
its own selector and cannot alter this choice.

`generate` accepts a bounded set of numeric functions. The data adapter
lowers each argument using the arithmetic type checks and creates a private
DuckDB projection for its `DOUBLE` result. A position column restores input
order after correlated expressions. Temporary names avoid existing and target
names. Only the final schema and row count pass through staging. Predicate and
`replace` expressions keep their independent admission rules.

## Data and execution flow

```text
Batch CLI / line session / future MCP transport
                   |
              shared parser
                   |
       typed command + Session
                   |
         execution coordinator
          /                \
   DuckDB data/I/O      pure statistics
          \                /
             typed results
                   |
         terminal / supported JSON
```

For SVG artifacts, execution additionally calls reporting's pure,
backend-independent SVG builders, then publishes the completed string through
I/O. The `qregplot` path passes an owned pointwise or finite-grid
quantile-slope band result. `tabdat-stats` computes the joint row or
whole-cluster pairs bootstrap, optional sup-t calibration and same-sample
OLS reference. For histogram kernel overlays, execution groups identical finite
values in DuckDB. The statistics crate uses these frequencies to compute a
bandwidth and density coordinates independently of the displayed bars.
For `bar`, DuckDB groups and orders native category keys before display
conversion. Reporting disambiguates label collisions and draws shares.
For `bayesplot`, reporting borrows the retained fit, groups original-scale
draws by parameter, and uses the statistics crate for chain autocorrelations.
This narrow execution → reporting edge does not call
terminal/JSON rendering, introduce backend dependencies into reporting, or
mutate data/model state. The shared execution path owns publication, so batch,
scripts and typed callers do not acquire competing artifact semantics. There is
no renderer framework or raster/font dependency.

For cross-validated linear fits, statistics owns the row permutation,
training-only solver state, validation scores and final refit. Reporting
formats the completed grid. I/O publishes it to the first available name
under `artifacts/` using the same sibling file mechanism as SVG. Execution
retains the chosen model only after successful publication.

Linear model state retains ordered design terms when source variables cannot
reconstruct the fitted columns by name alone. Execution expands those terms for
estimation and rebuilds them for current-row prediction. Binary fits also retain
interaction source values aligned to the estimation sample, which lets
post-estimation compute original-variable product-rule derivatives after active
data edits.

Future MCP transport, PNG/other visualization families, ReadStat, libgretl and
other native integrations may reuse the same boundaries but are **not** installed
production capabilities. Phase 1 prototypes demonstrate feasibility, not
platform/release certification.

## Architecture decisions: keep them proportional

- Avoid a second data engine, framework/plugin layer, or generic dispatcher unless
  measured user needs make it necessary.
- Prefer a simple module/private helper over a new crate or abstraction when
  the latter introduces more contracts than it removes.
- Use ADRs for *consequential* backend, FFI, serialization, packaging, or
  dependency choices, not ordinary implementation details.
- When a supported numerical, data or state contract changes, test the observable
  behavior; exact Python module organization and incidental diagnostics are
  not architectural invariants.

## References

- [Accepted Phase 2 topology and state decision](docs/adr/0022-domain-state-and-workspace-boundaries.md)
- [Phase 1 backend feasibility decision](docs/adr/0021-phase1-backend-and-linear-algebra-decisions.md)
- [Script/parser budget and fuzzing decision](docs/adr/0023-syntax-resource-budgets-and-fuzz-tooling.md)
- [Previous detailed architecture](https://github.com/SaehwanPark/tabdat-explore-rs/blob/333b97dd55524dbf5ce55fac510375df99e4649e/ARCHITECTURE.md)

Follow source/tests rather than stale architecture prose if a later implementation
has changed. Update the relevant row above when a boundary actually moves.

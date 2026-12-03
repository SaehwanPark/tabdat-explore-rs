# Difference GMM with timed covariate instruments

Select the instrument timing of each covariate in the differenced
equation. List the covariate as a regressor and declare it in one of
`predetermined(varlist)` or `endogenous(varlist)`. Regressors with
neither declaration are treated as strictly exogenous.

| Covariate timing | Instruments for the differenced equation at period t |
| --- | --- |
| Strictly exogenous | The current first difference |
| Predetermined | Observed levels from t − 1 back through the lag limit |
| Endogenous | Observed levels from t − 2 back through the lag limit |

The outcome's first instrument lag is set by `instlag(n)`. The common
`maxlag(n)` limit applies to the outcome and timed covariates. The
`collapse` option shares lag columns across equation periods. Without
it, lag columns carry both source variable and equation period. The
instrument matrix uses zeros for unavailable older levels. All retained
equations still require the current differenced regressors and an
eligible outcome instrument.

```text
xtabond y wage cap, id(firm) time(year) maxlag(5) collapse twostep robust predetermined(wage) endogenous(cap)
estat abond
estat overid
```

Run the independent EmplUK audit from the repository root with R and
`plm` installed.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/arellano-bond/verify_timing.py \
  target/debug/tabdat-explore-rs empluk-timing-audit
```

The audit compares two-step Windmeijer fits for predetermined wages,
endogenous wages, and jointly predetermined wages and endogenous capital.
Each fit uses the same 751 equations. The respective instrument counts
are 9, 8 and 13. The audit checks all 22,530 instrument values, the full
covariance matrices, and the Hansen and residual serial tests.

[Timing assumptions and moment conditions](https://www.stata.com/manuals/xtxtabond.pdf) ·
[plm reference manual](https://cran.r-project.org/web/packages/plm/refman/plm.html#pgmm)

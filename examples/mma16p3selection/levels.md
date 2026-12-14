# Original-scale expenditure under Gaussian selection

A log-spending prediction does not answer how many dollars to expect.
This example uses the RAND selection analyses in
[Cameron and Trivedi, MMA §16.6](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.do)
to compare two ways of returning to dollars. The [script](levels.td)
follows the authors' ML and two-step prediction sections and their
final comparison. It then computes the Gaussian model expectations.

## Reproduce

Follow the [original-file preparation](twopart.md#run-on-the-original-data)
through the checksum. Start with a fresh directory containing only
`randdata.dta`. The script invokes `twopart.td` and writes both
`rand_two_part.csv` and `rand_levels.csv`. Use `--json` in a separate
directory for the complete matrices and exact parameter estimates.

```sh
"$repo/target/debug/tabdat-explore-rs" --text -f "$ex/levels.td"
```

After either `heckman` fit, the three new point projections are

```text
predict positive_dollars, expcond
predict all_dollars, expall
predict latent_error_scale, sigma
```

The first two need the current outcome and selection regressors.
They do not check current participation or spending. A missing or
nonfinite required regressor gives NULL. `sigma` repeats the latent
error standard deviation without reading either design. No uncertainty
column is implied. An invalid target, an unrepresentable positive mean
or a conflicting option leaves the fit, existing columns and labels
unchanged.

## What the model implies

Write `L = m + V` for latent log spending with `m = Xβ`. Selection
`D = 1` occurs when `U > −q`, where `q = Zγ`. The disturbances are
jointly Gaussian with standard deviations 1 for U and σ for V,
and covariance λ = ρσ. Conditional on U = u, V has mean λu and
variance σ² − λ². The expected dollar contribution at u, multiplied
by the standard normal density, is

```text
exp(m + λu + (σ² − λ²)/2) φ(u) = exp(m + σ²/2) φ(u − λ).
```

Integrating from −q to infinity gives the two means.

| Option | Quantity | Value |
| --- | --- | --- |
| `expall` | E[D exp(L)] | exp(m + σ²/2) Φ(q + λ) |
| `expcond` | E[exp(L) given D = 1] | exp(m + σ²/2) Φ(q + λ) / Φ(q) |

All quantities condition on X and Z. Use `expall` when nonparticipants
contribute zero dollars. Both commands exponentiate the modeled outcome
explicitly. The software cannot tell whether a variable is a natural log.
For λ = 0 the conditional mean reduces to the ordinary lognormal mean.
The calculation uses log probabilities and a Mills ratio identity when
both CDFs are in the far left tail.

The original program instead exponentiates the **selected log mean**
`ycond` plus σ²/2. Selection changes the conditional distribution of
V, so the unconditional normal adjustment is generally approximate.
The script keeps this historical calculation under `pMEDposhml` and
`pMEDposh2s`, with the corresponding `pMEDall` columns multiplying
by selection probabilities. It follows the author's binary32 storage
after each generated value. The original `yexpected` gives E[D L],
which places a zero on the log scale and has no dollar interpretation.

## Year-2 results

All fits have the same 17 regressors and an intercept in each equation.
There are 4,281 positive spenders and 1,293 others. The two-part
model uses the residual mean square of the separate positive-case OLS.
The other rows use the scale of their own selection model.

| Method | Positive mean | All-person mean | Correlation with positive spending | Correlation with all spending |
| --- | ---: | ---: | ---: | ---: |
| Observed | 220.99 | 169.72 | — | — |
| Two-part | 183.46 | 140.97 | 0.1669 | 0.1772 |
| Joint ML, author calculation | 240.41 | 184.56 | 0.1617 | 0.1734 |
| Joint ML, Gaussian expectation | 206.29 | 158.39 | 0.1607 | 0.1731 |
| Two-step, author calculation | 185.00 | 142.14 | 0.1669 | 0.1772 |
| Two-step, Gaussian expectation | 183.42 | 140.93 | 0.1668 | 0.1773 |

Positive columns use the selected sample. All-person columns use all
5,574 records. Changing the retransformation lowers average predicted
spending by $26.16 under joint ML and $1.21 under two-step. The ML
fit has substantially stronger estimated dependence (ρ about 0.736,
versus 0.168). These are in-sample associations. No selection regressor
is excluded from the outcome equation. Identification depends on the
functional form and inference ignores dependence within households.

Two positive-spender correlation calls in the original sections 2A
and 2B use `pMEDpos2part` as the fourth column, despite using each
selection model's own dollar mean in the adjacent summary. The
script retains those calls for comparison. The table above uses
the models' own predictions as in section 4.

## Independent checks and historical differences

After fetching all [four author files](twopart.md#check-the-calculation),
run the following from any directory with the indicated variables.

```sh
python3 -B "$ex/check_levels.py" "$repo/target/debug/tabdat-explore-rs" "$work"
```

The [checker](check_levels.py) uses the original Stata data, validates all
retained identities and rechecks both selection designs and covariances.
The [R reference](reference_levels.R) starts from independent fits.
It integrates the conditional expectation over each selection shock,
then divides by the independent selection probability for the selected
mean. All 22,296 level projections agree with those 11,148 integrals
within $2.5e−10 on the verified run. The check allows 1e−9 absolute plus
1e−12 relative for optimizer differences, quadrature and decimal output.
It also checks the row identity `expall = pr × expcond`, both CSV files
across output modes and all 18 summary and correlation panels after
the two-part stage. The R code and Python checks are development tools.

Of the 276 numeric fields in the [printed comparisons](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.txt)
after the two-part section, 269 agree within half a displayed unit.
All correlation cells agree. Seven differences refer to four ML
extrema. The original data and independent fit produce the following
binary32 projections.

| Field | Statistic | Original position | Printed | Recomputed | Occurrences |
| --- | --- | ---: | ---: | ---: | ---: |
| `ystarhml` | Minimum | 19,829 | 0.9570364 | 0.957036734 | 1 |
| `pMEDposhml` | Minimum | 16,472 | 42.00053 | 42.0005226 | 2 |
| `pMEDallhml` | Minimum | 19,829 | 8.814864 | 8.81486320 | 2 |
| `pMEDallhml` | Maximum | 14,692 | 3503.564 | 3503.56348 | 2 |

The old log prints limited coefficient precision and ends after
12 iterations. Its full-precision ML solution is unavailable. The
checker pins each discrepant field and recomputed value. The cause
of these last-place differences is unresolved.

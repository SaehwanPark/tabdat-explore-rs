# Simultaneous equations on the Klein data

How much does the estimated response of consumption to profits differ from
that of investment? On the same 21 years, the difference is **0.138** with
one step and **0.521** after updating the covariance to convergence.
This is a useful sensitivity check. The small sample and weak first stages
make conventional p-values fragile.

These examples extend the linear IV and systems workflow with an external
benchmark from the [Stata reg3 manual](https://www.stata.com/manuals/rreg3.pdf).
They do not reproduce an MMA table. The source data remain with Stata Press.

## Run the examples

Build from the repository root. Each script reads the original Stata file,
checks unique years, fits a system, contrasts slopes, tests the indicated
slopes jointly and scores all rows. The regular CLI needs no R or Python.

```sh
cargo build --locked --release --bin tabdat-explore-rs
bin="$PWD/target/release/tabdat-explore-rs"
ex="$PWD/examples/klein-reg3"
work="$(mktemp -d)"
cd "$work"
curl -fLsS https://www.stata-press.com/data/r19/klein.dta -o klein.dta
shasum -a 256 klein.dta
for key in klein system iterated
do
  "$bin" --json -f "$ex/$key.td" > "$key.json"
done
"$bin" --json --help-topic reg3
```

The SHA-256 of [klein.dta](https://www.stata-press.com/data/r19/klein.dta)
is `7249a09f2d9fded554fae13dcaed79202d968eab6b8c3fd8e7ae50b742f2248a`.
Run the scripts with `--text` in a fresh directory with that file for the
equation reports. Each script writes a separate `*_native.csv`.

- [Two equations](klein.td) use 1920–1941. Consumption and private wages
  appear on both sides. Government wages, government expenditures and
  lagged capital instrument the endogenous regressors. There is an
  intercept in every equation and in the first stages.
- [Three equations](system.td) use 1921–1941. The file includes lagged
  capital, profits and total income. The last two lags are missing in 1920.
  All 294 design and year cells on these 21 rows agree exactly with the
  short-name [klein2 file](https://www.stata-press.com/data/r19/klein2.dta)
  after constructing the three lags. Additional endogenous regressors are
  total wages, profits and total income. Tax receipts, government wages and
  expenditures augment the four included instruments.
- [Iterated estimates](iterated.td) repeat the three-equation fit with
  `ireg3`. Inspect `data.iteration` in the third JSON line for convergence.

```text
reg3 (consump profits profits1 wagetot) (invest profits profits1 capital1) (wagepriv totinc totinc1 year), endog(wagetot profits totinc) exog(taxnetx wagegovt govt)
lincom consump__profits - invest__profits
test consump__profits invest__profits wagepriv__totinc
predict first, xb interval equation(consump)
predict error, residuals equation(invest)
```

| System | Contrast | SE | Two-sided p | Joint chi-square | df |
| --- | ---: | ---: | ---: | ---: | ---: |
| Two equations | 0.398668 | 0.323747 | 0.21817 | 54.88565 | 2 |
| Three equations | 0.137969 | 0.160359 | 0.38958 | 211.18661 | 3 |
| Three, iterated | 0.521042 | 0.225462 | 0.02083 | 222.91919 | 3 |

The first contrast subtracts the consumption slope in the private-wage
equation from the private-wage slope in the consumption equation. It
illustrates cross-equation inference. In the three-equation fits the
contrast holds the other predictors fixed. The joint tests set the two
contrasted slopes to zero and, in the larger system, also set the income
slope of the private-wage equation to zero. Each uses the full coefficient
covariance including the cross-equation blocks.

## Interpretation and checks

Use a common instrument matrix Z. Project endogenous predictors onto Z,
start with separate 2SLS estimates and compute the cross-products of the
**observed structural residuals** divided by N. The resulting matrix
weights a joint GLS fit with projected predictors. Iteration holds those
projections fixed and updates the covariance using actual predictors.
The reported RMSE and descriptive R-squared also use structural residuals.
An IV R-squared can be negative.

Each equation needs valid exclusions, relevance and full rank. In the
investment equation the excluded-instrument test for profits gives
F(5, 13) = 1.9345, p = 0.1566. A conventional F test cannot establish
validity. Weak instruments or a misspecified equation may distort inference
throughout the system. The model assumes independent rows with a common
error covariance. The annual example has no serial-correlation adjustment,
robust sandwich or weak-IV-robust test. Predictions evaluate the structural
index at observed predictors. Forecasting simultaneous outcomes would
require additional assumptions.

For a failure case, run `generate alias = 2 * govt` after loading the data.
Then `reg3 (consump wagepriv wagegovt) (wagepriv consump govt capital1), exog(alias)`
fails instrument rank and clears the previous estimates. A bad prediction
leaves both the data and the fit unchanged.

## Independent audit

Only the developer comparison needs R (tested with 4.6.2 and
`readstata13` 0.11.0) and Python 3.10 or newer. From the same work directory
and shell run

```sh
Rscript "$ex/replay.R"
python3 "$ex/check.py"
```

[The R calculation](reference.R) builds the full projection matrix, stacks
equations, forms the Kronecker precision factor and solves by dense QR.
It computes conventional F and Shea diagnostics, Wald tests and all
pointwise limits independently. TabDat uses column scaling and a small
equation covariance factor. [The comparison](check.py) checks 738 estimation
and test fields, including every entry of the joint covariance, and 880
current-row predictions including 30 missing cells. Different summation
orders and stopping rules motivate an error allowance of 1e-10 times
`1 + abs(reference)`. Tail probabilities get a separate relative limit of
1e-8. Observed maxima were 3.36e-12 and 1.44e-10 respectively.

The two one-step fits agree with all 144 checked values in examples 1
and 3 of the manual within half a displayed unit, with exact integer
counts. For the iterated system the manual reports 24 updates at
7.049e-7. TabDat requires both coefficient and covariance checks at
1e-12 and took 49 updates. R checked its coefficient step in original
units at 1e-12 after 48 updates. Compare the converged results to R.
Last-digit agreement with the earlier printed stopping point is not assumed.

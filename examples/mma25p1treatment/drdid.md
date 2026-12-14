# Adjusting earnings changes for baseline differences

The [raw contrast](did.md) compares the change in earnings of 185 NSW
participants and 2,490 PSID controls. The change difference is $2,326.51.
How sensitive is it to adjustment for differences in their starting points?

The [paired analysis](drdid.td) uses the same people, 1975 and 1978
earnings, and six baseline characteristics. These are age, schooling,
Black and Hispanic indicators, marital status and 1974 earnings.
This is an extension of MMA Table 25.4. The adjusted numbers below
are new estimates. Treatment status stays fixed in both years.
No post-treatment characteristic enters either nuisance regression.

| Adjustment | ATT in dollars | Unit influence SE | Normal 95% interval |
| --- | ---: | ---: | ---: |
| Outcome regression (OR) | 1,675.06 | 788.75 | 129.14 to 3,220.99 |
| Inverse probability weighting (IPW) | 3,328.25 | 823.03 | 1,715.14 to 4,941.35 |
| Augmented IPW (AIPW) | 3,270.26 | 848.93 | 1,606.38 to 4,934.13 |

The regression and weighting estimates differ by $1,653.19. Check
`estat drdid` before interpreting them. The fitted treatment probabilities
range from 3.66 × 10⁻¹⁸ to 0.902014. No control crosses the 0.995 cutoff,
yet **2,490 controls give an effective count of only 73.17**. The largest
individual control weight accounts for 3.65% of the total. The effective
count is the squared sum of weights divided by their sum of squares.
It describes concentration. It does not replace the count of people for
inference. A very small minimum score alone also cannot establish whether
comparable controls exist for the treated.

These observational estimates require conditional parallel untreated
trends, no anticipation, adequate overlap and independent units for this
inference. There is just one pre-treatment outcome date in the change.
The regression extrapolation and the concentration of control weights
deserve separate scrutiny. Neither agreement of IPW and AIPW nor the
extreme-score screen validates those assumptions.

## Run from the repository root

Use the [author data](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1)
and the [source contract](README.md). Run in an empty directory.

```sh
source_dir=/absolute/path/to/author-files
ex="$PWD/examples/mma25p1treatment"
app="$PWD/target/debug/tabdat-explore-rs"
cargo build --locked -p tabdat-explore-rs
cd "$(mktemp -d)"
python3 -B "$ex/prepare.py" "$source_dir/nswpsid.da1" nswpsid.csv
"$app" --text -f "$ex/drdid.td"
"$app" --json -f "$ex/drdid.td" > events
```

The application itself uses Rust and DuckDB. The following independent
checks require Python and base R. Use the same directory.

```sh
python3 -B "$ex/drdid_draws.py" 2675 200 10101
Rscript "$ex/drdid_reference.R" "$source_dir/nswpsid.da1"
python3 -B "$ex/check_drdid.py"
```

This compares 246 numbers including all 200 ordered AIPW refits.
For an additional check, append `bootstrap(200) seed(10101)` to the two
lines containing `method(or)` and `method(ipw)` in a local script copy.
Run that copy with `--json` to replace `events` in the scratch directory.
The same check now compares 656 numbers including 600 refits. On the
reference run the largest absolute difference was below 2 × 10⁻⁹.
The tolerance allows for IRLS convergence, numerical derivatives and CSV
precision. The minimum propensity has a separate relative check.

## Estimand and uncertainty

Write D for the treatment group and ΔY for 1978 minus 1975 earnings.
Fit a logit for D given the six baseline variables and an intercept.
Let w equal fitted odds p/(1−p) for controls with p below 0.995, zero
otherwise. Regress ΔY on the same baseline variables, including a constant,
in the untreated group. Let e be ΔY minus the fitted mean change.

- [OR](https://psantanna.com/DRDID/reference/reg_did_panel.html) averages e
  over the treated units.
- [IPW](https://psantanna.com/DRDID/reference/ipw_did_panel.html) computes
  Σ(D−w)ΔY / ΣD, without renormalizing control weights.
- [AIPW](https://psantanna.com/DRDID/reference/drdid_panel.html) subtracts
  Σwe / Σw from the treated mean e. This implementation uses logit maximum
  likelihood and ordinary least squares. Under the identifying assumptions
  with overlap and no active trimming, consistent specification of either
  nuisance model can suffice for consistency of the point estimate.
  See [Sant'Anna and Zhao](https://arxiv.org/abs/1812.01723).

The Rust analytic calculation differentiates the fitted nuisance equations
and normalizers with respect to unit mass. It treats trimming indicators as
locally fixed. Use caution near the cutoff. Center the unit influences,
take their population SD and divide by the square root of the pair count.
Both settings of `robust` use this variance.

The [independent R reference](drdid_reference.R) uses `glm.fit`,
`lm.wfit` and a numerical Jacobian of the stacked moment equations.
It checks derivatives by perturbing case weights and refitting for seven
original people and every synthetic case. To regenerate the 144-person
test fixture in a second empty directory, use
`python3 -B "$ex/drdid_draws.py" 144 49 1821` followed by
`Rscript "$ex/drdid_reference.R" --fixture`. Compare `pairs.csv`,
`influences.csv`, `reference.csv`, `diagnostics.csv` and `refits.csv`
with the [fixture](../../crates/tabdat-stats/tests/fixtures/drdid).

For the 200 **paired** AIPW refits, the reported scale is $822.02, the
interquartile range divided by the normal IQR. The ordinary sample SD
of refits is $823.83. The symmetric 95% interval is $1,620.82 to $4,919.70.
Its radius is the type-7 95th percentile of absolute deviations from
the original estimate. Resample people with replacement and re-estimate
both nuisance models for every draw. The
[separate index generator](drdid_draws.py) uses first appearance order
and the same specified random stream. The 200 draws illustrate
reproducibility. Check Monte Carlo precision before substantive use.

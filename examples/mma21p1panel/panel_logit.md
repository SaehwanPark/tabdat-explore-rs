# Conditional logit for disability status in the MOM panel

Does disability status vary with log hours, log wages, children and age
within a person? This is an extension using the [Chapter 21 source](manual_inventory.md#publisher-catalog-and-provenance).
The book's hours and wages replication has a [separate contract](README.md).
Hours and earnings can respond to disability. The example describes
associations and provides no evidence of strict exogeneity or causation.

## Run the analysis

Start with the unchanged `MOM.dat` from the author catalog. Use a fresh
working directory to keep the input, results and reference files separate.

```sh
source_dir=/absolute/path/to/author-files
ex="$PWD/examples/mma21p1panel"
app="$PWD/target/debug/tabdat-explore-rs"
cargo build --locked -p tabdat-explore-rs
cd "$(mktemp -d)"
sh "$ex/prepare.sh" "$source_dir/MOM.dat" MOM.csv
"$app" --json -f "$ex/panel_logit.td" > events
Rscript "$ex/panel_logit_reference.R" "$source_dir/MOM.dat"
python3 -B "$ex/check_panel_logit.py" "$source_dir/MOM.dat"
```

[The script](panel_logit.td) runs both covariance choices and exports
`panel_logit.csv` in input order. The last two commands are optional
development checks. The application uses Rust and DuckDB.

## Sample and interpretation

With `panel id year`, the 5,320 observations cover 532 people for ten
years each. The outcome `disab` is binary. All four predictors are numeric
and complete. For 418 people the outcome is always zero and for six it
is always one. The remaining 108 people contribute 1,080 observations
and 264 reported events. Each unit is conditioned on its own observed
total. Constant-outcome units have a single possible allocation and a
likelihood contribution of one.

| Predictor | Log odds coefficient | Information SE | Unit sandwich SE |
| --- | ---: | ---: | ---: |
| `lnhr` | −0.506183 | 0.248729 | 0.222410 |
| `lnwg` | 1.029397 | 0.439412 | 0.488523 |
| `kids` | −0.028360 | 0.138183 | 0.192156 |
| `ageh` | 0.163718 | 0.028973 | 0.044870 |

Both fits have conditional log likelihood −352.781127 and null log
likelihood −375.359039. The positive age slope is associated with later
years within person, holding the other regressors fixed. The design
cannot distinguish age from a common linear time trend.

## Likelihood and inference

For each person, let m be the number of successes among T observations.
The observed subset has weight exp(sum of x'b over successes). Divide by
the sum of these weights over all m-element subsets of the person's
observed periods. Conditioning cancels the unit intercept. The method
follows the conditional likelihood in the [Stata clogit methods](https://www.stata.com/manuals/rclogit.pdf)
and [xtlogit manual](https://www.stata.com/manuals/xtxtlogit.pdf).
The implementation accumulates log weights, means and covariances of
subset sums recursively. When failures are fewer, it uses the complementary
subset with reversed signs. Work is bounded by 40,000 candidate rows,
32 slopes and a sum of T min(m,T−m) (p+1)² of at most 20 million.

Only complete observations with finite predictors and a finite outcome
enter the conditional sample. The exact input outcome must be zero or
one on those rows. The within design is checked for rank after scaling
the columns by the norms of within-unit differences. Damped Newton steps
maximize the conditional likelihood. The maximum absolute score and full
Newton increment on that scale must both be at most 1e−10. Singular or
numerically degenerate curvature, failed line search or nonconvergence
stops the fit. A failed fit clears stale estimation.

The default covariance is the inverse conditional information V. With
`robust`, accumulate one full slope score s per informative unit and use
V (sum of s s') V' multiplied by G/(G−1) with G = 108. This option
requires at least two informative units. The normal z tests and two-sided
95% intervals assume many independent units. The sandwich changes
uncertainty and does not resolve violations of the conditional mean model.
No finite-sample t or likelihood-ratio reference is reported.

## Conditional predictions and verification

`predict slope_index, xb` uses the current predictors without a person
intercept. `predict conditional, pr` returns the conditional inclusion
probability at each current complete row, given the same declared keys
and the unit's **current** observed event count. `predict response_error, residuals` subtracts this probability from the current outcome. Dropping
or editing a row can change predictions on other rows of that person.
Missing or nonfinite required numeric values give NULL. Conditional
probabilities sum to each person's observed count and are exactly 0
or 1 for constant-outcome units. No unconditional forecast is available.

The [independent R reference](panel_logit_reference.R) reads raw `MOM.dat`
and fits [survival::clogit](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/clogit.html)
with exact ties, R 4.6.2 and survival 3.8-12. It also enumerates all
same-size subsets directly with `combn`, reconstructs both likelihoods,
the information matrix, the unit scores and the probabilities, and
cross-checks model covariance against R. No Stata covariance parity is
assumed. The [checker](check_panel_logit.py) verifies every original
row and column, 94 fit cells including both covariance matrices and
15,960 predictions. Maximum observed absolute errors were 5.69e−13
and 1.07e−14 respectively. A tolerance of 2e−9 allows for independent
optimizer stopping, CSV rounding and distribution tails. Each of 532
probability sums must agree within 1e−10.

Run `Rscript "$ex/panel_logit_reference.R" --fixture` in a separate fresh
directory to regenerate the [synthetic fixture](../../crates/tabdat-stats/tests/fixtures/panel_logit).
Its 54 interleaved units have one to eight periods. Tests cover 212
informative rows out of 243, matched-pair analytic values, unit offsets,
complementary outcomes, extreme predictions, separation, singular designs
and invalid samples. The CLI and runtime contracts also check current
outcome changes, precise decimal keys, failed predictions and script stops.

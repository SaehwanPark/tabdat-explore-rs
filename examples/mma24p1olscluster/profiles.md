# Comparing household profiles across communes and within communes

How much does fitted log medical spending differ between a five-person
farm household and a four-person nonfarm household at the same other
covariates? In the fixed-effects model the within-commune difference
is 0.0800 log points (95% CI −0.0416 to 0.2017). In the random-intercept
ML model the population difference is 0.1097 (commune sandwich 95% CI
0.0156 to 0.2037). The estimates use different sources of variation.

This [extension](profiles.td) uses the design of Cameron and Trivedi
(2005), §24.7, [Table 24.4](household_comparisons.md). It adds contrasts
and pointwise limits to the original-data analysis. It leaves the historical
ML standard error discrepancy open.

## Reproduce the eight fits

Save [vietnam_ex1.dta](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.dta)
in a fresh directory. From the repository root, adjust the directory and run

```sh
cargo build --locked --release
root=$PWD
cd /path/to/households
ex=$root/examples/mma24p1olscluster
bin=$root/target/release/tabdat-explore-rs
"$bin" --text -f "$ex/prepare_profiles.td"
"$bin" --json -f "$ex/profiles.td" > events
```

The [preparation](prepare_profiles.td) preserves original row order and
stored precision in `vietnam.csv`. The analysis writes `panel_profiles.csv`.
For terminal reports switch the second invocation to `--text` in another
directory containing the input CSV. Each fit starts from all 5,999 rows.
The 993 missing outcomes leave 5,006 households in 194 communes, with
1 to 39 complete cases per commune. Both observed zeros stay. In
`panel commune source_row`, the second key identifies a household within
the commune. It has no time interpretation.

Here is the final comparison, starting from `vietnam.csv`.

```text
use vietnam.csv
panel commune source_row
xtreg lnexp12m lnhhexp age sex hhsize farm educ, mle cluster(commune)
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict mlunit, xb interval level(90)
predict mlunit_se, stdp
```

The first `lincom` sets log total spending to 9.3, age to 45, sex code to
1, household size to 5, farm status to 1 and education code to 4. These
codes enter numerically as in the source design. The second contrast
changes size and farm status together. `test farm hhsize` tests both slopes
against zero. `test lnhhexp = 1` tests a unit log spending slope.

| Estimator | Export prefix | Profile | SE | Difference | SE | Joint statistic | Joint p |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Between, classical | `between` | 6.22122 | .10749 | .62257 | .20513 | F 5.18727 | .00642 |
| Between, HC1 | `hc1` | 6.22122 | .09897 | .62257 | .23440 | F 3.60869 | .02899 |
| Classical FE | `withinfit` | 6.20355 | .03675 | .08002 | .06205 | F .96590 | .38072 |
| Swamy–Arora GLS | `swar` | 6.19443 | .04590 | .11177 | .05463 | χ² 5.11656 | .07744 |
| GLS, unit sandwich | `swarunit` | 6.19443 | .04544 | .11177 | .04873 | χ² 5.69087 | .05811 |
| Equal-group GLS | `equal` | 6.19313 | .04772 | .10868 | .05509 | χ² 4.73425 | .09375 |
| Gaussian ML | `ml` | 6.19355 | .04709 | .10968 | .05498 | χ² 4.84369 | .08876 |
| ML, unit sandwich | `mlunit` | 6.19355 | .04550 | .10968 | .04798 | χ² 5.63543 | .05974 |

## Reading the comparisons

- Between regresses 194 equally weighted commune means on mean covariates.
  The farm regressor here is a proportion. A change of one spans an entire
  share from zero to one, so a household-sized comparison can extrapolate
  far beyond observed means. Do not interpret the larger between slope
  combination as a within-commune effect. Both covariance choices use
  t and F with 187 denominator df.
- FE estimates slopes within communes. Its reported profile includes the
  normalized common intercept under an observation-weighted zero sum of
  unit deviations. Classical t and F use 4,806 denominator df. Estimation
  conditions on the retained units. A unit-cluster FE fit lacks the
  common-intercept covariance required by `xb interval` and `stdp`.
- RE assumes the random intercept is exogenous to X. See the
  [Swamy–Arora](household_re_gls.md), [equal-group](household_equal_group_re.md)
  and [marginal ML](household_re_ml.md) calculations. RE uses normal limits
  and Wald chi-square with one df per restriction. Clustered GLS uses the
  transformed scores with `G/(G-1) * (N-1)/(N-K)`. Clustered ML uses the
  joint unit likelihood scores with `G/(G-1)`. ML uses the beta block of
  the selected full joint covariance including variance parameters. Here
  G = 194, N = 5,006 and K = 7. Inference assumes many independent units.

These are conditional associations. Differences across fitted models have
no joint test here. The two-slope test differs from testing the sum of the
two slopes. In the last row the joint p-value is .05974 and the sum has
p = .02225. Neither comparison establishes causation.

For each current row, the prefix gives `xb` and `_se` gives
`sqrt(x' V x)`. The `_lower` and `_upper` columns give pointwise 90%
confidence limits for the common or population profile. They exclude
individual commune effects and future errors. Missing outcomes do not
prevent prediction. Missing or nonfinite X yields NULL. No group key
is required for these predictions. Singular restrictions, target-name
conflicts and unavailable covariance fail without publishing partial output.

## Independent checks

From the data directory use R 4.6.2 with foreign 0.8.92, plm 2.6.7 and
nlme 3.1.171, plus Python 3.10 or newer with its standard library.

```sh
Rscript "$ex/profiles_reference.R" vietnam_ex1.dta ref
python3 -B "$ex/check_profiles.py" events panel_profiles.csv ref
```

The [reference](profiles_reference.R) uses QR on commune means and a
constrained full-dummy design, [plm unit covariance](https://rdrr.io/cran/plm/man/vcovHC.plm.html),
the [equal-group reference](household_re_gls_reference.R), and the
[nlme and profile ML check](household_re_ml_reference.R). It calculates ML
unit scores with a dense inverse for each commune. The [checker](check_profiles.py)
covers 576 fit and restriction values plus 191,968 estimates, standard
errors and endpoints. The largest scaled difference was below 5.90e−12
and the largest relative p-value difference below 1.66e−10. Gates of
1e−10 times `max(1, abs(reference))` and 1e−8 relative on tails with a
1e−300 denominator floor allow for different matrix decompositions and
likelihood solutions. All source values match exactly. A separate native
Session comparison verified each ordered retained index against R.

The [CLI test](../../tests/cli_panel_inference_contract.rs) uses the existing
[180-row control](../../tests/fixtures/mma24_household_re/interior_input.csv)
and checks 6,336 values. Give that CSV to the same R script to reproduce
the control in a fresh directory. All production commands run in Rust.

# Chapter 19 Weibull regressions with inverse-Gaussian frailty

The three frailty columns in the Table 19.3 author program use 3,343
displaced-worker spells and the same 40 predictors and intercept as
the [ordinary Weibull fits](weibull.md). Each model treats a different
re-employment status as an event. All competing exits contribute exposure
through their observed times.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)

| Event | Failures | Shape | Frailty variance | Log-time log likelihood |
| --- | ---: | ---: | ---: | ---: |
| Full-time re-employment | 1,073 | 1.752716 | 6.376987 | −2616.321602 |
| Part-time re-employment | 339 | 1.649430 | 18.116373 | −1230.164323 |
| Re-employment with unknown full-/part-time status | 574 | 1.785282 | 9.607925 | −1696.845583 |

The fit uses a separate mean-one inverse-Gaussian frailty draw for each
spell. Given that draw `u`, the cumulative hazard is `u H`, where
`H = exp(xβ) t^p`. Integrating over frailty with variance `θ` gives cumulative
hazard `2 H / (1 + sqrt(1 + 2 θ H))`. The marginal survivor is its negative
exponential. The marginal hazard is `p H / (t sqrt(1 + 2 θ H))`.
The fit uses the marginal density at each event and the marginal survivor at
each non-event. The reported log-time likelihood adds `sum(d * log(t))`.
[Stata methods and formulas](https://www.stata.com/manuals/ststreg.pdf)

`streg time xvars, failure(event) dist(weibull) frailty(invgauss)` jointly
estimates coefficients, log shape and log variance. Inference uses the
inverse observed information or, with `robust`, the independent-spell
sandwich with multiplier `N/(N-1)`. The variance interval exponentiates
the two log-scale Wald limits. The slope-only null refits the ancillary
parameters on the same sample. The slope LR p-value requires model-based
inference and an interior null variance. Full-model estimation requires a
regular positive variance.

`predict ..., xb` reports the conditional PH index. `hazard`, `cumhaz` and
`survival` evaluate the marginal cause-specific quantities at current
predictors and times. The survivor describes the fitted cause-specific
process under independent external censoring.

With `duration.csv` from the [Chapter 17 converter](../mma17p4duration/prepare.R),
run `tabdat-explore-rs --text -f /path/to/examples/mma19p1comprisks/weibull_frailty.td`
from a fresh directory containing that file. The script exports all source
keys and twelve predictions per spell to
`competing_weibull_frailty_predictions.csv`.

For independent verification, use R with `foreign` and `survival` and the same
pinned author files as the [Chapter 19 Cox audit](README.md#run).

```sh
python3 examples/mma19p1comprisks/verify_weibull_frailty.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-output
```

The independent R audit checks 12,741 fitted quantities, including all
11,094 model-based and robust covariance entries, and 40,116 predictions.
BFGS estimates the R likelihood, and Richardson-extrapolated score
differences supply the full observed information. Comparisons use relative
tolerance `1e-8` for probabilities and positive hazards, with an absolute
floor of `1e-300`. Other fields use `1e-9 + 1e-8 * abs(reference)`. Both
covariance methods and both report modes produce byte-identical predictions.

All 48 compact author table cells match their displayed precision. Across
the detailed and compact author output, 547 of 879 quantities match at
displayed precision. The 332 detailed differences are at most
`2.69e-4` absolute. Separate controls verify the ordinary Weibull limit,
failure at a zero-variance boundary, stale-fit invalidation, and preservation
of an occupied export file.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.txt)

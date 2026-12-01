# Joint inference for the Chapter 27 completed-data fits

Add the `joint` flag to the `mi gaussian` line in either the [linear example](normal_mi.md)
or the [logit example](../mma27p3milogit/README.md). The terminal reports the
pooled estimates, covariance matrices and joint slope test. In JSON they
are in the `joint` field of `GaussianImputationResult`. The completed and
estimate tables retain their existing schemas and ordering.

```text
mi gaussian y x1missing x2missing, id(source_row) seed(1401) imputations(10) burnin(500) thin(1000) into(mi_completed mi_estimates) joint
```

For each of the `m` fits, let `Qj` be its vector of coefficients and `Uj` its
model-based covariance. In intercept and predictor order, the report contains
`Qbar=mean(Qj)`, `W=mean(Uj)`, `B=cov(Qj)` with denominator `m-1`, and
`T=W+(1+1/m)*B`. Named rows and columns identify all three matrices.

The D1 joint null sets both named slopes to zero and leaves the intercept
unrestricted. Write `b`, `W2` and `B2` for the pooled slopes and their two
covariance blocks. D1 uses the average relative variance increase
`r=(1+1/m)*trace(B2*inverse(W2))/2`. Its statistic is the quadratic form
`b' * inverse((1+r)*W2) * b / 2`. The F reference uses numerator DF 2 and
the large-complete-data denominator adjustment. With `a=2*(m-1)`, the
denominator DF is `4+(a-4)*(1+(1-2/a)/r)^2` when `a>4` and
`0.75*a*(1+1/r)^2` otherwise. Zero relative increase gives the chi-square
limit with 2 DF for twice the statistic, and an infinite denominator DF
is represented by NULL in JSON.
[Li, Raghunathan and Rubin (1991)](https://doi.org/10.1080/01621459.1991.10475152)
[mitml D1 documentation](https://search.r-project.org/CRAN/refmans/mitml/html/testModels.html)

D1 uses the common relative increase approximation in the two-slope
space. The separate marginal Barnard–Rubin report also uses the supplied
finite complete-data DF. Its intervals and the D1 test have different
reference conventions. A singular or unresolved complete-data covariance
stops generation before the named tables are published.

| Case | D1 F statistic | Denominator DF | Upper-tail p |
| --- | ---: | ---: | ---: |
| Linear 1 | 144.234749 | 661.239957 | 1.038e-52 |
| Logit 1 | 60.072395 | 463.821136 | 6.315e-24 |

Run the [eight-case verifier](imputation_cases.md) with the extra flag to
exercise the terminal and JSON reports and the independent Base R fits.

```sh
python3 examples/mma27p1milinear/verify_cases.py target/debug/tabdat-explore-rs /path/to/sources /path/to/new/verification --joint
```

The joint audit compares 280 numerical fields across the eight source cases,
including all 216 covariance cells. The maximum scaled error is `4.31e-11`.
The small-imputation F branch, the zero slope-between limit with between
intercept variance, and an unresolved covariance have separate controls.
The current test covers the two-slope null with a large-complete-data
reference. General restrictions and finite-complete-data joint adjustments
remain open.

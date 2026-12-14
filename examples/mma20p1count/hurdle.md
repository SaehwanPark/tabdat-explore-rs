# Any doctor visit and the number of visits

What changes when all zeros are modeled by a single participation
equation? This [RAND](README.md) analysis extends Cameron and Trivedi
(2005), §20.3, Table 20.5. It keeps the count predictors and uses the
same second set of predictors as the [ZIP and ZINB2 comparison](zero_inflated.md).
The authors' program fits ordinary Poisson and NB2. The hurdle results
below are additional estimates. Table 20.6 remains unresolved.

## Run

Save the authors' [randdata.dta](https://cameron.econ.ucdavis.edu/mmabook/randdata.dta)
in an empty directory. Run the [full script](hurdle.td) from there. Use
a separate directory for a second run because it writes a CSV.

```sh
cargo build --locked --release
root=$PWD
cd /path/to/rand
"$root/target/release/tabdat-explore-rs" --json -f "$root/examples/mma20p1count/hurdle.td" > events
```

The script projects `mdvis` as `y` and `zper` as `person` at the stored
precision. It verifies unique person-year keys and fits six models. Here
is the final one with selected predictions after that projection.

```text
hurdle y logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black, positive(logc idp physlm female child) nb2 cluster(person)
estat gof
predict any_visit, pr
predict size_given_visit, positive
predict expected, n
predict no_visit, pmf(0)
```

Of 20,190 original records, positions 9746, 10153, 10400 and 10859
lack `educdec`. The export retains them with missing predictions.
The sample contains 20,186 person-years for 5,908 people. There are
13,878 positive counts, 6,308 zeros and 57,746 visits with maximum 77.
The model has two intercepts and no offset, exposure or weights.

## Reading the two equations

The logit gives p = P(Y>0). Only the 13,878 positive counts identify
the count parameters. Let f be Poisson or NB2 with mean mu = exp(X beta)
and variance mu + alpha*mu² before truncation. Poisson fixes alpha at
zero. With d = 1−f(0), positive k has unconditional probability p*f(k)/d.
Zero has probability 1−p. `predict ..., xb` gives log(mu). The positive
conditional mean is mu/d. The unconditional mean M is p*mu/d and the
variance is M*(1+(1+alpha)*mu−M). See the
[pscl hurdle specification](https://search.r-project.org/CRAN/refmans/pscl/html/hurdle.html)
and [Zeileis, Kleiber and Jackman](https://www.jstatsoft.org/article/view/v027i08).

| Quantity | Hurdle Poisson | Hurdle NB2 |
| --- | ---: | ---: |
| Joint parameters | 24 | 25 |
| Log likelihood | −54,661.7359 | −43,285.9565 |
| Two-intercept log likelihood | −57,315.5030 | −44,121.0253 |
| Pseudo R² | 0.046301 | 0.018927 |
| AIC | 109,371.4718 | 86,621.9130 |
| BIC | 109,561.3776 | 86,819.7317 |
| Expected zeros | 6,308 | 6,308 |
| Mean fitted P(Y>0) | 0.687506 | 0.687506 |
| Mean of fitted E[Y given Y>0] | 3.959073 | 3.961647 |
| Mean fitted visits | 2.777125 | 2.779619 |
| Mean fitted P(Y≤2) | 0.499664 | 0.648970 |
| Pearson sum | 59,668.8801 | 26,206.3503 |
| Positive logit `logc` (person-cluster SE) | −0.149358 (0.011368) | −0.149358 (0.011368) |
| Count `logc` (person-cluster SE) | −0.003637 (0.022058) | −0.001680 (0.028971) |

All fitted averages use the full estimation sample, including the mean
of the positive conditional means. The logit intercept score forces the
fitted and observed numbers of zeros to agree. Both fits share the same
logit. Higher `logc` is associated with a lower probability of a visit.
Its count slope describes the log mean **before** truncation. To contrast
expected visits, change `logc` in both equations and average the resulting
rowwise products. The NB2 fit has alpha = 1.683970 and a smaller Pearson
sum. The Pearson sum is descriptive. The likelihood criteria describe
working count laws on repeated observations.

## Uncertainty and limits

Observed information is block diagonal between participation and the
positive counts. NB2 estimates log dispersion jointly with its slopes.
The model-based fit inverts this information. `robust` uses independent
row scores and N/(N−1). `cluster(person)` uses person sums and G/(G−1)
with G=5,908. Both sandwiches keep cross-equation terms. Normal z tests
and 95% intervals assume independent sampling units in large samples.
The test for `lnalpha` uses alpha one as its null. No test for a boundary
at alpha zero is implied. Clustering by person does not address dependence
across people in the same household or site.

Two deterministic starts seek a checked interior local maximum. Both
converged here. No global guarantee is made. Missing keys on retained rows,
rank failure on positive counts, separation and unrepresentable moments
can prevent estimation or prediction. The retained diagnostics survive
prediction on changed rows. Failed predictions leave the table unchanged.
See `help hurdle` for model limits.

## Independent reproduction

Use a development installation of R with `foreign`, `pscl` and `numDeriv`,
plus Python 3.10 or later for comparison. Run from the repository root.

```sh
run=/path/to/rand
ref=$(mktemp -d)
Rscript examples/mma20p1count/hurdle_reference.R "$run/randdata.dta" "$ref"
python3 examples/mma20p1count/check_zero_inflated.py --hurdle "$run" "$ref"
```

The [reference](hurdle_reference.R) reads the Stata source separately
and uses [pscl fits and numerical score refinement](../../crates/tabdat-stats/tests/fixtures/hurdle/reference.R).
It checks the likelihood against pscl, positive information, gradient
residuals and two Richardson step sizes. The [checker](check_zero_inflated.py)
pins the input SHA-256, verifies 423,990 projected source fields in order
and compares 4,504 fit and diagnostic values, including all 3,603 covariance
cells. It checks 363,348 predictions across both laws, missing rows, zero
complements and the conditional-mean identity. Integer fields are exact.
The bound 1e−8 + 1e−11 times absolute reference size allows numerical
differentiation error and summation of 20,186 log probabilities. Normal
tails use 2e−6 relative plus 1e−300 to keep tiny probabilities informative.
Maximum absolute covariance and prediction differences were 5.51e−13
and 9.15e−14 or less under R 4.6.2, pscl 1.5.9 and numDeriv 2016.8-1.1.

The 480-row [synthetic checks](../../crates/tabdat-stats/tests/zero_inflated.rs)
also cover removal of both intercepts, row likelihood derivatives,
positive-sample rank failure and the absence of a finite interior fit.

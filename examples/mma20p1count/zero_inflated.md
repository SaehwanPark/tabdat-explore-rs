# Zero-inflated doctor visits

Can a zero visit count arise from a separate process as well as the count
distribution? Fit ZIP and ZINB2 with the same two equations. This extends the
[RAND example](README.md) from Cameron and Trivedi (2005), §20.3, Table 20.5.
The historical program fits Poisson and NB2. The inflation equation here is
a separate specification for sensitivity analysis. Table 20.6 remains open.

## Run

Save the authors' [randdata.dta](https://cameron.econ.ucdavis.edu/mmabook/randdata.dta)
in an empty directory. Build from the repository root and run the full
[script](zero_inflated.td) from that directory.

```sh
cargo build --locked --release
root=$PWD
cd /path/to/rand
"$root/target/release/tabdat-explore-rs" --json -f "$root/examples/mma20p1count/zero_inflated.td" > events
```

Use `--text` in a second fresh directory for terminal output.
`zero_inflated_predictions.csv` includes the projected inputs in source order
and eight predictions per model. Existing files are never overwritten.
For a smaller interactive specification on the projected data, try

```text
zip y logc idp physlm female child, inflate(logc idp physlm female child) cluster(person)
estat gof
predict expected, n
predict structural, pr
predict zero, pmf(0)
predict pearson_residual, pearson
```

This short version retains all 20,190 rows because it omits `educdec`.
The figures below use the **full** script. It opens the original Stata file
at stored precision. Source positions 9746, 10153, 10400 and 10859 have
missing `educdec`. They stay in the export with missing predictions. The
joint sample has 20,186 person-years from 5,908 people over five years.
There are 57,746 visits, 6,308 zero counts and a maximum of 77.

- The count outcome `y` is `mdvis`. Both log means use an intercept and
  `logc idp lpi fmde physlm disea hlthg hlthf hlthp linc lfam educdec xage female child fchild black`.
- A logit for the probability of membership in the structural-zero component
  uses an intercept and `logc idp physlm female child`. The shared regressors
  have separate coefficients in each equation. The smaller inflation design
  examines the role of cost sharing, limitations and demographics.
- No weights, exposure, offsets or additional exclusions enter. `person` is
  the original `zper` key. Independent-row fits are comparisons. The main
  uncertainty calculation sums the complete scores within each person.

## Results

| Quantity | ZIP | ZINB2 |
| --- | ---: | ---: |
| Joint parameters | 24 | 25 |
| Log likelihood | −54,434.7795 | −42,716.0360 |
| AIC | 108,917.5590 | 85,482.0719 |
| BIC | 109,107.4649 | 85,679.8906 |
| Expected zeros | 6,148.9547 | 6,501.5158 |
| Mean structural-zero probability | 0.277325 | 0.029699 |
| Mean observed-zero probability | 0.304615 | 0.322080 |
| Mean fitted visits | 2.779432 | 2.873368 |
| Pearson sum | 61,165.2896 | 29,554.6063 |
| Count `logc` coefficient (person-cluster SE) | −0.005318 (0.022650) | 0.004121 (0.026315) |
| Inflation `logc` coefficient (person-cluster SE) | 0.140306 (0.012906) | 3.445108 (1.601544) |

The zero probabilities are similar while the estimated structural shares
differ sharply. NB2 admits extra count variation through `alpha = 1.116224`.
Structural membership is latent. The data alone do not identify which
households or people would always have zero visits. The `logc` coefficients
belong to separate component equations. An overall mean comparison must
change that predictor in both equations. A lower AIC or BIC here describes
the working likelihood, with neither a formal boundary test nor a guarantee
of a correct panel model.

## Statistical contract

With `pi = logistic(Z gamma)`, `q = 1-pi`, `mu = exp(X beta)` and count
PMF `f`, zero has mass `pi+q*f(0)`. Positive k has mass `q*f(k)`. The
mean is `q*mu` and variance is `q*mu*(1+mu*(pi+alpha))`, using alpha zero
for ZIP. For NB2 the count variance is `mu+alpha*mu^2`. Internally
`lnalpha = log(alpha)` is the final parameter. Its z test uses alpha one
as the null. See [Zeileis, Kleiber and Jackman](https://www.jstatsoft.org/article/view/v027i08)
and the [ZIP](https://www.stata.com/manuals/rzip.pdf) and
[ZINB](https://www.stata.com/manuals/rzinb.pdf) likelihood descriptions.

Joint observed information includes uncertainty about the source of each
observed zero. Use its inverse for model-based covariance. `robust` uses
the independent row score sandwich multiplied by N/(N−1). `cluster(person)`
uses the full grouped scores multiplied by G/(G−1), assuming many independent
people. All three choices report asymptotic normal tests and 95% intervals.
Changing covariance cannot repair an incorrectly specified mixture.

The optimizer compares two deterministic starts and seeks an interior local
maximum. Both starts converged on each full design. This provides no global
guarantee. The scaled score must be at most 1e−10 and the undamped Newton
step at most 1e−9 in maximum norm. The final joint observed information must
be positive definite. Invalid counts, deficient equations, separation or
weak identification can stop estimation. `noconstant` removes both intercepts.
A missing key on a complete row fails clustered estimation. See `help zip`
and `help zinb` for size and numerical limits.

`estat gof` reports the retained log likelihood, a separate two-intercept
null, pseudo R², the Pearson sum, information criteria, sample size and
observed and fitted zero totals. The Pearson sum uses the mixture variance.
There is no chi-square reference here. The constant ZIP log likelihood
is −57,315.5030. The constant ZINB2 fit has no accepted interior solution.
At zero structural probability its profile right score is about −817.15,
consistent with a boundary fit. Its null and pseudo R² are unavailable.

`predict` uses both current predictor sets with retained coefficients. `xb`
gives the count-component log mean, `n` the mixture mean, `pr` structural
probability and `pmf(0)` total zero probability. Fixed `pmf(k)` and
`cdf(k)` include both processes. `residuals` is observed minus mixture mean,
and `pearson` scales it by the fitted mixture standard deviation.
Missing/nonfinite required values propagate to NULL. Impossible present
counts, unrepresentable moments and collisions fail atomically. A failed
new fit clears prior inference. Prediction failure leaves inference intact.

## Independent checks

From the same directory, with R `foreign`, `MASS`, `pscl` and `numDeriv`
installed for development, create a new reference directory.

```sh
Rscript "$root/examples/mma20p1count/zero_inflated_reference.R" randdata.dta reference
python3 -B "$root/examples/mma20p1count/check_zero_inflated.py" . reference
```

The [source and output checker](check_zero_inflated.py) pins the file hash.
The [reference](zero_inflated_reference.R) uses the independent Stata reader,
[pscl regression and direct covariance calculations](../../crates/tabdat-stats/tests/fixtures/zero_inflated/reference.R).
R 4.6.2, pscl 1.5.9 and numDeriv 2016.8-1.1 were used for verification.
The reference refines both package fits with numerical derivatives of the
joint score. It uses digamma and trigamma derivatives for NB2 information,
checks the full information matrix against Richardson differences at two
RMS-scaled steps, then forms the three covariances. Scaling avoids cancellation
when a fitted slope is near zero. The largest parameter refinements were
1.78e−8 for ZIP and 1.33e−6 for ZINB2.

All 423,990 projected input cells matched including positions and missingness.
The 4,502 statistic checks include 3,603 covariance entries, with maximum
absolute covariance differences below 1.6e−12 and 4.5e−10 respectively.
All 322,976 finite predictions agreed to within 1.14e−9. The other 64 cells
were missing as expected. Text and JSON produced identical CSVs.
Numerical checks allow 1e−8 absolute plus 1e−11 relative for different
solvers, summation order and dispersion derivatives. For small normal tails
the test uses 2e−6 relative plus 1e−300 absolute. IDs, counts and source
values require equality.

A separate 480-row synthetic fixture checks both intercept conventions, 60
noncontiguous groups, 802 statistical quantities and 320 predictions.
The R and Python checks add no dependencies to normal operation.

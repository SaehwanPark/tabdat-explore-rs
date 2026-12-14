# Does the spacing between imputations matter?

The last four columns of Tables 27.2–27.6 (pp. 936–939) change the number
of MCMC sweeps **between** saved datasets. The
[linear](https://cameron.econ.ucdavis.edu/mmabook/mma27p2milinear.sas)
and [logit](https://cameron.econ.ucdavis.edu/mmabook/mma27p4milogit.sas)
programs keep ten imputations per fit, seed 1401 and 500 burn-in sweeps.
For the complete, listwise and single-fill comparisons, see the
[simulation replay](replay.md).

## Try one case

Run from the repository root. The analysis needs TabDat, the source file
and the shell preparation step. Use a fresh directory for each run.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma27p1milinear"
bin="$PWD/target/release/tabdat-explore-rs"
base=https://cameron.econ.ucdavis.edu/mmabook
work=$(mktemp -d)
echo "$work"
cd "$work"
curl -fsSL "$base/mma27linear1.asc" -o input.asc
sh "$p/prepare.sh" input.asc missing.csv
"$bin" --text -f "$p/spacing_ols.td" > results.txt
cat spacing_comparison.csv
```

For binary responses, use `mma27logit1.asc` and [spacing_logit.td](spacing_logit.td).
Both it and [spacing_ols.td](spacing_ols.td) start from the same observed
data for each spacing and call [compare_spacings.td](compare_spacings.td).
Both accept `--json`. Existing exports stop the script. Earlier successful
exports remain available.

1. `completed10.csv`, `completed1000.csv`, `completed5000.csv` and
   `completed10000.csv` identify every completed row by imputation and
   source key. Each contains 10,000 rows.
2. `spacing_estimates.csv` gives each estimate and standard error, including
   the intercept, with the sweep that generated its data. The four last
   sweeps are 591, 9,501, 45,501 and 90,501.
3. `spacing_comparison.csv` reports the mean of the ten estimates, the mean
   squared SE `W`, the sample variance of the estimates `B`, total variance
   `T = W + 1.1 B`, pooled SE `sqrt(T)` and the signed estimate change from
   spacing 10. Fit OLS with residual DF 997 or event-1 logit with inverse
   Fisher information. Interpret logit changes on the log-odds scale.
   See [joint inference](joint_inference.md) for covariance and D1, and
   [marginal pooling](imputation_cases.md) for degrees of freedom.

## How much changed?

The [joint-normal model](normal_mi.md) starts from complete cases and draws
predictors conditional on observed values, including `y`. For logit the
[imputation model](../mma27p3milogit/README.md) treats the binary outcome as
numeric. The missingness and conditional distribution assumptions matter.
Each row gives the largest absolute change from spacing 10 across all
three coefficients and the three other spacings. The SE maximum is
computed separately.

| Input | Table | Estimate | SE |
| --- | --- | ---: | ---: |
| linear1 | 27.2 | 0.040487 | 0.005445 |
| linear2 | 27.3 | 0.042558 | 0.012679 |
| linear3 | 27.4 original heading, 10% | 0.028156 | 0.005685 |
| linear4 | 27.4 corrected, 25% | 0.037039 | 0.011309 |
| logit1 | 27.5 | 0.041381 | 0.012974 |
| logit2 | Additional | 0.040220 | 0.023392 |
| logit3 | Additional | 0.028485 | 0.010889 |
| logit4 | 27.6 | 0.034229 | 0.012942 |

Every run on one input restarts the same stream. The first save uses
sweep 501. Sweep 5,501 occurs in both the 1,000 and 5,000 schedules.
Only 32 of 40 saves are distinct. Comparing these correlated results
cannot establish stationarity or identify an optimal spacing. For a
separate multichain check use [chain diagnostics](chain_diagnostics.md).

## Which historical results can we check?

Both [linear](https://cameron.econ.ucdavis.edu/mmabook/mma27p2milinear.lst)
and [logit](https://cameron.econ.ucdavis.edu/mmabook/mma27p4milogit.lst)
listings use case 1 at spacing 1,000. SAS starts at the EM posterior mode
and uses its own random stream. The largest absolute native differences
from the printed pooled estimate and SE are 0.020562 and 0.009262 for OLS,
0.010947 and 0.001584 for logit.

[The listing check](check_listings.py) bounds each of the ten printed
coefficients and SEs by half a unit in its last decimal place. For `B`, sum
squared pairwise differences divided by 90, taking account of both endpoint
errors. All 42 printed means, minima, maxima, SEs and three variance terms
are individually compatible with these bounds after output rounding.
The bounds need not be jointly attainable.

The public programs warn that the book used different data seeds. Against
the 2005 printing, the following are mean absolute differences over 12
cells per column here (three parameters times four spacings). The
[authors' correction for Table 27.4](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
specifies case 4 (25%). Case 3 checks sensitivity to the earlier heading.
None of the 60 primary estimates agree at three decimals. Twelve
of 60 SEs do. Use the independent calculations below to assess numerical
accuracy.

| Table | Input | Estimate | SE |
| --- | --- | ---: | ---: |
| 27.2 | linear1 | 0.098278 | 0.004247 |
| 27.3 | linear2 | 0.096401 | 0.008999 |
| 27.4 | linear4 | 0.189620 | 0.004336 |
| 27.4 | linear3 | 0.190559 | 0.008324 |
| 27.5 | logit1 | 0.038562 | 0.005046 |
| 27.6 | logit4 | 0.102309 | 0.005520 |

## Repeat the independent checks

Continue in the same shell. This optional development check uses Python
3.10+ and base R. It verifies the SHA-256 hashes before using each source.

```sh
mkdir sources
for item in linear1 linear2 linear3 linear4 logit1 logit2 logit3 logit4
do
  file="mma27$item.asc"
  curl -fsSL "$base/$file" -o "sources/$file"
done
for file in mma27p2milinear.lst mma27p4milogit.lst
do
  curl -fsSL "$base/$file" -o "sources/$file"
done
python3 -B "$p/check_spacings.py" "$bin" sources audit
```

[The checker](check_spacings.py) compares the six exports byte for byte
between text and JSON. It checks the 64 repeated saves across eight cases
and all 320,000 completed rows. [Base R 4.6.2](normal_mi_reference.R)
refits all 320 regressions on the native imputations. The largest absolute
error over 1,920 estimates and SEs was 1.11e-12. The 1e-9 limit accommodates
different QR and logit solvers. [Joint comparisons](verify_cases.py)
allow 2e-9 scaled error and 1e-8 relative error for small tail probabilities.
The largest scaled error was 9.76e-11. SQL pooling and joint output must
agree to 1e-13 absolute or relative for summation order. R conditions on the
completed designs and does not validate the random generator.

[Offline tests](../../tests/mma27_imputation_spacing.rs) check the two
regression families on identical draws, repeated saves, pooled moments,
invalid inputs and preservation of existing files.

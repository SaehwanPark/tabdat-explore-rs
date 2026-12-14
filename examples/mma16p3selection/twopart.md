# Medical spending on the dollar scale

This example follows the first analysis in the
[March 2005 program](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.do)
for MMA §16.6. It asks how closely a two-part model predicts yearly medical
spending. Expenditure is in constant dollars, excluding dental and
outpatient mental health services.

## Run on the original data

From the repository root, use a fresh directory for the data and export.
The program reads the authors' fixed-width Stata file directly. The
[original data](https://cameron.econ.ucdavis.edu/mmabook/mmadata.html)
stay outside this repository.

```sh
repo=$PWD
ex="$repo/examples/mma16p3selection"
work=$(mktemp -d)
cargo build --locked --bin tabdat-explore-rs
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/randdata.dta" -o randdata.dta
printf '%s\n' '8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628  randdata.dta' | shasum -a 256 -c
"$repo/target/debug/tabdat-explore-rs" --text -f "$ex/twopart.td"
```

The [script](twopart.td) assigns one-based physical positions before
filtering. Of 20,190 records, 5,575 are in year 2. Dropping the one
missing education value at original position 10,400 leaves 5,574.
The ordered file `rand_two_part.csv` includes both positions, the 20
model fields and the intermediate estimates. The SQL projection makes
the numeric fields double precision and uses the analysis names.
The original Stata display and value labels are outside this derived
CSV. Use a separate directory for another run or `--json`.

## Read the two panels

The probit uses all eligible people, with `DMED` indicating positive
spending. OLS uses the 4,281 positive spenders with observed `LNMED`.
Both use an intercept and the same 17 regressors. Under homoskedastic
normal log errors the positive mean is `exp(x′b + s²/2)`. Here `s²` is
the OLS residual sum of squares divided by 4,263, as in the original
program. The all-person mean multiplies the positive mean by the fitted
probability. Each stored predictor and product in the comparison uses
the author's binary32 storage convention. The CSV keeps the original
double-precision probability and log fit too.

| Population | N | Observed mean | Predicted mean | Correlation with observed dollars |
| --- | ---: | ---: | ---: | ---: |
| Positive spending | 4,281 | 220.99 | 183.46 | 0.1669 |
| Everyone | 5,574 | 169.72 | 140.97 | 0.1772 |

The predicted average falls short by $28.76 across all people. The
observed standard deviation is $802.83, compared with $120.20 for the
predicted mean. Both are in-sample comparisons. The correlation measures
linear association and does not establish calibration. The model omits
within-household dependence. A change in mean is not a causal estimate.

```text
corr LNMED pLNMED MED pMEDpos2part if MED > 0
corr MED pMEDall2part DMED probsel2part
correlate MED pMEDall2part DMED probsel2part, covariance
```

Every row of a matrix uses the same complete observations. Keep the
sample explicit. Including `LNMED` in the second panel would silently
exclude all zero spenders from that comparison. Inspect the eligible,
incomplete and retained counts before comparing results. With a
constant column the correlations involving that column are undefined.

## Check the calculation

For the independent audit also fetch the [three fingerprinted source
files](README.md#pinned-source-and-preparation). This step uses Python
and R with `foreign` only for verification.

```sh
for ext in do txt asc
do
  curl -fsSL "$base/mma16p3selection.$ext" -o "mma16p3selection.$ext"
done
python3 -B "$ex/check_twopart.py" "$repo/target/debug/tabdat-explore-rs" "$work"
```

The [checker](check_twopart.py) compares the native DTA projection
with an [independent R extraction](prepare_dta.R), including all 5,574
positions, all 111,480 values and missingness. It reruns
[the independent fits](reference_selection.R) on round-trip precision
inputs and checks both complete covariance matrices and all coefficients
and SEs within 1e−8 absolute. The [projection reference](reference_twopart.R)
uses binary32 writes and reads, `cor` and `cov`. All three 4×4 matrices
must agree within 1e−12 absolute plus 1e−12 relative. The small relative
term covers different accumulation orders for large covariance entries.
Row projections allow 1e−10 absolute plus 1e−14 relative for the
independent optimizers and decimal output. The text and JSON exports
must be byte-identical.

The [historical log](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.txt)
agrees at half a printed unit on all 40 summary fields and 20 triangular
correlations. The two separately printed correlation sample sizes agree.
Using the rounded ASCII export instead changes five displayed summary
fields. Those are the two observed spending standard deviations, the
maximum positive prediction, the minimum all-person prediction and the
minimum probability. The input formats differ by up to $0.004375 in
observed spending. The audit reproduces these differences separately
from the numerical tolerances. See also [Table 16.1](reports.md).

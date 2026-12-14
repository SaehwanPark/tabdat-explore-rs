# Schooling, earnings and instrument relevance

Reproduce MMA §4.9.6, Table 4.5 from the [original program](https://cameron.econ.ucdavis.edu/mmabook/mma04p4ivweak.do)
and its [Stata 8 output](https://cameron.econ.ucdavis.edu/mmabook/mma04p4ivweak.txt).
The program compares estimates of the coefficient on completed schooling
in a log wage equation, then examines the predictive content of the instruments.

## Run

Obtain `DATA66.dat` and `DATA66.dct` from the [authors](https://cameron.econ.ucdavis.edu/mmabook/mmadata.html)
and save the program and log above alongside them. Set `source_dir` to that folder.
Run from the repository root.

```sh
source_dir=/path/to/original/files
cargo build --locked --bin tabdat-explore-rs
example="$PWD/examples/mma04p4ivweak"
binary="$PWD/target/debug/tabdat-explore-rs"
work=$(mktemp -d)
awk -f "$example/data66_to_csv.awk" "$source_dir/DATA66.dat" > "$work/DATA66.csv"
(cd "$work" && "$binary" --text -f "$example/table_4_5.td")
```

[The script](table_4_5.td) writes `school_stages.csv` in the fresh working directory.
Use `--json` in a separate directory with the same CSV to obtain the reports as
JSON Lines. The application needs only the extracted CSV. No original data
or generated person-level records are distributed.

## Sample and design

[The converter](data66_to_csv.awk) extracts 34 columns from the fixed-width
records, mapping missing dots to empty cells. The script numbers the records
from one, converts the original numeric columns to binary32 and widens them
for estimation to reproduce the program's `infile` storage. Of 5,225 records,
5,139 pass `nlsflt == 1`. Requiring observed `wage76` and `grade76` leaves
3,010 in source order. Every model variable is observed on this sample.
The `source_position` column identifies the original record. The stored
reports use zero-based indices in the selected table.

Include the intercept and 26 controls from the program. Treat `grade76`,
`exp76` and `expsq76` as endogenous for 2SLS, using `col4`, `age76` and
`agesq76` as excluded instruments. Both designs have 30 parameters and
2,980 residual degrees of freedom. Use the original squared variables.

| Estimate | Schooling | Classical SE | HC1 SE | R² | Residual SS |
|---|---:|---:|---:|---:|---:|
| OLS | 0.072635 | 0.003698 | 0.003868 | 0.304265 | 412.322090 |
| 2SLS | 0.132448 | 0.049342 | 0.048785 | 0.206525 | 470.247169 |

The four named reports preserve each fit and its covariance. The total sum
of squares is 592.642616. Using observed experience and schooling in the
structural residuals gives model SS of 122.395448 for 2SLS. Its likelihood
is unavailable. The default variance test after OLS gives χ²(1) = 0.415779
(p = 0.519051). The schooling estimate increases under IV, with much
greater uncertainty. HC1 still uses conventional 2SLS inference.

| First stage | Excluded F(3, 2980) | Partial R² | Shea partial R² |
|---|---:|---:|---:|
| `grade76` | 8.06710 | 0.00805582 | 0.00640757 |
| `exp76` | 1772.02745 | 0.64079431 | 0.08762568 |
| `expsq76` | 1542.36031 | 0.60825972 | 0.08293971 |

The excluded instruments explain less than one percent of the variation in
schooling left after controls. The conventional first-stage F tests are the
same for both structural covariances. The script also fits the restricted
schooling equation and reconstructs Shea's calculation. It stores the
program's generated predictions and residuals at binary32 precision,
keeping the unrounded counterparts for inspection. Squaring the residual
correlation yields 0.00640756566. The full-precision diagnostic gives
0.00640757458. Both round to the source value 0.00640757.

The original program computes sections A and D of the relevance checks.
It leaves B (minimum eigenvalue) and E (Poskitt–Skeels) uncomputed, discusses
C for one endogenous variable and has no overidentifying restriction for F.
The [separate minimum-eigenvalue analysis](first_stage.md) explains the
singular residual covariance and checks an equivalent wage equation.
A large F in either experience equation cannot establish reliable
conventional inference on schooling. See the [separate AR projection](README.md)
for a homoskedastic sensitivity analysis on the original CSV precision.

## Independent reproduction

```sh
python3 -B "$example/check_table_4_5.py" "$binary" "$source_dir"
```

The [checker](check_table_4_5.py) pins all four SHA-256 digests. It runs both
output modes in temporary directories and requires identical exports.
[Base R](reference_table_4_5.R) reads the dictionary and fixed-width fields
independently, checks all 177,650 source cells including missingness and
supplies the ordered reference sample. It uses QR for least squares, solves
the exactly identified instrument moments directly for 2SLS and forms
classical and HC1 covariance from structural residuals. It obtains exclusion
tests from changes in residual sums of squares and Shea statistics from
squared partial correlations. R and Python are development tools only.

The replay checks ten regressions, 295 coefficient rows with inference,
8,711 covariance entries, four snapshots, three first stages, all 30,100
generated values and 499 numbers in the log at half a unit of their last
printed place. It checks unavailable IV likelihoods separately. The log
summarizes two variables twice. Both copies are checked against the same
distinct output rows. On R 4.6.2 the maximum absolute coefficient and
covariance differences were below 1.8e-11 and 1.8e-12. The comparison allows
3e-10 plus 1e-11 relative for coefficient rows and 2e-11 plus 1e-11 relative
for covariance, accounting for the different solves and the scale of the
squared regressors. Generated double columns allow 2e-10 absolute.

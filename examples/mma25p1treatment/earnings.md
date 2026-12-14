# Earnings and overlap under two unemployment codings

Table 25.3 (p. 890) and Figure 25.3 (p. 892) compare 185 NSW trainees with
2,490 PSID respondents. The [program](https://cameron.econ.ucdavis.edu/mmabook/mma25p1treatment.do)
corrects a reversal in the [source file](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1).
The [revised log](https://cameron.econ.ucdavis.edu/mmabook/mma25p1treatment.txt)
uses that correction. [earnings.td](earnings.td) keeps both versions so you
can see which conclusions depend on it.

## Run from the repository root

Run the example with the release binary in a new directory. The optional
last line verifies the results with Python 3.9+ and base R.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma25p1treatment"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
for f in nswpsid.da1 mma25p1treatment.do mma25p1treatment.txt
do
  curl -fsSL "https://cameron.econ.ucdavis.edu/mmabook/$f" -o "$f"
done
python3 "$p/prepare.py" nswpsid.da1 nswpsid.csv
"$bin" --json -f "$p/earnings.td" > results.jsonl
python3 "$p/check_earnings.py" . .
```

Open the four SVGs alongside their CSVs. Each graph scales its axes separately.
For a terminal report, rerun the example with `--text` in a fresh directory.
Both modes write the same six CSVs and four SVGs. Existing files stop the
script, and earlier exports remain. The data check requires dense ordered IDs,
two groups, valid indicators, finite inputs and the original flag reversal.

## What changes

Read `group_means.csv` first. The two raw fields indicate zero earnings in
the opposite year on every row. For the correction, define each indicator by
zero earnings in its own year.

| Group | Source U74 | Source U75 | Corrected U74 | Corrected U75 | 1978 mean in 1982 dollars |
| --- | ---: | ---: | ---: | ---: | ---: |
| NSW | 0.6000 | 0.7081 | 0.7081 | 0.6000 | 6,349.15 |
| PSID | 0.1000 | 0.0863 | 0.0863 | 0.1000 | 21,553.92 |

The original coding reproduces all 26 printed cells, including sample sizes.
The corrected version matches the 24 corresponding means in the authors' log
at the precision shown. The change to the assignment model comes entirely
from the interaction of the Black indicator with U74.

Each unweighted logit uses all 2,675 people, a constant, age and education
in tens of years, 1974 and 1975 earnings in tens of thousands of dollars,
the squares of those four variables, married, less than 12 years of schooling,
Black, Hispanic and the interaction. The rescaling preserves the linear
predictor. The inverse Fisher matrix gives model-based standard errors and
asymptotic normal inference. `support.csv` keeps each person's two probabilities,
inclusive range intersections and inclusion indicators in original order.

| Coding | Range intersection | NSW retained | PSID retained | NSW marks | PSID marks |
| --- | --- | ---: | ---: | ---: | ---: |
| Original | 0.00045993 to 0.93714180 | 177 | 1,067 | 168 | 847 |
| Corrected | 0.00065257 to 0.97352552 | 179 | 1,146 | 170 | 867 |

The original fit reproduces the group bounds and exclusions on p. 893.
Correcting the flags admits two more trainees and 107 comparison observations
while excluding 28 other comparison observations. The corrected total of 1,325
matches the log. Overlap alone cannot establish balance or exchangeability.
The PSID comparisons describe observational groups. For the randomized comparison
use the [NSW experimental sample](../mma25p3extra/README.md).

## Read and check the curves

Only earnings below $20,000 get a dot. Each within-group LOWESS curve uses
**every** observation in range, including earnings at or above that threshold.
For each ordered rank take at most `floor((0.5*n-0.5)/2)` neighbors on each
side, shortening the window near an endpoint. Use a local linear fit with
tricube weights and radius 1.0001 times the largest distance. Ties keep file
order. A zero-radius window returns the mean. This fixes a reproducible
ordering for tied scores. Historical tie order and WMF rendering are unknown.

[The independent fit](earnings_reference.R) reads the raw records, computes
both model matrices and inverse information matrices from base R `glm` fits,
then uses weighted QR in each local window. [The checker](check_earnings.py)
pins all three source files, compares the table digest and log, checks model
storage, inference, probabilities, inclusion and source order, and projects
the SVG points and paths from the exported values. It checks all 2,052 dots
and 2,569 curve vertices within 1e-8 SVG units. The comparison allows
`1e-10 + 1e-9 * abs(reference)` for solver and local-fit roundoff, plus a
relative check below 1e-7 for nonzero probabilities and p-values under 1e-8.
The largest trend difference was $0.000000353. The rounded revised extrema
allow 1e-7 in probability or half the last shown digit for the tiny minimum.
[Offline tests](../../tests/mma25_propensity_overlap_workflow.rs) include
an exact $20,000 cutoff, reversed row order, bad flags and an occupied chart.

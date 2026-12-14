# Chapter 27 complete-case and mean-fill logit

This workflow reproduces the observed-data comparisons in §27.8.2. The
author program fits event-1 logit for columns 2 and 3 of Tables 27.5 and
27.6. Each fit includes an intercept and two predictors. Cases 2 and 3
are additional runs from the author program. The original complete predictors
needed for column 1 are absent from the exports. The [simulation replay](../mma27p1milinear/replay.md)
recovers them from the two program seeds.
[Author Stata program](https://cameron.econ.ucdavis.edu/mmabook/mma27p3milogit.do)

Column 2 uses rows where both predictors are observed. Column 3 replaces each
missing `x1` or `x2` with that predictor's mean across all of its observed
rows. The outcome is fully observed. The fit reports use inverse Fisher
information, normal Wald intervals and an intercept-only likelihood-ratio
reference with two degrees of freedom. Mean-fill inference treats the filled
values as fixed and omits uncertainty about the missing values.

| Export | Rows | Events | Missing per predictor | Both missing | Complete cases | Complete-case events |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `mma27logit1.asc` | 1,000 | 394 | 100 | 13 | 813 | 311 |
| `mma27logit2.asc` | 1,000 | 394 | 250 | 72 | 572 | 221 |
| `mma27logit3.asc` | 1,000 | 395 | 100 | 13 | 813 | 313 |
| `mma27logit4.asc` | 1,000 | 395 | 250 | 72 | 572 | 222 |

The case 4 call retains 75% of each predictor. The export and the fit
samples above follow that call.

## Run

Use the four [pinned author inputs](../mma27p1milinear/imputation_cases.md).
This example prepares and fits case 1 from the repository root.

```sh
cargo build --locked
root="$PWD"; work=$(mktemp -d); source=/path/to/mma27logit1.asc
sh "$root/examples/mma27p1milinear/prepare.sh" "$source" "$work/missing.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --text -f "$root/examples/mma27p3milogit/baseline.td")
```

Use `--json` for machine-readable fits, including the coefficient covariance.
The script writes `logit_baseline_predictions.csv` in `source_row` order and
keeps the filled logit as the last fit. The CSV keeps the original predictors,
their missingness flags and the model inputs after filling. The listwise
probability is blank when a predictor is missing. The filled probability is
available for every row. Run in a fresh directory to publish the CSV.

## Verification

```sh
python3 examples/mma27p3milogit/verify_baselines.py \
  target/debug/tabdat-explore-rs /path/to/author-inputs /path/to/fresh-output \
  --author-log /path/to/mma27p3milogit.txt
```

The verifier checks the source SHA-256s, exact prepared values, fit samples,
coefficient inference, covariance and likelihood diagnostics against Base R.
It checks all exported row keys, predictor values, missingness and predictions,
and compares text and JSON mode CSVs byte for byte. On the four sources, 280
fit fields have a maximum scaled discrepancy of `6.48e-12`. The maximum
scaled discrepancy across filled predictor values and probabilities is
`3.41e-14`. Duplicate keys, nonbinary outcomes and separation prevent
publication. A conflicting export path leaves the existing file intact.

The optional author-log
comparison checks displayed precision with allowance for the exported decimal
predictor values and generated fill storage. The old log's SEs match the
information after four Newton updates in cases 1–2 and three in cases 3–4,
starting from the intercept-only fit. The historical audit evaluates that
information and the ensuing coefficient update separately. Native inference
evaluates information at the converged coefficients.
[Author Stata log](https://cameron.econ.ucdavis.edu/mmabook/mma27p3milogit.txt)

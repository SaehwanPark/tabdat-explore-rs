# CPS resampling and predictor order

The [supplement](https://cameron.econ.ucdavis.edu/mmabook/mma25p3extra.do)
fits two DW designs with the same columns in a different order. In the
[companion log](https://cameron.econ.ucdavis.edu/mmabook/mma25p3extra.txt)
their nearest comparisons both give $730.38, but the bootstrap SEs are
$941.08 and $964.54. The header mentions seed 10101. Neither the program
nor the log includes an executable `set seed` statement. Their individual
draws are unavailable.

[Run an explicit comparison](cps_bootstrap.td) with seed 10101 restarted
for each model, preserving input DTA order. With identical row draws, both
DW orders give a descriptive nearest SD of $942.36. The reordered
coefficients, selected and matched counts, pair counts and outcome differences
agree across all 200 draws. This check isolates predictor order. It
cannot determine the stream used to make the historical tables.

| Method | Native DW02 and DW99 SD | Native BI02 SD | Logged DW02 SE | Logged DW99 SE | Logged BI02 SE |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nearest | 942.357 | 944.682 | 941.076 | 964.544 | 924.342 |
| Radius, equal treated | 1,364.798 | 1,362.745 | — | — | — |
| Radius, pair frequency | 1,399.078 | 1,652.077 | 1,332.096 | 1,276.508 | 1,724.927 |
| Gaussian | 776.044 | 840.501 | 720.580 | 751.290 | 741.305 |
| Strata | 792.320 | 779.429 | 665.184 | 741.786 | 748.444 |

Each draw samples 16,177 rows with replacement. Refit the intercept logit
once per draw for the nearest, radius 0.0001 and Gaussian bandwidth 0.06
methods. For strata, carry each sampled person's original score and final
block from the full-sample grid starting at 5 blocks. Recompute the
inclusive treated range, eligible controls, matches, reuse and contrasts
in both cases. The [underlying design and point comparisons](cps.md)
explain the distinct radius weights and BI02 diagnostic failures.

The native report uses B−1 = 199 for the SD denominator, and type 7 draw
percentiles. A failure stops with the replication number. These
descriptive summaries provide no coverage or causal identification
guarantee. The usual IID bootstrap can fail for nearest-neighbor inference
([Abadie and Imbens](https://www.nber.org/papers/t0325)).

## Reproduce

Build with `cargo build --release --locked`. Use the same original files and
working directory as the [CPS comparison](cps.md#run-and-verify). Set `repo`
to the checkout. The development checks use Python and R with `foreign`.

```sh
ex="$repo/examples/mma25p3extra"
bin="$repo/target/release/tabdat-explore-rs"
"$bin" --text -f "$ex/cps_bootstrap.td" > cps_bootstrap.txt
"$bin" --json -f "$ex/cps_bootstrap.td" > cps_bootstrap.jsonl
python3 -B "$ex/check_cps_bootstrap.py" --draws cps_draws.txt
Rscript "$ex/cps_bootstrap_reference.R" . cps_draws.txt bootstrap-ref
python3 -B "$ex/check_cps_bootstrap.py" . cps_bootstrap.jsonl cps_bootstrap.txt bootstrap-ref
```

[Python](check_cps_bootstrap.py) generates the Xoshiro256++ stream with
SplitMix64 and rejection sampling. [R](cps_bootstrap_reference.R) reads
the original files independently and uses [separate Fisher steps and dense
matching matrices](../mma25p2matching/bootstrap_reference.R). All 9,706,200
sampled positions, 603 fits, 2,412 match records, 3,015 outcome differences
and 15 distribution summaries are checked. Every count must agree.
The shared [tolerances](../mma25p2matching/bootstrap.md#evidence-and-limits)
allow for optimizer termination, summation order and CSV precision. The
maximum absolute difference against R was below 2.60e-9 dollars.

The 12 historical requests used all 2,400 comparisons. Printed arithmetic
checks cover 12 observed differences, SEs, ratios and 24 normal-reference
endpoints with `qt(.975,199)` and decimal rounding windows. Percentile and
bias-corrected endpoints are checked for labeling and ordering. The
historical biases, empirical quantiles and SEs cannot be independently
recomputed without the draws. [Synthetic integration checks](../../tests/mma25_nsw_experiment.rs)
cover shared copies, permuted columns, zero spread and unavailable ratios.

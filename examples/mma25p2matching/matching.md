# Matched earnings comparisons for MMA Table 25.6

[Run the comparisons](matching.td) based on the
[companion program](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.do)
and [2005 log](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.txt),
§25.8.5, pp. 893–896. Compare 1978 earnings of NSW treated people with
PSID controls. The [score workflow](README.md) defines the sample and
two main assignment models. Keep the program's additional DW02 variant
with squared 1975 earnings separate. It enters the historical nearest,
radius and kernel rows only.

[Reconstruct all twelve printed rows](printed.md) to see which score
and weighting convention each one uses. Selecting the treated range
before building the five-block grid recovers both printed stratifications.

[Table 25.7](study.md) uses nearest fallback when a radius is empty.
Here `radius()` alone drops trainees without eligible controls.

The [authors' corrections for pp. 895–896](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
affect the design and interpretation separately. The DW99 logit in
footnote b omits the `RE74 × RE75` product and retains `RE75²` and
`U74 × BLACK`. Treat the bootstrap entries in Tables 25.6–25.7 as historical
reports. The authors flag them as invalid for inference. Table 25.6
marks radius SEs separately as analytical. Their validity needs a
method-specific check.

## Reproduce

From a fresh directory containing [`nswpsid.da1`](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1)
and the linked log, set `repo` to a checkout built with `cargo build --locked`.
Use the original file bytes. The Python and R steps are for preparation
and verification.

```sh
ex="$repo/examples/mma25p2matching"
python3 "$repo/examples/mma25p1treatment/prepare.py" nswpsid.da1 nswpsid.csv
"$repo/target/debug/tabdat-explore-rs" --json -f "$ex/matching.td" > matching.jsonl
Rscript "$ex/matching_reference.R" nswpsid.da1 matching-reference
python3 -B "$ex/check_matching.py" nswpsid.da1 mma25p2matching.txt matching.jsonl matching_scores.csv matching-reference
```

The three logits use all 2,675 ordered rows with model-based Fisher
information and normal z inference. The export holds the design and all
three scores. The script keeps the inclusive treated score range for each
design, including all 185 treated people. See [`psmatch`](../../docs/commands/psmatch.md)
for the full sample, tie, weighting and uncertainty conventions.

## Which people contribute

| Score | Method | Matched treated | Distinct controls | Difference | Fixed-weight SE |
| --- | --- | ---: | ---: | ---: | ---: |
| DW02 | Nearest | 185 | 60 | 1,285.782 | 3,895.044 |
| DW02 + RE75² | Nearest | 185 | 53 | 2,385.430 | 1,792.028 |
| DW99 | Nearest | 185 | 57 | 560.287 | 2,205.663 |
| DW02 | Gaussian, h = 0.06 | 185 | 1,086 | 1,342.016 | — |
| DW02 + RE75² | Gaussian, h = 0.06 | 185 | 1,058 | 1,309.217 | — |
| DW99 | Gaussian, h = 0.06 | 185 | 1,146 | 1,518.694 | — |
| DW02 | Stratified | 185 | 1,086 | 1,497.484 | 920.688 |
| DW99 | Stratified | 98 | 778 | 1,322.160 | — |

In the [nearest procedure](https://www.stata-journal.com/software/sj2-4/st0026/attnd.ado)
multiple controls with the same best score share the weight. There are
29, 28 and 3 tied treated people respectively, with no equal-distance ties
across distinct scores on these inputs. The native method averages both
sides if such a tie occurs elsewhere. The largest control weights are
23/185, 23/185 and 27/185, giving effective control counts of 19.20, 18.91
and 15.96. This degree of reuse matters even with over a thousand eligible
controls. The [Gaussian method](https://www.stata-journal.com/software/sj2-4/st0026/attk.ado)
uses row-normalized weights over all eligible controls.

For [stratification](https://www.stata-journal.com/software/sj2-4/st0026/atts.ado),
the program uses the last full-sample score grid, then restricts the
comparison. DW02 uses seven blocks. Re-estimating cuts on the restricted
sample gives six and changes the contrast to 1,452.370. DW99 has 38
two-arm blocks. It drops 87 unsupported treated people and 368 controls
with no treated partner. The companion count 1,233 is the selected total
1,331 minus 98 matched treated people. It includes the 87 unsupported
treated people and all 1,146 selected controls. TabDat reports the 778
controls that actually contribute. Some contributing blocks have a
singleton arm, leaving the overall fixed-weight SE undefined.

## Radius matching and the sign of the contrast

Each row below uses one set of links. The primary control mean gives each
matched treated person the same weight by averaging their individual
matched means. The [historical radius procedure](https://www.stata-journal.com/software/sj2-4/st0026/attr.ado)
instead weights each control by its number of links. Both use the same
unweighted matched treated mean.

| Score | Radius | Treated | Controls | Links | Equal treated | Raw frequency |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| DW02 | 0.001 | 51 | 541 | 615 | 1,045.956 | −7,808.241 |
| DW02 | 0.0001 | 27 | 91 | 107 | 707.434 | −6,401.345 |
| DW02 | 0.00001 | 16 | 17 | 23 | 2,013.047 | −1,135.184 |
| DW02 + RE75² | 0.001 | 54 | 517 | 596 | 1,399.273 | −7,815.382 |
| DW02 + RE75² | 0.0001 | 24 | 92 | 100 | 332.774 | −9,333.120 |
| DW02 + RE75² | 0.00001 | 15 | 19 | 25 | 1,195.384 | −2,200.021 |
| DW99 | 0.001 | 57 | 583 | 644 | −47.465 | −9,358.228 |
| DW99 | 0.0001 | 27 | 76 | 86 | 24.929 | −7,847.460 |
| DW99 | 0.00001 | 16 | 13 | 19 | 947.768 | 223.468 |

Changing the radius changes the treated population. Within a row, changing
the weighting rule alone can reverse the sign. The raw frequency contrast
does not estimate an equal-person average of treated-minus-matched differences.

## Validation and gaps

The [base R reference](matching_reference.R) builds dense distance and
weight matrices from independently fitted scores on the original ASCII
data. The [checker](check_matching.py) validates 8,025 predictions, three
named fits, 45 coefficient rows, 677 covariance cells, 17 methods and
variants, 26 contrasts, 45,475 ordered unit records, all 2,830 nearest and
radius links, and both complete grids. Use exact statuses, memberships,
indices, counts and nulls. For normalized weights and split probabilities
allow relative error `1e-9`. For score distances use `5e-13 + 1e-11 * abs(reference)`
because subtraction of nearly equal scores loses relative precision.
For earnings and diagnostics use `1e-9 + 1e-10 * abs(reference)` for the
different summation orders and estimated Gaussian weights. The largest
absolute difference in an individual matched mean was below `5.2e-9`.
[Session and CLI tests](../../tests/mma25_score_balance.rs) check missing
rows, no matches, failure state, exact ties and all 17 script calls.

The checker separately compares the first compact report for each method
with the log. Of 77 numeric cells, 73 agree to half a displayed unit and
all eight unavailable entries agree. One remaining count is the DW99
stratification label above. For DW02 radii 0.0001 and 0.00001 the native
raw-frequency SEs round to 2,054.217 and 3,189.368. The log shows 2,054.218
and 3,189.367. For the extra DW02 term and radius 0.00001 the raw-frequency
difference rounds to −2,200.021 while the log shows −2,200.022.
A separate binary32 experiment on earnings, rescaled control frequencies
and their squares reproduces all three displays without changing assignments.
It illustrates sensitivity to storage precision. Historical internals
are unverified. The application retains binary64 results.

The displayed SEs assume independent outcomes and fixed matches, with
the score, range and weights held fixed. They support descriptive checks
of the historical arithmetic. They omit assignment-model and selection
uncertainty. No causal identification, p-values or confidence intervals
are claimed. See [the resampling audit](bootstrap.md) for the separate bootstrap tables.
The usual bootstrap can fail for fixed-neighbor matching
([Abadie and Imbens](https://www.nber.org/papers/t0325)).

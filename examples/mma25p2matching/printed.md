# Reconstructing the twelve comparisons in Table 25.6

The [revised companion](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.do)
and MMA p. 895 use different stratifications. This
[script](printed_matching.td) first runs [all 17 companion variants](matching.md).
It then changes the starting grid and the sample on which the cuts are
chosen. Both printed stratification estimates follow from the six and
seven blocks in the [preceding distribution comparison](distribution.md).

## Run

Start at the repository root. Keep the original bytes of the
[NSW and PSID data](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1).

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma25p2matching"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/nswpsid.da1" -o nswpsid.da1
python3 -B "$p/../mma25p1treatment/prepare.py" nswpsid.da1 nswpsid.csv
"$bin" --json -f "$p/printed_matching.td" > result.jsonl
wc -l matching_scores.csv dw02_range.csv dw99_range.csv
```

Use `--text` in another fresh directory for the reports. Each export
preserves earlier files. A later conflict stops the script and leaves
earlier successful exports in place.

## Reading the reports

The assignment logits use all 2,675 observations and the corrected zero
earnings indicators. For the first six rows the book uses two different
models. DW02+ adds squared 1975 earnings to DW02 in the nearest, radius and
kernel comparisons. DW99 omits the cross-year product as directed by
[the authors](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html).

Read `PsMatchResult` records in order, starting at one. Each row uses
the inclusive treated score range. For radius matching read `pair_frequency`
for the historical point estimate. Its control mean weights people by the
number of times they are linked. Read `equal_treated` for all other rows.
The last column divides the unrounded difference by the printed
[experimental benchmark](../mma25p3extra/README.md) of $1,794 and multiplies
by 100.

| Report | Model | Match | Treated | Controls | Difference | Book | % |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 7 | DW02+ | Nearest | 185 | 53 | 2,385.430 | 2,385 | 133 |
| 8 | DW02+ | 0.001 | 54 | 517 | −7,815.382 | −7,815 | −436 |
| 9 | DW02+ | 0.0001 | 24 | 92 | −9,333.120 | −9,333 | −520 |
| 10 | DW02+ | 0.00001 | 15 | 19 | −2,200.021 | −2,200 | −123 |
| 19 | DW02 | Strata | 185 | 1,086 | 1,452.370 | 1,452 | 81 |
| 11 | DW02+ | Gaussian | 185 | 1,058 | 1,309.217 | 1,309 | 73 |
| 12 | DW99 | Nearest | 185 | 57 | 560.287 | 560 | 31 |
| 13 | DW99 | 0.001 | 57 | 583 | −9,358.228 | −9,358 | −522 |
| 14 | DW99 | 0.0001 | 27 | 76 | −7,847.460 | −7,847 | −437 |
| 15 | DW99 | 0.00001 | 16 | 13 | 223.468 | 223 | 12 |
| 20 | DW99 | Strata | 185 | 1,146 | 2,156.027 | 2,156 | 120 |
| 17 | DW99 | Gaussian | 185 | 1,146 | 1,518.694 | 1,518 | 85 |

All counts and percentages agree. Eleven estimates agree at nearest-dollar
precision. For the last row the log also shows 1,518.694. Dropping the
fraction gives the book's entry. There is no evidence for a general
truncation rule.

With radius 0.001, report 8 gives **+$1,399.27** when each of the 54
matched trainees carries the same weight in both means. The negative
historical comparison weights the controls across 596 links. Choosing
the weighting rule changes the question. Neither contrast covers the
131 trainees outside those matches.

## Why do the stratified estimates change?

[`psmatch`](../../docs/commands/psmatch.md) learns cuts from the complete
input before applying `comsup`. Use the fitted score extrema of the 185
trainees to select the rows in SQL first, without refitting the logits.
Reports 19 and 20 then learn cuts from 1,271 and 1,331 people respectively.

| Report | Score | Start | Grid sample | Final intervals | Matched treated | Difference |
| ---: | --- | ---: | --- | ---: | ---: | ---: |
| 5 | DW02 | 5 | All | 7 | 185 | 1,497.484 |
| 19 | DW02 | 5 | In range | 6 | 185 | 1,452.370 |
| 16 | DW99 | 200 | All | 200 | 98 | 1,322.160 |
| 18 | DW99 | 5 | All | 8 | 185 | 2,180.062 |
| 20 | DW99 | 5 | In range | 7 | 185 | 2,156.027 |

All use the 0.005 split threshold. The extra cut at 0.05 for full DW02
and at 0.025 for full DW99 changes which controls enter the first
trainees' averages. The [200-interval comparison](matching.md#which-people-contribute)
has 139 occupied intervals, only 38 with both groups.

## Uncertainty and limits

The three analytical radius SEs for DW02+ are 1,118.181, 2,285.624 and
2,986.211. The first and third round to the book. **2,282 remains
unexplained** for the middle row. DW99 gives 997.561, 2,066.697 and
4,551.850. All three agree with the book after discarding the fraction
only. These [fixed-weight diagnostics](../../docs/commands/psmatch.md#weight-concentration-and-uncertainty)
omit estimation and matching uncertainty.

For nearest, stratified and Gaussian matches, the book's six bootstrap
SEs differ from the corresponding entries in the
[revised log](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.txt).
The stratified rows even use different grids. The authors flag the
bootstrap entries as invalid for inference. See the [descriptive
resampling audit](bootstrap.md). Agreement with a printed estimate
does not establish identification or validate a standard error.

## Independent checks

Continue in the same shell for an optional comparison with
[base R](printed_reference.R) and the [table checker](check_printed.py).

```sh
curl -fsSL "$base/mma25p2matching.txt" -o mma25p2matching.txt
Rscript "$p/printed_reference.R" nswpsid.da1 reference
python3 -B "$p/check_printed.py" nswpsid.da1 mma25p2matching.txt result.jsonl matching_scores.csv reference
```

R 4.6.2 refits all three models, reassigns the blocks and builds dense
matrices of pair weights. The [existing numerical tolerances](matching.md#validation-and-gaps)
apply to the 17 earlier matches and 5,277 additional person records
across the three new comparisons. Require exact source IDs, assignments,
links and status. Use half a printed unit only for historical displays.
For DW99 nearest, the log prints 560.2872 in the bootstrap section.
Holding links fixed and storing outcomes in binary32 gives 560.287198.
The native 560.287103 agrees directly with the compact 560.287 entry.
The storage check cannot determine the historical implementation.

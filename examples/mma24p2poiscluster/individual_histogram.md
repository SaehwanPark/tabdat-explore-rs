# Pharmacy visits in Vietnam

The [script](individual_histogram.td) implements the discrete histogram and
density overlay in §24.7, [individual program](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do)
lines 81–82. The [companion log](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.txt)
records the first value 0 and width 1. It supplies no numerical density grid or
historical rendering reference. The graph uses the [frequency report](individual_distributions.md)
sample before any regression or group selection.

```text
histogram pharvis, discrete kdensity saving("pharmacy_visits.svg") noopen
```

Both original sources have 27,765 observed counts among 27,766 rows. Row
27,734 is missing. Unit-width bins centre on 0 through 30. Of 31 bins, nine
are empty. Hover over any bin in the SVG to inspect its count and percentage,
including the sparse tail. The first **bar area is 0.74439** (20,668 zero
visits). The **curve height is 2.89632** at zero. These have different units.
The curve smooths each integer mass over a narrow interval and may assign
density to negative x. It provides no fitted count probabilities, model
diagnostic, sampling-weight adjustment or population inference.

## Smoothing

The current [Stata kernel formulas](https://www.stata.com/manuals/rkdensity.pdf)
motivate the choice of variance-normalized Epanechnikov kernel and bandwidth.
Set h = 0.9 min(sample SD, IQR/1.349) N^(−1/5), using linearly interpolated
type 7 quartiles and reverting to SD if IQR is zero. For each observed v,
add 0.75 max(0, 1−((x−v)/r)²) / (N r), with r = √5 h. Evaluate on the
[histogram grid](../../docs/reference/command-results.md#svg-histogram-artifacts)
without reflection or renormalizing tails. Identical values are grouped for
computation. The source has IQR 1 and h = 0.0862047157598. Only the native
choice and its independent reconstruction are validated.

## Reproduction

From the repository root with the [local inputs](README.md) in `$src`, run
this example for DTA. The preflight requires 1–40,000 records with unique
positive BIGINT source keys through 2^53−1 and at least two distinct nonmissing
nonnegative BIGINT counts. The plot requires a fresh path and at most 512
consecutive integer levels. Labels are assigned before plotting. The plot
itself preserves the data, metadata and any fitted model.

```sh
cargo build --locked --bin tabdat-explore-rs
repo=$PWD
d="$repo/examples/mma24p2poiscluster"
work=$(mktemp -d)
Rscript "$d/dta_reference.R" "$src/vietnam_ex2.dta" "$work/vietnam_individual.csv" --precise
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$d/individual_histogram.td" > result.jsonl)
Rscript "$d/individual_descriptives_reference.R" "$src/vietnam_ex2.dta" "$work/ref" --dta
Rscript "$d/individual_histogram_reference.R" "$work/ref"
python3 -B "$d/check_individual_histogram.py" "$work" "$work/ref" "$src/vietnam_ex2.dta" --dta "$src/mma24p2poiscluster.txt"
```

For ASCII, follow the [distribution example](individual_distributions.md#reproduce-and-verify)
for the converter and source flags. To print the bar table and bandwidth,
use `--text` in a fresh directory with the same input.

## Independent evidence

The [base R script](individual_histogram_reference.R) uses the expanded raw
visit vector, integer factors and a shifted and scaled Beta(2,2) density for
each observation. It reads no native results. The [checker](check_individual_histogram.py)
validates the original files, source keys and column values, retained IDs,
denominator, counts, unit bar area, bandwidth, all 993 x and density pairs,
and every displayed bar and polyline vertex. Integers and edges agree exactly.
The 2e−13 absolute numerical gate covers rounding of the independent beta
density, mean and grid. The largest observed ordinate difference is 1.12e−14
or less. Geometry allows 1e−9 SVG units after scaling to the shared y maximum.
Both source modes and both terminal formats produced byte-identical SVGs.

The [offline checks](../../tests/mma24_individual_histogram_workflow.rs)
include a control with five available counts, an empty interior bin, missing
values, invalid source keys and counts, unsupported range and a protected
existing target. Additional runtime controls cover fractional DECIMALs, ties,
constant input, nonfinite omissions and retained state. R and Python are
development tools only.

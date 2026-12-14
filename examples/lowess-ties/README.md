# How much can tied predictors change LOWESS?

Run `lowess y x, gen(fit) bandwidth=0.8 tiebounds(lo hi)`. The three
new DOUBLE columns answer different questions.

- `fit` gives the fitted value at this row's rank, preserving the input
  order among equal X values.
- `lo` and `hi` give the smallest and largest fits possible **at this X**.
  They cover every rank occupied by that X and every way of ordering
  observations within ties anywhere in the sample.

The same range appears on all rows at a common X. Even a unique X can
be sensitive if a rank window cuts through a nearby group. Endpoints
at different X values can require different orderings. A curve through
the lower endpoints need not be attainable under one ordering. These
are sensitivity bounds with no sampling or confidence interpretation.

## Education and wages

Start in the repository root. The [script](education.td) selects
177 women aged 36 following the [Figure 9.3 preparation](../mma09p1np/prepare.td).
It uses positive earnings capped at 100,000, eligible education codes
and the log of hourly pay. Keep the same shell for the next sections.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
ex="$PWD/examples"
bin="$PWD/target/release/tabdat-explore-rs"
p="$ex/lowess-ties"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/psidf3050.dat" -o psidf3050.dat
python3 -B "$ex/mma09p1np/prepare.py" psidf3050.dat psid.csv
"$bin" --json -f "$ex/mma09p1np/lowess.td" > lowess.jsonl
"$bin" --json -f "$p/education.td" > education.jsonl
```

Inspect `education_ties.svg` and `education_ties.csv`. At 12 years of
schooling, 62 respondents share the same X. The log-wage range widens
from 0.177 to 1.958 as the span falls from 0.8 to 0.1. At the narrowest
span, 63 windows have no variation in schooling and use local means.
A feature of the jagged line in this region can depend heavily on
which tied respondents are neighbors. Connecting the extrema helps
locate the sensitive regions. The analysis estimates no causal effect.

## Hours, wages and patenting

Reuse the original full sample for each panel graph. The
[panel script](panel.td) reads those exports in order, checks the
stable fit against the saved values and exports the ranges.

```sh
panel="$ex/mma21p1panel"
patents="$ex/mma23p1pannonlin"
curl -fsSL "$base/MOM.dat" -o MOM.dat
curl -fsSL "$base/patr7079.asc" -o patr7079.asc
sh "$panel/prepare.sh" MOM.dat MOM.csv
sh "$patents/prepare.sh" patr7079.asc patents.csv
for key in pooled between within fd
do
  "$bin" --json -f "$panel/${key}_figure.td" > "$key.jsonl"
done
"$bin" --json -f "$patents/figure.td" > figure.jsonl
"$bin" --json -f "$p/panel.td" > panel.jsonl
```

| Figure and underlying design | Rows | Span | Largest range | Distinct author endpoints outside stable curve |
| --- | ---: | ---: | ---: | ---: |
| [9.3 schooling](../mma09p1np/lowess.md) | 177 | 0.8 | 0.177039 | 4 / 81 |
| 9.3 schooling | 177 | 0.4 | 0.815227 | 14 / 49 |
| 9.3 schooling | 177 | 0.1 | 1.957741 | 145 / 324 |
| [21.1 pooled](../mma21p1panel/pooled_figure.md) | 5,320 | 0.8 | 0.006107 | 0 / 253 |
| [21.2 person means](../mma21p1panel/between_figure.md) | 532 | 0.8 | 0.002252 | 0 / 269 |
| [21.3 recentered within](../mma21p1panel/within_figure.md) | 5,320 | 0.8 | 0.002452 | 0 / 284 |
| [21.4 annual differences](../mma21p1panel/fd_figure.md) | 4,788 | 0.8 | 0.031170 | 0 / 195 |
| [23.1 patents](../mma23p1pannonlin/figure.md) | 1,730 | 0.8 | 0.008577 | 0 / 593 |

The first four panel datasets use the same 532 men followed from 1979
to 1988. Compare log hours against log wages on the appropriate scale
for each row. Figure 23.1 follows 346 firms in 1975–79, plotting log
patent counts against log R&D and substituting log(0.5) for the 337
zeros. The rank sensitivity calculation holds these transformations
fixed. Sampling uncertainty in the separate linear regressions is
covered in the linked guides.

## What the native calculation does

For the joint finite sample of size N, set k = floor((N × span − 0.5)/2).
At each sorted rank take up to k neighbors on either side. Select the
window before combining equal predictors. [The kernel](../../crates/tabdat-stats/src/lowess.rs)
fits a local line with the tricube weights and shrinking endpoint
window described in [the Stata methods](https://www.stata.com/manuals/rlowess.pdf).
Predictors tie at equal finite binary64 values, including signed zeros.
The default span remains 2/3. Provide 0.8 explicitly for the panel figures.

At fixed X the local intercept is a linear combination of the selected
responses. Members with the same predictor have the same coefficient.
Rearranging a complete group leaves its sum unchanged. At most two
groups are partially included. For m selected observations in such
a group, the sum is minimized by the m smallest responses and maximized
by the m largest. The [native implementation](../../crates/tabdat-stats/src/lowess/tie_bounds.rs)
checks the combinations of these choices, including negative effective
weights. A window inside a single tie has only one subset choice to
vary. Combine the extrema across all ranks at each X. With k = 0 the
stable fit is the observed response and the bounds span the responses
at that X.

The calculation uses at most four additional local fits per eligible
rank. The existing 10,000-observation and 23,000,000 nominal window-work
limits apply. All three targets must be distinct new names. Jointly
excluded rows receive three NULLs. Validation, numerical failures and
name conflicts publish no columns and preserve the earlier model.
Each export requires a new destination. Earlier script outputs survive
a later error.

## Check the estimates and the authors' vector drawings

The [audit](check_ties.py) requires Python 3.12 or later and its standard
library. It checks SHA-256 for each original data file and each drawing
from the [authors' figure index](https://cameron.econ.ucdavis.edu/mmabook/mmafigures.html).

```sh
for f in ch9ksm1 ch21pantot ch21panbe ch21panfe ch21panfd ch23fig1
do
  curl -fsSL "$base/$f.wmf" -o "$f.wmf"
done
python3 -B "$p/check_ties.py" "$work"
```

The checker uses the saved source-order exports and independently
forms the local intercept weights from weighted predictor moments.
It applies the signed contribution of each partial group analytically,
then compares 18,221 point fits and 36,442 bounds. The absolute limit
of 1e−9 permits rounding in the two normal-equation calculations.
The largest observed error was below 3e−14. The linked figure audits
separately verify the source transformations and fitted values with
R weighted QR. The [small-sample tests](../../crates/tabdat-stats/tests/lowess_tie_bounds.rs)
enumerate all tie orders and include a negative weight and severe
cancellation. The [script tests](../../tests/lowess_tie_bounds.rs)
cover a duplicate target, existing files, two output modes and the
zero-width rank window.

The six pinned [WMFs](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-wmf/)
are measured using their numeric axis ticks. An affine calibration on
each axis places all 17,867 original scatter centers in row order
within one logical unit. The drawing comparison allows 1.5 logical units
per axis for integer tick positions, rounding of the plotted coordinates
and endpoint quantization. This graphical allowance never applies to
the fitted numbers. The checker removes the legend marker and extracts
the long stroke groups. Dashes can split one segment into several
endpoints and rounding can merge many vertices. The endpoint counts
therefore differ from the row counts.

The panel and patent curves intersect every recorded endpoint box
under the stable order. For Figure 9.3, allowing the selected observations
at each rank to vary covers the departures at spans 0.8 and 0.4.
At 0.1, 17 endpoints still fall outside the range interpolated in
rank order. Connecting the pointwise extrema over all ranks at each
education level covers every endpoint. This is a compatibility check.
It neither identifies the historical sort nor establishes that one
permutation produces every point at once. The companion program's
internal order and exact printed paths remain unverified.

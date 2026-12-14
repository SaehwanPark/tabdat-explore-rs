# Strike duration and the Cox baseline

Why does one estimate of survival reach zero on day 235 while another remains
positive? Fit the same spells once, retain both survival curves and compare the
three pairs in part 4 of [the authors' program](https://cameron.econ.ucdavis.edu/mmabook/mma17p1km.do).
The example covers Cameron and Trivedi (2005), §§17.2 and 17.5.1, pp. 574–575
and 581–583. See [the original workflow](README.md) for the separate survival
graph and the source's inconsistent table numbering.

For the original `sts list` and `sts gen` commands, see the
[native unadjusted curves](../mma17p2kmextra/sts.md). For `sts graph, gwood`
and `sts graph, cna` see the [strike plots](../mma17p4duration/graphs.md).

## Run

Build `cargo build --locked --release` from the repository root. Use a fresh
working directory, or reuse the original workflow's directory once the three
author files and `strikes.csv` are present. Run the four preparation lines only
for fresh input. The data and author files are external.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/mma17p1km"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSLO "$base/strkdur.asc"
curl -fsSLO "$base/mma17p1km.do"
curl -fsSLO "$base/mma17p1km.txt"
sh "$example/prepare.sh" strkdur.asc strikes.csv

"$repo/target/release/tabdat-explore-rs" --json -f "$example/baseline.td" > native.jsonl
```

[The script](baseline.td) checks unique positive integer source ordinals and
complete positive finite durations. Output files must be new. Check the
console with `--text` in a separate folder. Each export publishes independently.
A failed command stops the script and leaves earlier successful exports in
place. The final active table holds graph vertices. The exported spell table
preserves both inputs in original source order.

## Read the results

All 566 strikes start at time zero and end in observed failures. There are
24,691 days at risk, 141 distinct failure times and no regression covariates.
The source creates a constant and reports zero slope degrees of freedom.
`stcox dur, failure(failed) kp` leaves the predictor list empty because a
constant would be absorbed by the baseline. The Breslow partial log likelihood
is −3032.134022. The source has no estimable slope or associated test here.

Let Y be the number still at risk just before a failure time and d the number
of failures there. Repeat each estimate on every strike ending at that time.
This weighting matters when checking [the authors' summaries](https://cameron.econ.ucdavis.edu/mmabook/mma17p1km.txt).
Inspect `strikes_baseline.csv` for the following columns.

| Direct | Cox prediction | Meaning | Mean | Sample SD |
| --- | --- | --- | ---: | ---: |
| `km` | `cox_km` | Product of 1 − d/Y, via `kpsurvival` | 0.493014 | 0.284842 |
| `na` | `cox_h` | Sum of d/Y, via `cumhaz` | 1.000000 | 0.983458 |
| `jump` | `cox_jump` | Increment d/Y, via `hazjump` | 0.034519 | 0.051523 |
| | `exp_survival` | exp(−H), via `survival` | 0.496553 | 0.284240 |

The three within-pair correlations are 1.0000. The product-limit curve
matches the authors' baseline survivor. When everybody still at risk fails,
its final factor is zero. Cumulative H ends at 6.871446, so exp(−H) remains
0.001037. The jump is a change in cumulative hazard at that time. It cannot
identify a continuous instantaneous rate. GDP plays no role in these estimates.

## Pointwise uncertainty

`strikes_na_limits.svg` draws H and pointwise 95% limits from
`strikes_na_limits.csv`. The time-zero origin and the pre-jump and post-jump
vertices at each distinct time give 283 ordered coordinates per series.
The authors' part 2 comments describe confidence bands. This version implements
the statistical graph with explicit bounds. It makes no claim about historical
graph defaults, styling or simultaneous coverage.

Following the [Stata survival formulas](https://www.stata.com/manuals/ststs.pdf)
for independent spells, V = sum(d/Y²). Use H exp(±1.959964 sqrt(V)/H) for H.
For exp(−H), transform the bounds in reverse order and multiply sqrt(V) by
survival for the SE. For product-limit S, Greenwood G = sum[d/(Y(Y−d))],
SE = S sqrt(G), and the normal interval on log(−log S) has SE
sqrt(G)/(−log S). At S = 0 the point stays zero and its SE and limits are
NULL. Before the first failure the estimated curves are constant with
zero estimated SE. No weighting, delayed entry or adjusted-baseline inference
enters this example.

## Verify

These optional development checks run outside the application.

```sh
Rscript "$example/baseline_reference.R"
python3 "$example/check_baseline.py"
```

[R survival](baseline_reference.R) uses `coxph` with Breslow ties and
`survfit` with both survival types. [The checker](check_baseline.py) pins
the downloaded files, verifies all 2,264 input and event cells, partial
likelihood, 1,128 baseline fields, 10,188 spell-level values, 35 summary
statistics and the original six printed rows and three correlations. It also
checks 1,415 step cells and 1,698 rendered SVG coordinates. R 4.6.2 and
survival 3.8-12 gave a maximum absolute spell difference of 1.07e−14 and
a maximum pixel difference of 3.84e−13. The 3e−13 scaled numeric tolerance
allows for 15-digit reference serialization, product roots and log transforms.
Author entries use half a displayed decimal unit plus floating-point rounding.
SVG checks allow 2e−10 pixels for scaling and rounding.

The [runtime tests](../../crates/tabdat-runtime/tests/cox_contract.rs)
cover tied events and censors, a missing current event column, changes of time
and failure rollback. The [CLI test](../../tests/cli_cox_baseline_contract.rs)
runs this script with independent tied durations, verifies both output modes and
checks that invalid input and an existing export stop subsequent writes.

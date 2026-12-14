# Survival curves with a risk table

Use `sts graph` to inspect a curve in the terminal. For example, after
[preparing the worker data](README.md), run the following commands.

```text
use duration.csv
stset spell, fail(censor1=1)
sts graph, gwood
sts graph, by(ui)
sts graph, cna
sts graph, na by(ui)
```

`gwood` requests Kaplan–Meier survival with pointwise log-log limits.
`cna` requests Nelson–Aalen cumulative hazard with pointwise log limits.
The default level is 95%. To compare failure probabilities at a
different level, try `sts graph, failure ci level(90) by(ui)`. The
[table example](tables.md) explains the sample and the estimates.
`sts graph` uses those same rows and leaves the data and model intact.

## Reading the figure

The [worker script](graphs.td) follows Figures 17.3–17.6 in Cameron
and Trivedi (2005), §17.11, pp. 604–606. Compare the [authors'
program](https://cameron.econ.ucdavis.edu/mmabook/mma17p4duration.do).

| Figure | File | What to compare |
| --- | --- | --- |
| 17.3 | `survival.svg` | Survival until full-time work, with limits |
| 17.4 | `survival_ui.svg` | Survival by unemployment insurance status |
| 17.5 | `hazard.svg` | Cumulative hazard of full-time work, with limits |
| 17.6 | `hazard_ui.svg` | Cumulative hazard by insurance status |

Each horizontal segment carries the preceding estimate up to the next
exit. At a tied exit the vertical segment incorporates all failures at
once. Each group curve ends at its final observed exit. Counts under
the curves help interpret the sparse tail.

| Workers at risk | 0+ | 7 | 14 | 21 | 28 |
| --- | ---: | ---: | ---: | ---: | ---: |
| All | 3,343 | 1,196 | 415 | 109 | 4 |
| Without UI | 1,495 | 265 | 91 | 28 | 0 |
| Received UI | 1,848 | 931 | 324 | 81 | 4 |

Time is in two-week units. At 0+ the table counts subjects who enter
at zero. At each positive tick t it counts subjects with entry < t ≤ exit
just before the events. At 28 all four remaining workers received UI.
All four are censored there. The comparison is descriptive. Competing exits
are censored for this cause-specific analysis, and the two groups may
differ on many other characteristics.

The [strike script](../mma17p1km/graphs.td) uses the short `gwood` and
`cna` calls in [the strike program](https://cameron.econ.ucdavis.edu/mmabook/mma17p1km.do).
`strikes_survival.svg` covers the Figure 17.1 survival curve on p. 575.
`strikes_hazard.svg` covers the separate cumulative hazard graph in the
program. The last strike ends at 235 days, leaving zero survival.
Greenwood uncertainty is then undefined. The confidence envelope stops at
the pre-jump value, and the survival estimate drops to zero. Cumulative
hazard and its limits remain finite.

See [equality tests](tests.md) for a log-rank test of the worker curves
with optional comparisons within strata.

## Reproduce all six files

Build `cargo build --locked --release` at the repository root. Start in a
fresh directory with `ema1996.dta`, `duration.csv` from the [worker
preparation](README.md) and `strikes.csv` from the [strike
preparation](../mma17p1km/baseline.md#run). Keep the exact original order.

```sh
repo=/absolute/path/to/tabdat-explore-rs
bin="$repo/target/release/tabdat-explore-rs"
worker="$repo/examples/mma17p4duration"
strike="$repo/examples/mma17p1km"
"$bin" --json -f "$worker/graphs.td" > duration_graphs.json
"$bin" --json -f "$strike/graphs.td" > strikes_graphs.json
```

`saving("new.svg") noopen` publishes one SVG without replacing any
existing path. Run `--text` in a separate directory with fresh output
paths for a terminal preview and the same SVGs. The preview uses a thin
and a thick line for two groups, numbers for larger overlays, `+` for an
overlap and dots for limits. The structured output keeps the exact exit
times, counts and uncertainty even where terminal cells coincide.

## Verify the curves

The development check uses R with `foreign` and `survival` plus Python
3.10 or newer with its standard library.

```sh
Rscript "$worker/tables_reference.R"
Rscript "$strike/baseline_reference.R"
python3 "$worker/check_graphs.py"
```

The [audit](check_graphs.py) pins both prepared CSVs, checks ordered
source positions, recomputes the 42 risk cells from raw times and compares
446 curve rows with independent `survfit` estimates. It projects every
horizontal run, jump and confidence polygon from the R reference, checking
3,616 SVG vertices including the repeated polygon boundaries. Counts are
exact. A scaled tolerance of 1e−12 permits R decimal output and summation
order. The largest error divided by 1 + |reference| was 2.47e−15. SVGs
encode five decimals. Allow 0.00000501 pixels for rounding and arithmetic.
The largest error was 0.000004983 pixels, rounded up. Debug and release
JSON, text and SVG files agreed byte for byte.

The [offline CLI checks](../../tests/cli_survival_graph_contract.rs)
exercise both scripts, ties, limit termination, XML escaping, a failed
save and name collisions. These are native curves with a risk table.
Historical WMF styling, smoothed hazards, covariate adjustment and
simultaneous confidence bands are outside this comparison.

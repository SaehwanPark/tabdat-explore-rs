# How long until full-time re-employment?

Reproduce Tables 17.6 and 17.7 in Cameron and Trivedi (2005), §17.11,
pp. 603–605, using the [authors' March 2005 program](https://cameron.econ.ucdavis.edu/mmabook/mma17p4duration.do).
The sample has 3,343 one-record spells, 1,073 full-time events and 20,887
two-week units of observed time. A spell without a full-time event is
censored at its recorded exit for these cause-specific calculations.
This includes all 102 records with all four status indicators equal to zero.

```text
use duration.csv
stset spell, fail(censor1=1)
summarize spell censor1 censor2 censor3 censor4 ui reprate disrate tenure logwage
sts list
sts list, na
sts list, by(ui)
sts list, na by(ui)
```

The [script](tables.td) checks keys, complete data, valid times, binary UI
and mutually exclusive status flags before producing a table. It saves the
overall product-limit and cumulative hazard curves with pointwise 95%
limits and the curves for each worker's UI group in `duration_tables.csv`.

## Interpret a risk set

The first interval starts with 3,343 workers. Full-time events account
for 294 exits and another 246 are censored. Survival after this interval
is 1 − 294/3343, about 0.9121. The next risk set has 2,803 workers.
At interval 28 just four workers remain at risk. All four are censored.
The final product estimate stays at 0.3098 and the Nelson–Aalen cumulative
hazard stays at 1.1325. This tail has little information.

| UI status | Workers | Full-time exits | Other exits | Distinct exit times |
| --- | ---: | ---: | ---: | ---: |
| No UI | 1,495 | 576 | 919 | 26 |
| Received UI | 1,848 | 497 | 1,351 | 28 |

The UI comparison is descriptive. These curves treat competing exits
as censoring and estimate net survival. For probabilities in the presence
of competing exits see the [Aalen–Johansen example](../mma19p1comprisks/cif.md).
See the [survival table guide](../mma17p2kmextra/sts.md) for Greenwood,
Aalen and the handling of ties and boundary values.

[Figures 17.3–17.6](graphs.md) plot both tables with numbers at risk
and compare the curves by UI status.

[Survival summaries](../mma17p2kmextra/summary.md) compare person-time
rates and first-crossing quartiles on the same records with `stsum, by(ui)`.

## Verify the original sample

Build with `cargo build --locked --release`. In a fresh directory follow
the [data preparation](README.md) through `prepare.R`. Keep the program,
log, original DTA and prepared CSV. The ASC omits a source column.
Run the native workflow there.

```sh
repo=/absolute/path/to/tabdat-explore-rs
ex="$repo/examples/mma17p4duration"
"$repo/target/release/tabdat-explore-rs" --json -f "$ex/tables.td" > duration_tables.json
```

To audit the output, use R with `foreign` and `survival` and Python 3.10+.

```sh
Rscript "$ex/tables_reference.R"
python3 "$ex/check_tables.py"
```

The [reference](tables_reference.R) reads the DTA independently, computes
the ten sample summaries with sample SDs and counts each risk set and
failure directly. It fits `survfit` in the pooled and UI samples. The
[audit](check_tables.py) pins all three original files and checks 50
printed descriptive fields and 448 printed survival and hazard fields.
Integer counts are exact. Rounding tolerances follow the last printed
digit. The original numbers are from the companion log.

R comparisons cover 164 curve rows and 26,744 generated fields including
the data underlying Figures 17.3–17.6. Every input cell is checked in
source order. A tolerance of 1e−12 times 1 + |reference| permits decimal
rounding and different summation order. The largest scaled error was
7.87e−15. The [offline test](../../tests/cli_sts_contract.rs) checks
group counts, overlapping causes, retained unclassified spells and
no overwrite of an earlier export on a separate 400-row fixture.

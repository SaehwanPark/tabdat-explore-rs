# Observed exit and survival time

In the 80-spell [artificial example](README.md), half of observed exits
occur by day 45. Many are censored. The estimated survival probability
after day 45 is still 0.8171. It first drops to one half or less on day
50, so the estimated median survival time is 50. The median observed
exit is 45. Both figures appear in the authors' March 2005 log.

```text
use censored.csv
stset duration, fail(failed=1)
stsum
stdes
```

`stsum` uses a Kaplan–Meier curve to find the first failure times where
survival is at most 0.75, 0.50 and 0.25. These are the 25th, 50th and
75th percentiles. A flat segment contributes its first crossing time.
If the curve never reaches a threshold the corresponding quartile is
missing. This follows the [first-crossing convention](https://www.stata.com/manuals/ststsum.pdf).
The incidence rate divides the number of failures by the sum of time at
risk. Its units depend on the time scale used in `stset`.

`stdescribe` (also `stdes`) summarizes records, first entry, final exit,
time at risk and failures per person. With `id()` it checks each person's
ordered intervals. Time before the first entry and gaps between records
are excluded from time at risk. The distribution of time spent in gaps
covers only people who have gaps. Adjacent intervals are allowed.
`stdescribe` counts recurrent events. `stsum` uses first-event histories
and requires a subject's last record to be the only possible failure.

## Displaced workers

The [employment script](../mma17p4duration/summary.td) declares `spell`
as the exit in two-week units and `censor1` as full-time re-employment.
It runs `stdes` and `stsum, by(ui)`. These use the same 3,343 spells as
[Tables 17.6 and 17.7](../mma17p4duration/tables.md). The authors'
program reports `stdes`. The grouped summary extends that example.

| UI status | Subjects | Time at risk | Failures | Rate | 25% | 50% | 75% |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| No UI | 1,495 | 6,135 | 576 | 0.09389 | 2 | 9 | NA |
| Received UI | 1,848 | 14,752 | 497 | 0.03369 | 9 | 20 | NA |
| Pooled | 3,343 | 20,887 | 1,073 | 0.05137 | 5 | 15 | NA |

The median recorded exit is five intervals. The pooled product-limit
median is 15 intervals. The curves do not reach the third quartile.
Interpret these net durations under independent censoring. The UI
comparison is descriptive. Membership is fixed within subjects and the
total row estimates the pooled curve from all eligible records.

## Verify the results

Build with `cargo build --locked --release`. Prepare three CSVs in an
empty working directory with the linked preparation steps. Keep the
two MMA author logs under their original names.

- [Artificial spells](README.md#run-and-audit-the-original-input) provide
  `censored.csv` and `mma17p2kmextra.txt`.
- [Displaced workers](../mma17p4duration/README.md) provide `duration.csv`
  and `mma17p4duration.txt`.
- [The external Stanford replay](../heart-cox/README.md#reproduce-and-verify)
  provides `observations.csv` for 172 records on 103 people.

```sh
repo=/absolute/path/to/tabdat-explore-rs
bin="$repo/target/release/tabdat-explore-rs"
for name in mma17p2kmextra mma17p4duration heart-cox
do
  "$bin" --json -f "$repo/examples/$name/summary.td" > "$name.release.json"
done
```

For the independent audit use R with `survival` and Python 3.10+.

```sh
ex="$repo/examples/mma17p2kmextra"
Rscript "$ex/summary_reference.R"
python3 "$ex/check_summary.py"
```

The [R reference](summary_reference.R) reads the fitted `survfit` steps
directly, avoiding interpolation across a plateau. It also aggregates the
individual records before computing descriptive statistics. The
[check](check_summary.py) pins both source logs, checks 58 printed cells
and compares 100 R values. Counts, medians, attained quartiles and
missingness are exact. Published decimals allow half a printed unit
plus 1e−12. For R means and rates, 1e−12 times 1 + |reference| covers
different floating-point summation and text conversion. The largest
scaled error was 7.35e−16. Both builds agreed in JSON and text.

[Separate negative controls](../../crates/tabdat-runtime/tests/survival_summary_contract.rs)
cover incomplete group assignments, invalidated declarations and recurrent
failures. No weights, quantile confidence limits or time-varying groups
are included.

# Declare survival times once per table

The authors use `stset dur` for [566 strikes](https://cameron.econ.ucdavis.edu/mmabook/mma17p1km.do)
and `stset duration, fail(failed=1)` for [80 artificial spells](https://cameron.econ.ucdavis.edu/mmabook/mma17p2kmextra.do).
These spell definitions lead to different risk sets. Treating the 32
censored spells on day 45 as failures would change survival on that day.

```text
use censored.csv
stset duration, fail(failed=1)
stcox, kp
predict km, kpsurvival interval
predict h, cumhaz interval
```

`stset` stores column roles. It adds no columns and preserves row order.
`stcox, kp` fits a baseline without slopes. `km` estimates the fraction
surviving beyond each observed duration. `h` estimates the cumulative
hazard. Both estimates carry forward across censor-only times. Greenwood
standard errors and log-log limits for the product estimate are missing
where survival reaches zero. The [script](declared.td) also saves standard
errors and martingale residuals in original order.

For [strikes](../mma17p1km/declared.td), `stset dur` uses one event at
each exit. It also works with `streg gdp, dist(weibull)`. This additional
fit checks the all-events regression path. Its GDP slope of about 2.461
is per unit on the supplied GDP scale. It is an association estimated on
these 566 spells. The authors' baseline comparison has no GDP slope.

## Inspect and change the declaration

Use `status` to see the saved column names and `stset` to check the current
sample. `stset, clear` removes the roles while preserving any fitted model.
You can still supply both the time and `failure()` directly on a fit.

For split records use `stset stop, failure(event) enter(start) id(id)`.
The [Stanford script](../heart-cox/declared.td) validates 172 intervals
on 103 subjects, including 69 subjects with multiple records. It finds
zero gaps, 31,954 units of time at risk and 75 events at 62 times. Entry
is excluded and exit included. Gaps are counted and overlap fails.
A subject can have more than one event. Request `cluster(id)` on `stcox`
to allow dependence within patients. `id()` alone checks the histories.
Both fitted models and the exported scores agree with the explicit
[Stanford example](../heart-cox/README.md). Run that example in a fresh
directory substituting `declared.td` for `heart.td` and `check.py --declared` for `check.py`.

Supply distinct columns. The event indicator must be exactly 0 or 1.
Recode other causes first. The declaration excludes missing or nonfinite
times or events, then checks values on all remaining rows before any
model-specific exclusions. It requires 1 to 10,000 complete intervals.
An event-free declaration is valid. A fit needs a failure. Parametric
fits require single spells and entry at zero. See the
[command contract](../../docs/reference/command-results.md#survival-declarations)
for table switching, stale data and prediction.

## Reproduce the MMA comparisons

Build with `cargo build --locked --release`. In a fresh directory prepare
only `censored.csv` from [the artificial input](README.md#run-and-audit-the-original-input)
and `strikes.csv` from [the strike data](../mma17p1km/baseline.md#run).
Keep both files in that directory. Run the native analysis there.

```sh
repo=/absolute/path/to/tabdat-explore-rs
bin="$repo/target/release/tabdat-explore-rs"
art="$repo/examples/mma17p2kmextra"
strikes="$repo/examples/mma17p1km"
"$bin" --json -f "$art/declared.td" > mma17p2kmextra.json
"$bin" --json -f "$strikes/declared.td" > mma17p1km.json
```

For independent verification only, use R with `survival` and Python 3.10+.

```sh
Rscript "$art/reference.R" censored.csv reference.csv
Rscript "$strikes/baseline_reference.R"
Rscript "$strikes/declared_reference.R"
python3 "$art/check_declared.py"
```

Each check requires exact source order, unchanged input values, identical
row membership and exact event and risk counts. For the 80-spell example
the script checks 40 failures at five times over 3,170 days, including
predictions at four censor-only times. For strikes it checks 566 failures
at 141 times over 24,691 days. In total it compares 5,814 prediction
fields including missing limits against R and direct event-minus-hazard
residuals. For Weibull it checks 13 fields including the log likelihood,
PH coefficients, log shape and full joint covariance. R's `survreg`
fits accelerated failure time coefficients. Divide their negatives by
the scale, negate log scale and transform covariance by the full Jacobian.

The tolerance is `1e-10 * (1 + |reference|)` for reference text rounding,
risk-set summation and optimizer differences. Both builds matched with
maximum scaled error below `4e-15` using R survival 3.8-12. This check
covers the two spell definitions and the new fitted paths. The separate
[source audit](README.md) checks the authors' printed numbers.

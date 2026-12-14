# Kaplan–Meier tables and Nelson–Aalen hazards

Of the 58 spells at risk on day 45 in the artificial data, 32 leave
observation without a failure. Survival stays at 0.8171. On day 50 all
26 remaining spells fail. Survival reaches zero and the last Greenwood
standard error and confidence limits are undefined. The cumulative hazard
rises from 0.1956 to 1.1956.

```text
use censored.csv
stset duration, fail(failed=1)
sts list
sts list, na
sts gen surv = s
sts gen lbsurv = lb(s)
sts gen ubsurv = ub(s)
sts gen cumhaz = na
sts gen haz = h
```

The [censored script](sts.td) and [strike script](../mma17p1km/sts.td)
also export standard errors, cumulative hazard limits and the estimated
probability of failure by each observed exit time. The strike data use
`stset dur` because all exits are events. See the two original programs
for [artificial spells](https://cameron.econ.ucdavis.edu/mmabook/mma17p2kmextra.do)
and [strikes](https://cameron.econ.ucdavis.edu/mmabook/mma17p1km.do).
The table numbers in the strike source conflict. The check targets the
March 2005 commands and their printed results.

For an empirical comparison by unemployment insurance status, use the
[3,343-spell Tables 17.6 and 17.7 workflow](../mma17p4duration/tables.md).

## Read a row

At each distinct exit t, count n intervals with entry < t ≤ exit and d
failures. Count censors at t in n. A new interval that starts at t first
contributes after t. When one subject's records touch, the earlier exit
is a continuation. With a gap the earlier observation ends and follow-up
resumes at the next entry. Each subject can fail only at the final exit
in these first-event curves. Use `id()` on `stset` to check histories.

- `s` multiplies the factors 1 − d/n. `f` is 1 − S.
- `h` is d/n, the jump at this time. `na` adds the jumps. Do not divide
  the jump by the time since the previous event.
- Wrap `s`, `f` or `na` in `se()`, `lb()` or `ub()`. The default 95%
  pointwise limits use log-log survival and log cumulative hazard.
  Greenwood variance for S is S² times the sum of d/[n(n−d)].
  Variance for H is the sum of d/n². There is no degrees-of-freedom
  adjustment. Failure bounds complement survival bounds in reverse order.

Before the first event, survival is one, cumulative hazard is zero and
each interval equals its estimate. A censor-only exit preserves both
curves with zero jump. Once a risk set fails completely, survival stays
zero, even if new subjects enter later. Its uncertainty and that of 1−S
are missing. Interpret the curves under independent subjects and
noninformative censoring and entry. No extrapolation beyond follow-up.

For a fixed group variable use `sts list, by(group) level(90)` or
`sts gen s90 = lb(s), by(group) level(90)`. A generated column is aligned
to input order with missing values on excluded rows. It uses the group
curve through exit even for delayed entry. A retained Cox prediction
with delayed entry instead conditions on the current entry time.

## Reproduce the checks

Build the release binary. Start in an empty directory. Prepare just the
inputs `censored.csv` and `strikes.csv` and keep both author logs as
`mma17p2kmextra.txt` and `mma17p1km.txt`. Follow the
[artificial data](README.md#run-and-audit-the-original-input) and
[strike data](../mma17p1km/baseline.md#run) preparation steps.
All files are external. Run the two analyses first.

```sh
repo=/absolute/path/to/tabdat-explore-rs
bin="$repo/target/release/tabdat-explore-rs"
art="$repo/examples/mma17p2kmextra"
strikes="$repo/examples/mma17p1km"
"$bin" --json -f "$art/sts.td" > mma17p2kmextra.json
"$bin" --json -f "$strikes/sts.td" > mma17p1km.json
```

The optional audit needs R with `survival` and Python 3.10+.

```sh
Rscript "$art/reference.R" censored.csv reference.csv
Rscript "$strikes/baseline_reference.R"
python3 "$art/check_sts.py"
```

The [audit](check_sts.py) pins the two author logs by SHA256 and checks
all 1,272 printed fields, including absent endpoint limits. It compares
counts exactly and allows half the last printed digit plus 1e−12.
R and direct d/n arithmetic independently check 300 table rows and 6,460
generated fields over 80 artificial and 566 strike spells. The scaled
tolerance 1e−12 accommodates reference text rounding and summation.
The largest observed error divided by 1 + |reference| was 2.42e−15.

A separate [staggered-entry reference](../../crates/tabdat-stats/tests/fixtures/survival_table/reference.R)
checks 90% limits pooled and by group. The [CLI test](../../tests/cli_sts_contract.rs)
runs the same scripts on small controls with an initial censor, tied
failures and censoring, and a censored tail. Invalid histories and name
collisions stop the script before later exports. No unrestricted Stata
program execution, simultaneous bands or adjusted curves are implied.

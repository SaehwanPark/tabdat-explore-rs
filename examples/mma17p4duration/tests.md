# Do re-employment curves differ by UI status?

[Plot the curves](graphs.md) for the 3,343 workers in Cameron and
Trivedi (2005), §17.11, then compare the groups at the event times.
These tests extend the comparison in Figures 17.4 and 17.6. The
[companion program](https://cameron.econ.ucdavis.edu/mmabook/mma17p4duration.do)
shows the figures. It does not print these tests.

```text
use duration.csv
stset spell, fail(censor1=1)
sts test ui
sts test ui, strata(female)
```

Each worker has one recorded spell. Full-time re-employment is the event.
Other exits are censored. There are 1,073 events in 20,887 two-week units
of observed time. See the [sample and table checks](tables.md) for the
102 records with all four status flags zero.

## Read the log-rank result

| Group | Workers | Observed events | Expected under equal hazards | Score |
| --- | ---: | ---: | ---: | ---: |
| No UI | 1,495 | 576 | 347.2067 | 228.7933 |
| Received UI | 1,848 | 497 | 725.7933 | −228.7933 |

Expected counts reflect the changing numbers at risk at 24 distinct
event times. The no-UI group has more full-time exits than expected
under the null. The joint statistic is 247.6590 on one degree of
freedom, with an upper-tail probability of 8.41e−56. Comparing the UI
groups separately within each value of `female` and then adding their
scores and covariance gives 247.5106 on one degree of freedom. The
stratified calculation uses 45 distinct combinations of stratum and
event time. It permits the baseline hazard to differ between strata.

A difference in these cause-specific rates is an association. Insurance
receipt is observational. Competing exits affect membership of the risk
sets. For the probability of a particular type of exit in the presence
of other causes see [competing risks](../mma19p1comprisks/cif.md).

## Choose a test

The null is equality of group hazards at the observed failure times,
within strata if specified. Assume independent people and noninformative
entry and censoring within the relevant groups. Choose a weight before
inspecting the results. The log-rank test is sensitive to proportional
alternatives. Crossing curves may conceal differences. The risk-count
weights often emphasize early failures and can be sensitive to differing
censoring patterns. The following statistics describe the same sample.

| Option | Failure-time weight | Pooled χ² | Stratified χ² |
| --- | --- | ---: | ---: |
| `logrank` (default) | 1 | 247.6590 | 247.5106 |
| `wilcoxon` | n | 344.6992 | 331.0659 |
| `tware` | √n | 316.7966 | 316.2246 |
| `peto` | Product of 1 − d/(n + 1) through t | 292.8295 | 292.2745 |

At each failure time in a stratum, n subjects are at risk and d fail.
Entry must be strictly earlier. A same-time censoring contributes to n.
The expected number in group i is d pᵢ where pᵢ is that group's share of
n. The score adds the weighted differences between observed and expected
events. The displayed event counts are unweighted for every test.

The covariance contribution is the square of the weight times
d(n − d)/(n − 1) times `diag(p) − p p′`. This uses sampling without
replacement for ties. A risk set with one subject or with all subjects
failing contributes no information. Reset the weights at the beginning
of each stratum. See the [Stata methods and formulas](https://www.stata.com/manuals/stststest.pdf)
for the tests and the [R survival documentation](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/survdiff.html)
for the log-rank reference.

Scores sum to zero. For G groups, remove the component with the
largest variance, scale to correlation, and solve the remaining
system by Cholesky decomposition. The quadratic form uses an asymptotic
χ² reference with G − 1 degrees of freedom. Each group needs a connection
to every other group through informative risk sets. An unidentifiable or
numerically singular test fails. A stratum without events stays in the
sample and contributes zeros. Fixed, complete keys are required on
eligible intervals. The first-event and split-record rules match
[`sts list`](../mma17p2kmextra/sts.md). Two to 32 groups and up to
10,000 intervals are supported. No case weights or trend contrasts.

## Reproduce the checks

Build `cargo build --locked --release` in the repository. In a fresh
directory, prepare the [worker data](README.md) and retain `ema1996.dta`
and `duration.csv`. Run the [eight comparisons](tests.td).

```sh
repo=/absolute/path/to/tabdat-explore-rs
ex="$repo/examples/mma17p4duration"
"$repo/target/release/tabdat-explore-rs" --json -f "$ex/tests.td" > tests.json
"$repo/target/release/tabdat-explore-rs" --text -f "$ex/tests.td"
```

For development checks, use R with `foreign` and `survival` plus Python
3.10 or newer. Run these commands in the same data directory.

```sh
Rscript "$ex/tests_reference.R"
python3 "$ex/check_tests.py"
```

The [R reference](tests_reference.R) reads the original DTA and calls
`survdiff` with and without strata. It independently scans risk sets
to compute all four tests using the finite population covariance of
group indicators. The [audit](check_tests.py) pins the prepared CSV,
checks exact sample membership and counts and compares all scores,
expectations, covariance entries and χ² values. The largest scaled
error across 72 fields was 8.05e−15. Allow 1e−12 times 1 + |reference|
for decimal output and accumulation order. All eight upper tails are
compared with relative tolerance 1e−11 because the tail is sensitive to
small changes in the statistic. Maximum relative error was 1.30e−12.
Debug and release results agreed byte for byte.

An [offline reference](../../crates/tabdat-stats/tests/fixtures/survival_rank/reference.R)
enumerates all possible allocations of the d failures to n at-risk
people in a three-group, three-stratum control with late entry, ties,
an empty event stratum and complete risk set depletion. The
[statistical tests](../../crates/tabdat-stats/tests/survival_rank.rs)
also check a split interval, a hand calculation, group permutations,
a disconnected design, a null score and the group limit.

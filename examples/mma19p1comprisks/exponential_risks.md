# Exponential competing risks with and without heterogeneity

[Table 19.2, p. 659](../../docs/reference/mma-illustrations.md) compares
full-time, part-time and unknown-status re-employment with three separate
exponential regressions under each specification. The
[authors' program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)
disables the inverse-Gaussian block. Its third command omits the frailty
option and the saved name differs from the name requested in the table.
[This script](exponential_risks.td) follows the printed column headings,
applying independent inverse-Gaussian mixing to all three hazards in
the second group.

## Run and inspect the predictions

Run from the repository root, keeping the printed directory for inspection.
The [shared preparation](../mma18p1heterogeneity/duration_source.td)
reads the authors' binary directly, preserves row positions, checks
the disjoint indicators and forms both UI interactions.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma19p1comprisks"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/ema1996.dta" -o ema1996.dta
"$bin" --json -f "$p/exponential_risks.td" > fitted.jsonl
```

All six fits retain 3,343 spells, 20,887 two-week intervals of exposure,
an intercept and 40 slopes. Each event contributes a density for the
observed cause and survivor terms for its competitors. The 1,255
still-jobless observations and 102 with all flags zero contribute
survival for all three. Independent external censoring is assumed.

| Cause | Events | Ordinary log likelihood | Mixed log likelihood | Frailty variance | Robust SE |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full time | 1,073 | −2700.690270 | −2696.489303 | 0.206653 | 0.070643 |
| Part time | 339 | −1250.544636 | −1248.964850 | 0.778314 | 0.443917 |
| Unknown status | 574 | −1742.396439 | −1742.187854 | 0.103266 | 0.133883 |
| Combined | 1,986 | −5693.631346 | −5687.642006 | | |

These are log-time likelihoods. Each includes the sum of log times
for that cause's events. The last mixture improves the criterion by
only 0.209, with a wide variance interval of [0.00814, 1.31077]. Each
independent mean-one multiplier applies to one spell and one cause.
No shared-frailty or cross-equation covariance is estimated. Variance
zero lies on the boundary, so an ordinary chi-squared LR reference for
adding heterogeneity would be inappropriate.

For a given row of `exponential_risks.csv`, compare `plain_hazard1`
with `ig_hazard1` at its recorded duration. The second hazard integrates
out frailty and declines at fixed X. `ig_xb1` is the conditional log
rate at frailty one. The suffixes 2 and 3 index the other exits.
Within either specification, total hazard sums the three hazards and
overall survival multiplies the three net survivors. One minus a single
net survivor ignores the possibility of earlier competing events. Use
[`stcif`](cif.md) for observed cumulative incidence by cause. The
[Chapter 18 comparison](../mma18p1heterogeneity/duration_models.md)
gives the mixing formulas and a conditional ratio interpretation.

## Independent checks

Use R with `foreign` and `jsonlite` in the same shell. The checker pins the
[original data](https://cameron.econ.ucdavis.edu/mmabook/ema1996.dta) and
[author log](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.txt)
by SHA-256.

```sh
curl -fsSL "$base/mma19p1comprisks.txt" -o mma19p1comprisks.txt
Rscript "$p/check_exponential_risks.R" fitted.jsonl
```

The [checker](check_exponential_risks.R) uses the independent
[QR and BFGS reference](../mma18p1heterogeneity/duration_reference.R)
for six full and six slope-null fits. It verifies sample positions, all
estimates, robust inference, 10,335 joint covariance entries, 80,232
cause-specific and 13,372 combined predictions. It reconstructs each
total log likelihood directly from the hazard of the observed event and
the three cumulative hazards. The same [numerical bounds](../mma18p1heterogeneity/duration_models.md)
apply. Robust scores use N/(N−1). The [CLI tests](../../tests/mma19_exponential_risks.rs)
use simulated spells and check rejection of an absent cause before fitting.

All 48 compact log entries for ordinary exponential hazards match
within half a displayed unit. The log has no fitted mixed columns.
Both likelihood totals and all six transition counts agree with the
printed table. All 42 printed SEs and 17 of the 42 printed coefficients
agree by nearest rounding. For the first tenure estimate, printed as
zero, the checker uses the three decimals of the companion table.
Another 17 coefficients agree if truncated toward zero at their displayed
precision. This arithmetic observation does not identify how the table
was produced. Eight estimates differ under both conventions.

| Specification | Cause | Coefficient | Printed | Refit |
| --- | --- | --- | ---: | ---: |
| Ordinary | Full time | DR × UI | −0.198 | −0.199064 |
| Ordinary | Part time | DR | −0.959 | −0.960013 |
| Ordinary | Unknown | RR | −0.600 | −0.601155 |
| Ordinary | Unknown | UI | −0.966 | −0.967268 |
| Mixed | Full time | UI | −1.544 | −1.545132 |
| Mixed | Part time | UI | −1.092 | −1.093293 |
| Mixed | Part time | Log wage | −0.321 | −0.322146 |
| Mixed | Unknown | Tenure | −0.047 | −0.048436 |

For the ordinary columns, the [Poisson offset approach](exponential.md)
provides another check. The inactive block is insufficient to recover
the original software settings behind the mixed results.

# Propensity score diagnostics for NSW/PSID

[Cameron and Trivedi's program](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.do)
for MMA (2005), §25.8.5, identifies **Table 25.5, p. 894** with the DW02
assignment logit restricted to the treated score range. Its
[companion log](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.txt)
also reports DW02 without restriction and two DW99 diagnostics.
[Run all four](score_balance.td) with the [`psbalance` command](../../docs/commands/psbalance.md).

[Compare the six intervals in Table 25.5](distribution.md). Only DW02
with corrected flags agrees across the eight designs. The DW99 caption
conflicts with both the counts and the surrounding discussion.

Continue to [Table 25.6 matched earnings comparisons](matching.md) to see
how support, ties and control reuse affect the observed differences.
[Resample those comparisons](bootstrap.md) to inspect their variability.
For [Table 25.7 and the original study](study.md), change the intercept,
restore the supplied flags and compare the rules for empty neighborhoods.

## Reproduce

Build with `cargo build --locked`. From a fresh directory containing the
[ASCII data](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1) and the
linked log, set `repo` to the checkout. Keep the original bytes. Python and
base R are development tools for preparation and validation.

```sh
ex="$repo/examples/mma25p2matching"
python3 "$repo/examples/mma25p1treatment/prepare.py" nswpsid.da1 nswpsid.csv
"$repo/target/debug/tabdat-explore-rs" --json -f "$ex/score_balance.td" > balance.jsonl
Rscript "$ex/score_reference.R" nswpsid.da1 reference
python3 -B "$ex/check_score_balance.py" nswpsid.da1 mma25p2matching.txt balance.jsonl nsw_scores.csv reference
```

Use `--text` in a second fresh directory for the terminal report. Both modes
export `nsw_scores.csv` in source order and refuse to replace an existing file.
For a closer look, load the export and try the following.

```text
use nsw_scores.csv
psbalance treat p02 age_s educ_s black hisp, comsup detail
```

## Population and specification

The sample contains 185 NSW treated people and 2,490 PSID comparisons.
[Preparation](matching_design.td) requires dense ordered source rows, binary
indicators, finite measurements and nonnegative baseline earnings. The
source's two employment flags are kept for audit. Rebuild `u74` and `u75`
from zero 1974 and 1975 earnings as directed by the program. `nodegree`
means fewer than 12 years of schooling.

Both logits include an intercept, age and education with their squares,
marriage, no degree, Black and Hispanic indicators, 1974 and 1975 earnings
and squared 1974 earnings. For numerical scaling, divide age and education
by 10 and earnings by 10,000 before forming squares. DW02 adds both zero
indicators and `u74` times the Hispanic indicator. DW99 adds squared 1975
earnings and `u74` times the Black indicator. The
[May 2005 correction to Table 25.6 footnote b](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
excludes the product of 1974 and 1975 earnings from DW99. The additional
squared 1975 earnings regressor used in some historical DW02 matching
rows is absent from the Table 25.5 fit. The outcome `re78` is retained
for later comparisons and is excluded from both score designs.

Use all 2,675 people for each fit and predict the probability of treatment.
Store both fits for comparison. Each `comsup` report keeps everyone between
the two extreme **treated** scores, inclusive. In DW99 this keeps all 185
treated people. The [empirical intersection example](../mma25p1treatment/nearest_matching.md)
keeps 179, because it also bounds the treated sample by the control range.

## Results and limitations

| Design and sample | Controls | Score mean | SD | Type 2 median | Occupied blocks | Unavailable score tests |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| DW02 treated range | 1,086 | 0.144721 | 0.280951 | 0.009043 | 6 | 0 |
| DW02 full | 2,490 | 0.069159 | 0.207421 | 0.000256 | 7 | 0 |
| DW99 treated range | 1,146 | 0.138877 | 0.275571 | 0.011185 | 139 | 133 |
| DW99 full | 2,490 | 0.069159 | 0.206365 | 0.000639 | 139 | 133 |

Start DW02 at five blocks with two-sided pooled t tests at 0.005, following
the [published score procedure](https://www.stata-journal.com/software/sj2-4/st0026/pscore.ado).
Both samples split at 0.1. Below 0.1 the restricted score test gives
p = 0.276946 and the full sample gives p = 0.001721, triggering another
split at 0.05 in the full sample. In the restricted first block 960
controls share the block with nine treated people. Large count disparities
remain even where no covariate difference is flagged.

DW99 uses the program's `numblo($breps)` with 200 initial blocks. There
are 139 occupied intervals and the highest occupied index is 195, which
explains the number displayed in the log. Of these, 101 lack one arm.
Only six have enough information for a score test. A missing arm,
singleton or zero within-arm variation is reported separately. The two
full-sample reports flag `black` in block 1 (p = 0.001192 and 0.001943).
Neither restricted report has a rejection. The descriptive tests condition
on the fitted scores, selected sample and adaptive blocks. They do not
establish comparability or identify a treatment effect.

## Independent evidence

[Base R](score_reference.R) reads the original ASCII input, rebuilds the
design, fits `glm.fit`, forms the inverse Fisher information at the final
probabilities and computes normal-reference coefficient statistics and
95% limits. It recomputes all assignments with `findInterval` after each
split, calls `t.test(..., var.equal=TRUE)` for testable contrasts and uses
`quantile(type=2)` for score summaries. The [checker](check_score_balance.py)
and [shared checks](audit.py) verify the two snapshots, 29 coefficients,
421 covariance cells, 5,350 probabilities, four ordered assignments,
cutpoints and all 4,087 score/covariate comparisons. That includes 323
testable and 3,764 unavailable cases.

Require exact order, membership, count, status and rejection decisions.
For floating-point fit fields allow `1e-10 + 1e-9 * abs(reference)`, with
zero absolute floor for probabilities and fit p-values. Compare block
statistics with `1e-11 + 1e-9 * abs(reference)`. Independent likelihood
stopping, matrix solves and subtraction of close score means affect the
last digits. The maximum observed relative score discrepancy was
`2.41e-10`, and the largest absolute t-statistic discrepancy was `2.50e-10`
or less.

Separately check 92 displayed score values including support endpoints,
all 291 occupied rows, totals, highest indices
and rejection lists. The counts agree exactly and the values agree within
half the last displayed unit. Each distinct logit table is checked once
in original units. DW02 agrees on 76 of 96 displayed entries and DW99 on
88 of 90. The checker prints and pins the 22 remaining differences. For
example the DW02 `u74` SE is 0.51874124 here and 0.5187391 in the log.
The historical optimizer's precise conventions are unresolved. Keep
the converged reference and its tolerances separate from the old display.

[Integration tests](../../tests/mma25_score_balance.rs) exercise a synthetic
source, reordered or missing inputs, exact decimal bounds, refusal to
overwrite the export and preservation of current and named fits. The
[statistical tests](../../crates/tabdat-stats/src/propensity.rs) cover
cutpoint ties, empty intervals, no overlap, recursive splitting and limits.

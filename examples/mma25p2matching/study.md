# Which matching rule recovers Table 25.7?

MMA p. 896 takes five unadjusted differences from Dehejia and Wahba
(2002), [Table 3, p. 155](https://ajbuckeconbikesail.net/Econ8190/Readings/DehejiaWahba02.pdf#page=5).
Use the rows with replacement and the difference-in-means column.
[Footnote 10 on p. 157](https://ajbuckeconbikesail.net/Econ8190/Readings/DehejiaWahba02.pdf#page=7)
specifies a nearest comparison when a caliper is empty. Dropping those
trainees changes both the sample and the question.

One reconstruction on the [authors' NSW/PSID data](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1)
recovers all five differences at whole-dollar precision, all five
distinct control counts and all 55 reported comparison means at display
precision. The evidence does not identify the historical tie order or
the original bootstrap samples.

## Run

From the repository root, run the [analysis](study.td) in a fresh directory.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma25p2matching"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/nswpsid.da1" -o nswpsid.da1
python3 -B "$p/../mma25p1treatment/prepare.py" nswpsid.da1 nswpsid.csv
"$bin" --json -f "$p/study.td" > study.jsonl
head -1 study_scores.csv
```

Use `--text` in a separate directory for the formatted output. An
existing `study_scores.csv` stops the run before matching. The
[input checks](score_inputs.td) verify the original reversed flags.
Every design uses all 185 trainees and 2,490 controls. The original
row order determines the first tied control. Keep the unrounded
probabilities from `predict`, since rounding can change nearby links.

## Read the first five matched reports

Each trainee has weight 1/185. Average that person's control outcomes,
then average over trainees. Use `equal_treated.difference` in each
`PsMatchResult`. The separate raw pair-frequency contrast weights a
control by its number of links, giving more influence to neighborhoods
with many controls.

| Rule | Distinct controls | Links | Trainees using fallback | Difference | MMA | Historical SE |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Nearest | 56 | 185 | — | 1,890.024 | 1,890 | 1,202 |
| 0.001 | 2,021 | 2,244 | 139 | 1,823.970 | 1,824 | 1,187 |
| 0.0001 | 337 | 466 | 162 | 1,972.825 | 1,973 | 1,191 |
| 0.00005 | 193 | 322 | 166 | 1,927.540 | 1,928 | 1,196 |
| 0.00001 | 85 | 214 | 168 | 1,892.836 | 1,893 | 1,198 |

The widest radius reaches 2,021 distinct controls, but only 46 trainees
have a comparison strictly inside it. The weight distribution gives
19.94 effective controls, and one person carries 11.89% of the control
weight. A large count alone says little about concentration or overlap.

## How the reconstruction works

1. Use the Table 3 logit covariates. Include age, education, both squares,
   marriage, no high-school degree, Black and Hispanic indicators, both
   baseline earnings, **both earnings squares**, both unemployment flags
   and the first flag times Hispanic. Scale as in the
   [score design](README.md). MMA p. 893 describes adding a constant as
   a change from the study. Fit the reconstruction without one.
2. Keep the supplied flags in their original order. The first is one for
   zero **1975** earnings, the second for zero **1974** earnings. This
   is a historical sensitivity calculation. Use the corrected coding
   when a particular year must be identified. The study's NSW row shows
   0.29 and 0.40, consistent with positive 1974 and 1975 earnings. The
   five matched comparison rows instead agree with the supplied flags.
3. Use the full PSID pool. The fitted minimum among trainees is
   0.000212981. There are 1,254 controls below it and 1,007 from that
   minimum to 0.05 exclusive, matching the distribution discussion on
   pp. 155–156. Applying the [companion's restriction](printed.md)
   would exclude potential partners.
4. Run `psmatch re78 treat p_raw, nearest ties(first)` or
   `psmatch re78 treat p_raw, radius(0.001) fallback(nearest) ties(first)`.
   The [strict radius](../../docs/commands/psmatch.md#empty-neighborhoods-and-nearest-ties)
   keeps **every** control inside it. Only an empty radius uses nearest
   selection. The first exact minimum is a reproducible convention.
   The paper does not establish which tied row was chosen.

## What changes the result?

The next 15 reports change the flag coding, intercept or both. The
following values use the same control pool and tie rule throughout.

| Flags | Intercept | Nearest | 0.001 | 0.0001 | 0.00005 | 0.00001 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Supplied | No | 1,890.02 | 1,823.97 | 1,972.82 | 1,927.54 | 1,892.84 |
| Corrected | No | 1,508.40 | 1,374.18 | 1,587.42 | 1,593.76 | 1,616.95 |
| Supplied | Yes | −164.39 | 482.34 | 60.81 | −15.37 | −108.65 |
| Corrected | Yes | 2,317.76 | 2,208.03 | 2,189.07 | 2,144.53 | 2,183.09 |

Reports 21–25 split exact nearest ties. Control counts rise to 60,
2,022, 338, 194 and 88. For the nearest comparison, 19 trainees share
three tied sets of source rows. These are 491 and 492, 497 and 498,
and 815, 825 and 886. All seven have zero 1978 earnings, so the five
equal-person point estimates stay the same. Weights and fixed-weight SEs
can still change. For example, the nearest SE is 1,791.26 with first-row
ties and 1,726.04 with equal splits.

Reports 26–29 drop trainees without an in-radius partner. This leaves
46, 23, 19 and 17 trainees respectively. The widest-radius difference
becomes −669.56. A causal interpretation would require additional
assumptions even if the historical selection were known exactly.

## Uncertainty and verification

The study's Table 3 footnote E attributes its SEs to **500 bootstrap
replications**. The [MMA correction for pp. 895–896](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
warns against inference from these bootstrap entries. They are historical
labels here. TabDat's working SEs hold scores, selection and weights fixed.
The [200-draw companion exercise](bootstrap.md) uses a different design.
None of these numbers supplies a verified confidence interval.

Continue in the same shell for the optional [R reference](study_reference.R)
and [independent audit](check_study.py).

```sh
Rscript "$p/study_reference.R" nswpsid.da1 reference
python3 -B "$p/check_study.py" nswpsid.da1 study.jsonl study_scores.csv reference
```

R 4.6.2 fits four logistic regressions from the original rows with
`glm.fit`. For the no-intercept null use probability 0.5. With an
intercept use the sample proportion. Check 62 coefficient rows, 962
model-based Fisher covariance entries, normal z inference and 10,700
scores. Dense distance matrices, `which.min` and row-normalized weights
check 29 matches, 53 contrasts, 77,575 person records and 19,191 links.
Keys, arm membership, fallback flags, candidate counts and partners
must agree exactly. The [score tolerances](README.md#independent-evidence)
and [matching tolerances](matching.md#validation-and-gaps) account for
optimizer convergence, matrix solves and summation order. The largest
relative score discrepancy was below 5.3e-12. Historical display checks
allow half the last printed unit.

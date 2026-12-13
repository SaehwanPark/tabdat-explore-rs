# NSW treated people and CPS controls

The second part of the [MMA §25.8 supplement](https://cameron.econ.ucdavis.edu/mmabook/mma25p3extra.do)
uses 185 NSW treated people and 15,992 CPS controls. The original
[experiment](README.md) used the same 185 treated people and 260 experimental
controls. Replacing the comparison group changes the question. The CPS
differences are observational. Balance on measured predictors cannot establish
exchangeability or rule out unmeasured confounding.

The [resampling comparison](cps_bootstrap.md) holds sampled rows fixed across designs.

## What changes with the assignment model

[Run the comparisons](cps.td). DW02 and DW99 have identical predictor sets
in a different order. The largest absolute score change between them was
below 1.2e-14. BI02 changes the predictors. Each row below uses controls
inside the inclusive treated score range. Earnings differences are in 1978
dollars. The count in each arm is the number of people who contribute.

| Design | Method | Treated | Controls | Difference | Fixed-weight SE |
| --- | --- | ---: | ---: | ---: | ---: |
| DW02 and DW99 | Nearest | 185 | 155 | 730.380 | 1,049.321 |
| DW02 and DW99 | Radius, equal treated | 67 | 1,027 | 40.948 | 1,245.360 |
| DW02 and DW99 | Radius, pair frequency | 67 | 1,027 | −2,935.932 | 888.041 |
| DW02 and DW99 | Gaussian | 185 | 3,856 | 1,267.716 | — |
| DW02 and DW99 | Strata | 185 | 3,856 | 1,505.512 | 734.270 |
| BI02 | Nearest | 185 | 147 | 1,214.888 | 988.298 |
| BI02 | Radius, equal treated | 65 | 1,089 | 700.668 | 1,244.496 |
| BI02 | Radius, pair frequency | 65 | 1,089 | −3,094.104 | 857.247 |
| BI02 | Gaussian | 185 | 5,169 | 881.520 | — |
| BI02 | Strata | 185 | 5,169 | 1,538.713 | — |

The strict radius 0.0001 admits fewer than 40% of treated people in every
design. Averaging control outcomes inside each treated person's match
gives a different result from weighting controls by their total link counts.
The source uses the second convention. Gaussian weights use bandwidth 0.06.
Nearest ties split equally. The [fixed-weight diagnostics](../../docs/commands/psmatch.md)
condition on the scores, selection and reuse. Kernel has no such SE. A
singleton in BI02 stratification leaves the aggregate SE unavailable.

## Run and verify

Build with `cargo build --locked`. Download the original
[CPS DTA](https://cameron.econ.ucdavis.edu/mmabook/propensity_cps.dta)
to a new directory. For the independent checks add the
[treated DTA](https://cameron.econ.ucdavis.edu/mmabook/nswre74_treated.dta),
[CPS ASCII export](https://cameron.econ.ucdavis.edu/mmabook/propensity_cps.asc)
and [companion log](https://cameron.econ.ucdavis.edu/mmabook/mma25p3extra.txt).
Retain the original bytes. Set `repo` to the checkout and run from that
directory. Both text and JSON runs write `cps_scores.csv` without overwrite.

```sh
ex="$repo/examples/mma25p3extra"
"$repo/target/debug/tabdat-explore-rs" --json -f "$ex/cps.td" > cps.jsonl
Rscript "$ex/cps_reference.R" . cps-reference
python3 -B "$ex/check_cps.py" . cps.jsonl cps_scores.csv cps-reference
```

The [design](cps_design.td) uses one-based source positions in the DTA,
checks the arm order and all original flags, and widens the three stored
earnings columns for export. The DTA flags `u74_raw` and `u75_raw` mean
positive earnings. The program rebuilds `u74` and `u75` as zero-earnings
indicators. [The R design](cps_design.R) verifies the 185 original treated
rows and the alternate ASCII multiset, whose within-arm order and earnings
precision differ. Generated earnings products are rounded once to binary32
before rescaling, as in the source's default generated variables. The
logits use decades of age and education and earnings in $10,000 units.

The [score checks](../../docs/commands/psbalance.md) start at five blocks
with alpha 0.005. DW02 and DW99 give 8 restricted and 13 unrestricted
blocks, without rejected covariate tests. BI02 has 10 and 14 blocks. The
Black indicator times the zero-1974-earnings flag fails in block 3 on
support and block 7 on the full sample, as logged. The first restricted
BI02 interval starts at the observed treated minimum. The historical table
shows zero as its nominal grid origin. All 66 occupied block memberships
and counts agree with the independent reference. Matching by strata
uses the original unrestricted partition before limiting the controls.

## Evidence and historical discrepancies

The [R reference](cps_reference.R) uses `foreign`, `glm.fit`, the inverse
Fisher matrix, pooled two-sided tests and dense matching weights. The
[checker](check_cps.py) covers all 255 summary cells, 48,531 fitted scores,
619 covariance cells, 837 testable and 105 unavailable block comparisons,
194,124 person records and 15 outcome differences. It checks the 52
printed matching numbers and 8 blanks directly. Data and scores have
relative bounds of 1e-13 and 1e-9, respectively, allowing for decimal
exports and likelihood termination. The shared [score](../mma25p2matching/README.md)
and [matching](../mma25p2matching/matching.md) checks preserve exact
memberships, links and applicability checks. [Synthetic tests](../../tests/mma25_nsw_experiment.rs)
also cover reordered arms and missing earnings.

Across the six printed assignment tables, 480 of 552 numerical entries and
134 of 138 score summaries and endpoints match the converged fits at
display precision. An [independent diagnostic](iteration_probe.R) starts at
the intercept-only logit and halves the first Fisher step until the
likelihood increases. In the diagnostic only, a control probability below
the square root of machine epsilon contributes zero to the score and
information. The last step has 3 such controls for either DW ordering and
112 for BI02, matching the counts labeled completely determined. Pairing
iteration 8's information and likelihood with the next coefficient update
reproduces all these displays and the 54 iteration entries. Block IDs are
unchanged. This reconstructs the printed arithmetic. The internal stopping
and tail handling of the historical software remain unverified. TabDat
uses converged estimates and unmodified probabilities.

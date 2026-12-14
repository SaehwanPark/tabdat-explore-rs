# NSW experimental earnings benchmark

The first part of the [MMA supplement](https://cameron.econ.ucdavis.edu/mmabook/mma25p3extra.do)
for §25.8 compares 185 National Supported Work participants with 260 controls
from the experiment. The program header gives pp. 889–893. This is a
supplementary benchmark, separate from the [observational PSID comparisons](../mma25p1treatment/README.md).

In the retained experimental sample, mean 1978 earnings were **$6,349.14**
for treated participants and **$4,554.80** for controls. The difference was
**$1,794.34**. Interpretation as a treatment effect depends on random
assignment and on how observations entered the retained sample. This
contrast alone cannot validate a particular observational comparison.

| Report | Difference | SE | Two-sided p | 95% t interval |
| --- | ---: | ---: | ---: | ---: |
| Companion OLS | 1,794.34 | 632.85 | 0.00479 | [550.57, 3,038.11] |
| Additional HC1 | 1,794.34 | 670.82 | 0.00775 | [475.95, 3,112.74] |

## [Adjust the trial comparison by cross-fitting](dml.md)

Fit separate Lasso regressions for earnings and treatment, examine
held-out predictions and compare splits on the same participants.

## [Compare the same treated people with CPS controls](cps.md)

The second part of the supplement rebuilds three propensity score models and
compares observed earnings under four matching rules.

## Run

Build with `cargo build --locked`. Put the original
[treated DTA](https://cameron.econ.ucdavis.edu/mmabook/nswre74_treated.dta)
and [control DTA](https://cameron.econ.ucdavis.edu/mmabook/nswre74_control.dta)
in a fresh directory. In that directory set `repo` to a checkout and run
[the experiment](experiment.td). Use `--text` for a terminal report, or
use the following JSON run for verification. Both write the same prediction
file and refuse to overwrite it.

```sh
ex="$repo/examples/mma25p3extra"
"$repo/target/debug/tabdat-explore-rs" --json -f "$ex/experiment.td" > trial.jsonl
```

The script numbers each file separately, appends controls to the treated
file, checks the arm sizes, complete values, indicator definitions and
original positions, then orders rows by treatment and within-file ordinal.
`file_row` labels input positions and is unique within each arm.
In the experimental files `u74` and `u75` indicate **positive** earnings.
The export explicitly widens the three binary32 earnings columns before
CSV formatting so a binary64 reader recovers each stored value exactly.

The intercept is the control mean. The treatment coefficient is the
difference of means. The classical variance uses the residual sum of
squares divided by 443. HC1 multiplies the independent-row score sandwich
by 445/443. Both use Student t with 443 residual degrees of freedom.
The classical test of equal means gives F(1,443) = 8.0390. Fitted values
are the two estimated group means. No extrapolation to another cohort
is performed.

## Independent checks

Add the original [ASCII export](https://cameron.econ.ucdavis.edu/mmabook/nswre74_all.asc)
and [log](https://cameron.econ.ucdavis.edu/mmabook/mma25p3extra.txt)
to the same directory. Preserve the source bytes. The development checks
use R with `foreign` and Python's standard library.

```sh
Rscript "$ex/experiment_reference.R" . trial-reference
python3 -B "$ex/check_experiment.py" . trial.jsonl trial_predictions.csv trial-reference
```

The [source reader](source.R) compares the two DTA files against the
duplicate-preserving ASCII multiset at seven significant earnings digits.
The author sorted by arm and the within-arm order differs. The
[R reference](experiment_reference.R) uses `lm`, `vcov` and a separately
assembled HC1 sandwich. The [checker](check_experiment.py) verifies all
445 ordered keys, original values, fitted means, both 2 by 2 covariance
matrices, retained models, three linear combinations, the F test and the
sum-of-squares table. Relative tolerances range from 1e-12 for predictions
to 1e-9 for t tails and intervals to allow QR, summation and distribution
roundoff. Stored earnings and counts must agree exactly after accounting
for their source representation.

The 180 summary entries and 29 regression entries in lines 86–167 of the
log agree within half a printed unit. The HC1 column is an independent
sensitivity calculation. [Integration tests](../../tests/mma25_nsw_experiment.rs)
cover file order, two arm variances, wrong group sizes, swapped arms,
invalid flags, missing earnings and export refusal. Script failure stops
later commands. Earlier successful commands are retained.

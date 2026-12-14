# Restoring the complete simulated predictors

The public Chapter 27 ASCII files contain an outcome and **two masked
predictors**. To see what the regression would have estimated before
masking, [replay.td](replay.td) regenerates the inputs to the
[linear program](https://cameron.econ.ucdavis.edu/mmabook/mma27p1milinear.do)
and the [logit program](https://cameron.econ.ucdavis.edu/mmabook/mma27p3milogit.do).
Both programs explicitly use different seeds from the 2005 book.
This comparison targets their complete, listwise and mean-filled regressions
corresponding to the first three columns of Tables 27.2–27.6.

## Run without an external data file

From the repository root, use the supplied pair of seeds. The program
creates five CSVs and compares six regressions for each case.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma27p1milinear"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
cp "$p/replay_seeds.csv" .
"$bin" --json -f "$p/replay.td" > results.jsonl
```

Read the four `replay_case*.csv` files for row-level predictions. In
`replay_designs.csv`, the pair `case_id, source_row` identifies the original
design, both errors, the two outcomes, the observed predictors and the four
mean-filled fields. Each case has 1,000 observations. `--text` in a new
directory produces the same CSVs. Existing files stop the script and
previously published files remain.

## What was masked?

| Case | Correlation input | Missing per predictor | OLS complete | Logit complete | Events | Companion table |
| ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 1 | 0.64 | 100 | 812 | 813 | 394 | 27.2 and 27.5 |
| 2 | 0.64 | 250 | 564 | 572 | 394 | 27.3 |
| 3 | 0.36 | 100 | 812 | 813 | 395 | Additional run |
| 4 | 0.36 | 250 | 564 | 572 | 395 | 27.4 and 27.6 |

Use **25%** for Table 27.4. The [authors' correction for p. 937](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
on November 6, 2006 resolves the heading in favor of the text and the
executed program. Case 3 checks the original 10% heading as a sensitivity
analysis. The programs' introductory 35% comment for case 4 disagrees with the
executed calls and exports. Both low-correlation cases remain available.

The [KISS32 recurrence](https://www.stata.com/manuals14/fn.pdf#page=81)
discards 100 values after each specified seed. Number the subsequent
blocks of 1,000 from one.

- Seed 123 supplies two standard normal quantiles in blocks 1 and 2.
  Set `x1 = z1` and `x2 = rho*z1 + sqrt(1-rho²)*z2`. Store the individual
  normals and the combined predictor at single precision.
- Seed 1234 supplies the linear error in block 1. Multiply its single-precision
  normal quantile by `sqrt(10)`. Record `y = 1 + x1 + x2 + error`.
- Block 3 of seed 123 supplies a uniform `v` for the binary outcome.
  The executable uses `sqrt(pi²/3) * ln(v/(1-v))`. It codes the nonpositive
  latent index as event 1. This corresponds to the event the book models
  as outcome zero on p. 938. The supplied logistic shock differs from the
  probit description there. Store each error and outcome index at single
  precision before applying the event rule.
- Keep the lowest 900 or 750 ranks in each of two uniform blocks. Use blocks
  2 and 4 of seed 1234 for the linear masks, 4 and 6 of seed 123 for the
  binary masks. These block positions reproduce every published missing
  indicator. The intervening draws are left unused.

## Compare the estimates

[The model script](replay_models.td) fits an intercept and two slopes.
For each outcome compare the complete simulated predictors, jointly observed
predictors, then a single fill with each column's observed mean stored at
single precision. `estimates table` retains each fit's own sample and covariance.
OLS uses independent homoskedastic errors and Student t with `n - 3` degrees
of freedom. Logit uses inverse Fisher information and normal inference.
Mean-fill intervals treat the fills as fixed. They omit missing-data
uncertainty. For multiple imputation see the [eight observed inputs](imputation_cases.md).

The complete sample is shared across the two missingness rates at each
correlation. The coefficients below are ordered as intercept, x1 and x2.

| Model | Correlation | Intercept | x1 | x2 |
| --- | ---: | ---: | ---: | ---: |
| OLS | 0.64 | 0.848646 | 1.044427 | 0.973235 |
| OLS | 0.36 | 0.848646 | 1.035233 | 0.977957 |
| Logit | 0.64 | −0.527103 | −0.671637 | −0.501892 |
| Logit | 0.36 | −0.504826 | −0.677423 | −0.489893 |

## Optional independent audit

In the same shell, download the source files into the working directory.
This check needs Python 3.10+ and base R.

```sh
for f in mma27p1milinear.do mma27p1milinear.txt mma27p3milogit.do mma27p3milogit.txt
do
  curl -fsSLO "https://cameron.econ.ucdavis.edu/mmabook/$f"
done
for model in linear logit
do
  for i in 1 2 3 4
  do
    curl -fsSLO "https://cameron.econ.ucdavis.edu/mmabook/mma27${model}${i}.asc"
  done
done
python3 -B "$p/check_replay.py" . .
```

[The checker](check_replay.py) pins all 12 files and uses Python integer
recurrences, normal quantiles, rank selection and binary32 storage. It
requires exact agreement on all 72,000 design fields and 24,000 source
tokens, including missing entries. [The independent R fits](replay_reference.R)
check retained positions, estimates, covariance, 95% intervals and 21,522
predictions. Across 22,218 numeric checks the largest absolute difference
was 4.09e-12. Allow `1e-10 + 1e-11 * abs(reference)` for QR, iteration
and summation differences and require relative agreement within 1e-8 for
nonzero p-values.

A separate historical calculation reproduces 54 logit iteration likelihoods
and all 432 printed coefficient, SE, test and interval fields across both
logs. At each last printed iteration the reference uses the information
matrix for the step and the coefficients after that step. Recomputing
information at the converged coefficients changes 17 displayed SEs and
35 interval endpoints in logit cases 3 and 4. TabDat agrees with the final
Fisher calculation. The older logs are available for
[OLS](https://cameron.econ.ucdavis.edu/mmabook/mma27p1milinear.txt) and
[logit](https://cameron.econ.ucdavis.edu/mmabook/mma27p3milogit.txt).

[Offline tests](../../tests/mma27_simulation_replay.rs) also check sample
identities, omitted prediction slots, alternate seed order, wrong or
duplicate seeds and a pre-existing case export.

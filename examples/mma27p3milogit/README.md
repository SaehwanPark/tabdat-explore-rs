# Chapter 27 case-1 logit after multiple imputation

For the author's complete-case and mean-fill comparisons on all four inputs,
see the [logit baseline workflow](baseline.md). For the original complete
designs and the historical SE calculation, [replay the simulation](../mma27p1milinear/replay.md).

This workflow follows §27.8.2 and case 1 of Table 27.5 column 5. The published
generated sample has 1,000 rows, 394 events, 100 missing values per predictor
and 813 complete rows. Thirteen rows are missing both predictors. All outcomes
are observed. The same workflow runs on the other three
[published logit cases](../mma27p1milinear/imputation_cases.md).
[Compare all four spacings](../mma27p1milinear/spacing.md) for columns 4–7.
[Author SAS program](https://cameron.econ.ucdavis.edu/mmabook/mma27p4milogit.sas)

The [native joint-normal chain](../mma27p1milinear/normal_mi.md) conditions
on the observed binary outcome as numeric 0 or 1. The working model allows
different predictor means at each outcome and a common conditional covariance.
Each completed dataset fits the Bernoulli logit of event 1 on an intercept
and the predictors. Standard errors use inverse information. The named fit
table stores NULL `complete_df` for these asymptotic fits. Use original Rubin
marginal pooling, as in the author's MIANALYZE call.
[Author analysis log](https://cameron.econ.ucdavis.edu/mmabook/mma27p4milogit.log)

Native seed 1401 saves ten datasets at sweeps 501, 1501, …, 9501. The
estimates are log-odds coefficients under the stated predictor-imputation model
and missing-data assumptions. The author uses SAS initialization and its RNG.

## Run and verify

Build with `cargo build --locked`. Download `mma27logit1.asc` and check
SHA-256 `e6a3e2a9cdec6c8dffc60db6fcb0c76c9e8d1a46d8ac81834ff7888155494fc8`.
[Case-1 source](https://cameron.econ.ucdavis.edu/mmabook/mma27logit1.asc)

```sh
root="$PWD"; work=$(mktemp -d); source=/path/to/mma27logit1.asc
mi="$root/examples/mma27p1milinear"
sh "$mi/prepare.sh" "$source" "$work/missing.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json -f "$root/examples/mma27p3milogit/normal_mi_logit.td" > generation.jsonl)
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json -f "$mi/rubin_pooling.td" > out.jsonl)
Rscript "$mi/normal_mi_reference.R" "$work/missing.csv" "$work/completed.csv" "$work/reference" "$work/estimates.csv" logit
Rscript "$mi/rubin_reference.R" "$work/estimates.csv" "$work/native_input_reference"
python3 "$mi/check_rubin.py" "$work" "$work/native_input_reference" --synthetic
```

| Parameter | Pooled estimate | SE | 95% interval |
| --- | ---: | ---: | ---: |
| Intercept | −0.516997 | 0.073141 | [−0.660360, −0.373634] |
| x1missing | −0.596530 | 0.108118 | [−0.809407, −0.383653] |
| x2missing | −0.516364 | 0.107729 | [−0.728751, −0.303977] |

Base R 4.6.2 checks all 10,000 completed row identities and copied observed
values. Separate `glm.fit` models and explicit information covariance agree
on the 60 fit fields within `5.24e-14`. On identical native fits, all 48
Rubin fields agree within `1.49e-10`. Pooling the independently fitted R
values moves the intercept's large Rubin DF by `5.52e-8` (relative
`2.94e-12`). Those interval endpoints agree within `8.21e-13`. Both output
modes produce identical completed, estimate and pooled CSVs. Separation
and nonbinary outcomes abort publication. The OLS path retains its prior
completed and estimate CSVs byte for byte.

Optional [joint inference](../mma27p1milinear/joint_inference.md) reports the
full coefficient covariance and D1 test.
[Chain diagnostics](../mma27p1milinear/chain_diagnostics.md) report R-hat and
ESS for the Gaussian working model and publish the posterior trace.

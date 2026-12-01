# Chapter 27 case-1 Gaussian multiple imputation

Optional [chain diagnostics](chain_diagnostics.md) report R-hat and ESS and
publish the exact posterior trace.

This workflow starts from the 1,000 observed rows for §27.8.1 and generates
ten completed datasets. Case 1 has 100 missing values in each predictor,
including 12 rows missing both. The 812 complete rows supply the starting
mean and sample covariance. Each completed regression fits `y` on an
intercept and the two predictors with homoskedastic OLS and residual DF 997.
Combine the estimates with the finite-DF [Barnard–Rubin report](barnard_rubin_pooling.md).
[Author program and data index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html)

The model is joint multivariate normal, with fully observed `y` and a
noninformative prior for the mean and covariance. In each sweep, missing
predictors are sampled from their Gaussian distribution conditional on the
observed variables in their row. The completed scatter matrix `S` gives a
posterior covariance draw from `IW(n-1,S)`. The posterior mean is drawn from
`N(completed_mean,covariance/n)`. Interpreting the pooled results requires
suitable missing-at-random and joint-normal assumptions.
[SAS data augmentation and posterior formulas](https://support.sas.com/documentation/cdl/en/statug/68162/HTML/default/statug_mi_details21.htm)

The native chain uses seed 1401, 500 burn-in sweeps and 1,000 sweeps between
saved datasets. Dataset 1 is saved on sweep 501 and dataset 10 on sweep 9,501.
The random stream uses Xoshiro256++ with SplitMix64 seed expansion, open
52-bit uniforms, Box–Muller normals and Marsaglia–Tsang chi-square sampling
for the Bartlett factors. This specifies the native replay. The author
program uses SAS initialization and its own RNG.
[Author SAS program](https://cameron.econ.ucdavis.edu/mmabook/mma27p2milinear.sas)

## Run

Build the CLI with `cargo build --locked` from the repository root. Download
`mma27linear1.asc` from the author and prepare it in a fresh output
directory. The source SHA-256 is
`a2a58a2548096fff062d9c7ff3cb820785a39c70f55a3e34abe1eb5c256d7283`.
[Case-1 source](https://cameron.econ.ucdavis.edu/mmabook/mma27linear1.asc)

```sh
root="$PWD"; work=$(mktemp -d); source=/path/to/mma27linear1.asc
example="$root/examples/mma27p1milinear"
sh "$example/prepare.sh" "$source" "$work/missing.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json -f "$example/normal_mi.td" > generation.jsonl)
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json -f "$example/barnard_rubin_pooling.td" > out.jsonl)
Rscript "$example/normal_mi_reference.R" "$work/missing.csv" "$work/completed.csv" "$work/reference" "$work/estimates.csv"
python3 "$example/check_barnard_rubin.py" "$work" "$work/reference/barnard_rubin_reference" --synthetic
```

`completed.csv` contains each original key and the observed or imputed
values in imputation/key order. `estimates.csv` contains the three
coefficients and standard errors from each completed-data OLS fit. Use the
same estimates with the [original Rubin report](rubin_pooling.md) for the
large-complete-data-DF convention. Run with `--text` in a separate directory
for a readable terminal report. The native scripts refuse to overwrite
exports. An export collision can occur after the native command has
published its named tables.

`mi gaussian` publishes the completed and estimate tables in one transaction
and activates the completed table. The example then uses the estimate table
for export. The generated OLS fits supply the summary table. A previously
retained model remains available when its variables are active.

## Results and evidence

| Parameter | Pooled estimate | SE | 95% interval |
| --- | ---: | ---: | ---: |
| Intercept | 0.840678 | 0.101131 | [0.642215, 1.039142] |
| x1missing | 1.114727 | 0.142282 | [0.834637, 1.394817] |
| x2missing | 0.894342 | 0.146475 | [0.605490, 1.183194] |

Base R 4.6.2 checks all 10,000 completed row identities and copies of observed
values. Its separate QR fits agree on all 30 estimates and 30 standard errors
(maximum absolute difference `1.27e-14`). Independent pooled inference agrees
on 45 fields (maximum absolute difference `1.82e-12`, including DF).
A seeded short chain compares every missing cell of three saved datasets with
independent Python innovations and Base R Gaussian conditional and posterior
calculations. It exercises all three missingness patterns. Other controls
check exact wide integer keys, replay, rank errors and rollback.

The [case-1 logit workflow](../mma27p3milogit/README.md) uses the same
imputation path with model-based Bernoulli fits. The
[eight-case verification](imputation_cases.md) covers the other published
linear and logit inputs. The [joint report](joint_inference.md) supplies
full covariance and a two-slope test. Convergence diagnostics and exact
published SAS output remain open.

# How much does uncertainty change when hours are clustered by worker?

The [comparison script](clustered_reports.td) uses log hours (`lnhr`) and
log wages (`lnwg`) from the PSID panel in MMA §21.3, Table 21.2. All four
fits use 5,320 person-years, 532 people and the ten years 1979–1988.
Clustering by person permits dependence within a person's records and
assumes many independent people. These sandwich estimates extend the source
analysis. The [whole-person pairs bootstrap](within_bootstrap.td) answers
a related question by resampling and refitting.

## Run the analysis

From the repository root, prepare the [author's MOM.dat](https://cameron.econ.ucdavis.edu/mmabook/MOM.dat)
in a fresh directory. The text and JSON runs each write `clustered_hours.csv`.

```sh
set -eu
repo=$PWD
p="$repo/examples/mma21p1panel"
work=$(mktemp -d)
cargo build --locked --release -p tabdat-explore-rs
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/MOM.dat -o "$work/MOM.dat"
printf '%s  %s\n' 2fe194d6113e5790a008adcac1ca168be5531924b40349a810a6683aef800d77 \
  "$work/MOM.dat" | shasum -a 256 -c -
for mode in text json
do
  mkdir "$work/$mode"
  output=results.txt
  if [ "$mode" = json ]
  then
    output=results.jsonl
  fi
  sh "$p/prepare.sh" "$work/MOM.dat" "$work/$mode/MOM.csv"
  (cd "$work/$mode" && "$repo/target/release/tabdat-explore-rs" \
    --"$mode" -f "$p/clustered_reports.td" > "$output")
done
cat "$work/text/results.txt"
cmp "$work/text/clustered_hours.csv" "$work/json/clustered_hours.csv"
```

## Read the comparison

| Fit | Log wage slope | SE | Reference | Covariance multiplier |
| --- | ---: | ---: | --- | ---: |
| Classical within FE | 0.167675 | 0.018870 | t(4787) | Model based |
| Person-clustered within FE | 0.167675 | 0.084963 | t(531) | 1.001883 |
| Person-clustered Swamy–Arora RE | 0.119332 | 0.051402 | Normal | 1.002072 |
| Person-clustered Gaussian RE ML | 0.119547 | 0.051115 | Normal | 1.001883 |

A 1% wage increase within a worker is associated with about 0.168% more
hours. The clustered FE standard error is about 4.5 times the classical
one. The clustered two-sided p-value is 0.04895. A wage response can reflect
simultaneity or time-varying confounding. The comparison cannot establish
a causal elasticity. RE additionally assumes that the person effect is
exogenous to the regressors.

FE uses observation-weighted zero unit deviations. With clustering,
`estimates table` places the normalized common intercept (7.219892) on
a separate row without an SE. Only slopes have a retained cluster
covariance. The 4,787 residual df still govern the root MSE. Coefficient
inference uses 531 df. Model-based FE retains its original joint
intercept and slope covariance.

For clustered FE and GLS the sandwich multiplier is
`G/(G−1) × (N−1)/(N−k)`. With G people and N rows, k counts only the
reported slopes in FE and also the intercept in GLS. The Gaussian ML
sandwich uses joint person scores and observed information with
`G/(G−1)`. Unit and residual standard deviations are 0.162175 and
0.232917. Their delta SEs of 0.012659 and 0.018448 use the joint
covariance. SD divided by SE is descriptive. Clustered ML requires
positive fitted unit variance and withholds the usual variance-component
likelihood ratio test.

The three exported predictions have different targets. `within_hours`
includes the fitted person effect. `gls_hours` and `ml_hours` use the
population index. All three remain on the log-hours scale. The script
removes the outcome and wage columns before displaying the four stored
reports to demonstrate that the table uses the original fits.

## Reproduce the numerical checks

These validation steps require Python's standard library and R with
`plm` and `nlme`. Continue in the same shell.

```sh
Rscript "$p/within_reference.R" "$work/MOM.dat" "$work/fe"
Rscript "$p/random_effects_cluster_reference.R" "$work/MOM.dat" "$work/gls"
Rscript "$repo/crates/tabdat-stats/tests/fixtures/random_effects_ml_cluster_reference.R" \
  "$work/ml" "$work/MOM.dat"
python3 "$p/check_clustered_reports.py" "$work/json" "$work"
```

[The checker](check_clustered_reports.py) verifies the complete sample
indices and group partition in every model. It compares the selected
coefficients and whole covariance blocks with their live fits, then checks
the independent [within](within_reference.R), [GLS](random_effects_cluster_reference.R)
and [joint ML](../../crates/tabdat-stats/tests/fixtures/random_effects_ml_cluster_reference.R)
references. The 16,006 numeric checks include all 15,960 prediction cells.
R 4.6.2 with plm 2.6.7 and nlme 3.1.171 gave a maximum scaled error of
2.03 × 10⁻¹². The tolerance of `1e-9 × max(1, |reference|)` allows for
different projection, optimization and tail calculations. Keys, dimensions,
group membership and covariance selection are checked separately.

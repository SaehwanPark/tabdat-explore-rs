# How precise is the average log hourly wage at each grade?

Fit a straight line to the Chapter 9 schooling and wage sample. Change the
covariance rule while keeping all 177 observations fixed. Then allow the
intercept and slope to differ by reported marital status. These regressions
extend the PSID illustration in Cameron and Trivedi (2005), §9.4.3, p. 297.
The [source program](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.do)
uses a smoother in Figure 9.3. See the [LOWESS comparison](lowess.md) for
that question and its unresolved historical tie order.

## Reproduce the analysis

Build `cargo build --locked --release` in the repository. In a fresh working
directory, fetch the original files and convert the fixed-width input to CSV.
No original data files are included in this repository.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/mma09p1np"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSLO "$base/psidf3050.dat"
curl -fsSLO "$base/mma09p1np.do"
curl -fsSLO "$base/mma09p1np.txt"
python3 "$example/prepare.py" psidf3050.dat psid.csv
"$repo/target/release/tabdat-explore-rs" --json -f "$example/linear.td" > native.jsonl
```

[The script](linear.td) runs [the shared preparation](prepare.td). The 4,856
women in the input are aged 30–50. Select age 36, positive earnings and
observed education excluding codes 0, 98 and 99. Cap earnings at 100,000
before dividing by hours and taking logs. The source labels record 1993
earnings and 1992 hours. Treat their ratio as the authors' wage measure.
All selected women have positive hours and marital codes 1–5. The script
rejects an unknown marital code before exporting. Code 1 indicates married.
Codes 2–5 form the reference group. The `kids` field describes live births
and is excluded from the design.

## Inspect the curves and the test

The schooling slope is 0.103395 in log-wage units per year. All three covariance
choices use the same intercept and slope. `intnum` is the original 1968 interview number. Its 170 values
define a clustering sensitivity check. This does not account for survey
weights or stratification.

| Covariance | Slope SE | Inference df | SE of the fitted mean at grade 12 |
| --- | ---: | ---: | ---: |
| Classical | 0.020600 | 175 | 0.059608 |
| HC1 | 0.022796 | 175 | 0.061945 |
| One-way CR1 | 0.022808 | 169 | 0.062909 |

At grade 12 the fitted mean log wage is 2.137412 with a pointwise HC1
95% interval of [2.015155, 2.259668]. At grade 3 its SE is 0.235105.
`wages_mean.svg` plots the fitted mean and limits. `wages_se.svg` shows the
three SE curves. HC1 and CR1 nearly coincide in this sample. Both figures
join the 14 observed schooling values. The curves measure uncertainty in
the mean at fixed predictors. An individual wage also has residual variation.

The last regression fits `i.partner##c.educatn` with HC1 covariance. Testing
the interaction gives F(1, 173) = 0.458404, p = 0.499275. The estimated slope
for married women is lower by 0.044268 (SE 0.065383). There is little evidence
of a slope difference here. Comparing the two groups is descriptive. It does
not identify a causal return to schooling or marriage.

The two conditional profiles set the indicator first to zero and then to
one without refitting. Each uses 90% pointwise intervals. Some grades have
only one observed group, so the other curve at those grades relies on the
linear specification. The script restores the observed indicator before
exporting `wages_linear.csv` in source order. `wages_schooling.csv` holds
the 14 distinct profiles. Use fresh paths for another run.

## Prediction contract and checks

```text
regress lnhwage educatn, cluster(intnum)
predict fitted, xb interval level(95)
predict fitted_se, stdp
```

`stdp` and `xb se` report sqrt(x′Vx), with the intercept in x when fitted.
For interpretation see [Stata's regression postestimation guide](https://www.stata.com/manuals/rregresspostestimation.pdf).
The [native interval syntax](../../docs/reference/command-results.md#linear-index-uncertainty)
uses a Student t critical value with the retained covariance. Each request
evaluates the current design. Unknown levels and missing predictors produce
NULL. An output collision or numeric overflow publishes no columns.

The following independent checks are for development only.

```sh
Rscript "$example/linear_reference.R"
python3 "$example/check_linear.py"
```

[R](linear_reference.R) reads the fixed-width source, runs `lm`, forms
row and grouped score sums and checks the classical result against
`predict.lm`. [The audit](check_linear.py) pins the three author files
and compares 1,239 aligned input cells, 40 coefficient and inference fields,
28 covariance entries, the interaction test and p-value, 3,540 projection
fields, 182 displayed profile cells and 168 rendered coordinates. With
R 4.6.2, the largest projection difference was 8.84e−14. The 2e−11
scaled tolerance covers the independent QR, sandwich and t-inversion paths.
Inputs use 17-digit serialization and a 2e−15 scaled tolerance. The SVG
comparison allows 2e−10 pixels for axis transforms.

[Separate regression tests](../../crates/tabdat-runtime/tests/linear_prediction_contract.rs)
check 1,536 independent predictions from eight selected, weighted, clustered,
factor-interacted and instrumented designs. The reference uses the structural
regressors for IV predictions and the projected regressors for the IV scores.

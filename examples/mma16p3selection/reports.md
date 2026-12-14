# RAND expenditure and Table 16.1

The [author program](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.do)
for Cameron and Trivedi (2005), §16.6, p. 554 stores four fits. The
[script](reports.td) follows both output panels, including regressors
omitted from the shorter book display. It uses the [year-2, 20-field
author export](README.md) in its supplied order. The first part
predicts positive spending, the second estimates log spending among
positive spenders. A separate pair of columns compares corrected
two-step with joint maximum likelihood.

## Run

From the repository root, point `source_dir` at the [three pinned
files](README.md). Use a fresh directory for the output.

```sh
repo=$PWD
ex="$repo/examples/mma16p3selection"
source_dir=/absolute/path/to/author-files
work=$(mktemp -d)
cargo build --locked -p tabdat-explore-rs
awk -f "$ex/mma16p3selection_to_csv.awk" "$source_dir/mma16p3selection.asc" > "$work/mma16p3selection.csv"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/reports.td")
```

The last two tables come from `estimates table twoparta twopartb, criteria`
and `estimates table heck2step heckmle, criteria`. The CSV includes the
ten current-row projections from the [underlying analyses](README.md).
Use a fresh output directory with `--json` to retain full-precision
equations and covariance matrices.

| Stored fit | N | k | Log likelihood | AIC | BIC |
| --- | ---: | ---: | ---: | ---: | ---: |
| `twoparta`, probit | 5,574 | 18 | −2,690.577 | 5,417.154 | 5,536.419 |
| `twopartb`, log expenditure OLS | 4,281 | 18 | −7,493.499 | 15,022.998 | 15,137.513 |
| `heck2step`, corrected two-step | 5,574 | 37 | — | — | — |
| `heckmle`, joint ML | 5,574 | 38 | −10,170.110 | 20,416.221 | 20,668.004 |

The table calls k the coefficient count. It equals the logged rank for
these full-rank designs. Each equation has an intercept and 17 regressors.
The author convention omits the profiled OLS residual variance. AIC is
`−2 log L + 2k` and BIC is `−2 log L + k log N`. Compare specifications
only on a common outcome, sample and likelihood basis. The first panel
describes two components with different responses. Ranking those
components by their individual AIC would be misleading.

Two-step counts the 18 probit terms and 19 augmented outcome terms,
including the estimated Mills coefficient 0.236. It has no joint
likelihood. Joint ML counts both 18-term equations plus log σ and
atanh ρ. Its covariance contains all 1,444 entries, including the
cross-equation terms. The JSON auxiliary selection block is a submatrix
of this joint covariance. A separate selection-only log likelihood is
available for the two-step fit.

The two-component log likelihoods sum to −10,184.076. Under ρ = 0
the joint model factors into these components. Twice the joint
log-likelihood gain is 27.9307 on one degree of freedom, with p about
1.26e−7. The ML fit gives ρ = 0.73560 and σ = 1.57005. The test
addresses independence under the assumed Gaussian model. There is no
excluded predictor. Both identification by functional form and the
assumption of independent observations within this household dataset
deserve scrutiny. The reported coefficients describe associations.

## Joint information

For a selected row write `e = (y − x′β)/σ`, `t = atanh(ρ)` and
`a = cosh(t) z′γ + sinh(t) e`. Its log-likelihood contribution is
`−log σ + log φ(e) + log Φ(a)`. With `m = φ(a)/Φ(a)` and `δ = m(m+a)`,
the negative Hessian is

```text
de de′ + δ da da′ + e d²e − m d²a.
```

Here `de` and `da` are column gradients in the scaled optimizer
coordinates. This expression includes the mixed log-scale and correlation
derivatives. An unselected row contributes `log Φ(−z′γ)`, hence curvature
only in the selection equation. The implementation sums one triangle
with compensated addition. In the far left tail it retains the small
remainder in the Mills continued fraction to evaluate `m+a`.

After BFGS the analytic information gives both a possible improving
Newton step and an accuracy check. A fit requires positive-definite
information, scaled mean score and relative remaining step at most
1e−11, and finite inverse information. The matrix is inverted at the
accepted point on the sum scale and transformed back to the reported
parameter units. A failed check leaves no new model.

## Independent evidence

With the local source directory above, run the end-to-end check.

```sh
python3 -B "$ex/check_reports.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir"
```

The [checker](check_reports.py) rebuilds every source row and both R
references in a temporary directory. The [original likelihood and sample
checks](reference_selection.R) use Base R with an independently coded
likelihood and score. BFGS is followed by Newton refinement using
two central-difference widths and Richardson extrapolation. The
[report calculations](reference_reports.R) independently check 111
coefficient rows, normal and t inference, three transformed parameters,
the independence test and both criteria. Transform SEs use numerical
derivatives. OLS uses 4,263 residual df. Both selection methods use
normal inference and retain 4,281 selected and 1,293 unselected rows.

The two [logged panels](https://cameron.econ.ucdavis.edu/mmabook/mma16p3selection.txt)
agree on 239 numbers at half a printed unit and nine unavailable cells.
The printed sum of the two likelihoods agrees separately. The checker
requires exact copies of saved samples, estimates and matrices, equal
CSV bytes across text and JSON, and independent agreement for 55,740
predictions. The largest ML coefficient, prediction and covariance
differences were below 4.84e−12, 7.67e−12 and 7.29e−12. The checker
allows absolute errors of 1e−9 for ML points, SEs, projections and
transformed bounds and 2e−10 for matrix entries. The margin covers
numerical differentiation and summation order in the independent fit.
Division by small SEs and steep normal tails motivate 1e−8 absolute
for test statistics and 1e−8 relative for p. Other coefficient checks
use 1e−8.
The independent likelihood and doubled criteria allow 1e−7 and 2e−7
absolute respectively. Source rounding never enlarges those bounds.

See the [two-part dollar predictions](twopart.md) for an original-file
comparison and [selection retransformation](levels.md) for exact
Gaussian level means and the historical approximation. Auxiliary
regressions and collinearity checks require separate evidence.

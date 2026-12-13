# Hours and wages across eleven panel fits

[MMA §21.3, Table 21.2](inventory.md) uses 532 men observed in every year
1979–1988. The [comparison script](comparisons.td) follows lines 327–331 of
[the program](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.do).
The dependent variable is log hours. With an intercept, the slope is the
estimated elasticity with respect to wages for that design.

| Design | Fit rows | Slope | Classical or working SE | HC1 SE | Person CR1 SE |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pooled | 5,320 | 0.08274 | 0.00913 | 0.02030 | 0.02927 |
| Between | 532 | 0.06684 | 0.01966 | | |
| Within FE | 5,320 | 0.16768 | 0.01887 | | |
| Annual differences | 4,788 | 0.10899 | 0.02134 | 0.06885 | 0.08373 |
| Swamy–Arora RE-GLS | 5,320 | 0.11933 | 0.01363 | | |
| Gaussian RE-ML | 5,320 | 0.11955 | 0.01375 | | |
| Exchangeable Gaussian PA | 5,320 | 0.11955 | 0.01365 | | |

The pooled result is sensitive to the independence assumption. Allowing
arbitrary dependence within each person more than triples its SE. For
annual differences, the person-clustered two-sided p-value is about 0.194.
The estimators use different sources of variation. These associations alone
do not identify a causal labor-supply response.

## Run and audit

Use a fresh directory. The export refuses to overwrite an existing file.
The R and Python steps are optional development checks.

```sh
ex="$PWD/examples/mma21p1panel"
work=$(mktemp -d)
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/MOM.dat" -o "$work/MOM.dat"
curl -fsSL "$base/mma21p1panfeandre.txt" -o "$work/mma21p1panfeandre.txt"
sh "$ex/prepare.sh" "$work/MOM.dat" "$work/MOM.csv"
cargo build --locked -p tabdat-explore-rs
bin="$PWD/target/debug/tabdat-explore-rs"
(cd "$work" && "$bin" --text -f "$ex/comparisons.td")
Rscript "$ex/comparisons_reference.R" "$work/MOM.dat" "$work/reference"
python3 "$ex/check_comparisons.py" "$bin" "$work" "$work/reference"
```

The script requires unique source positions and person-year pairs, the
complete rectangular grid and finite log inputs bounded by 20 in magnitude.
It sorts by ID and year before fitting. The named tables retain positions
within the relevant fit frame. The export `panel_comparison_predictions.csv`
joins predictions to all 5,320 original positions. FE predictions include
individual effects. RE and PA use population means. Both differences and
their predictions are missing in 1979, the only 532 candidate rows excluded
from each FD fit.

## Read the three tables and the four decompositions

- The first table includes classical, HC1 and CR1 pooled columns, an
  equal-weight regression on person means, and within FE. The Between
  column has 5,320 underlying person-years (`source_n` in the companion
  table) and 532 independent mean rows (`fit_n` and native `N`).
  The FE intercept normalizes the observation-weighted mean effect to zero.
- The second has the three FD covariances plus RE-GLS and marginal
  RE-ML. ML uses observed joint information, including variance-component
  uncertainty, and reports the two SDs with delta SEs. The third uses the
  working covariance of the exchangeable identity-link GEE. All three
  population fits use normal reference inference. Only ML supplies a
  marginal likelihood.
- OLS inference uses t with n−2 df, or 531 for CR1, with root MSE based on
  n−2 in either case. FE uses 4,787 residual df. Its overall TSS of 433.831
  is the one printed in the [author output](https://cameron.econ.ucdavis.edu/mmabook/mma21p1panfeandre.txt).
  Within TSS of 263.677 determines FE model SS of 4.279 and within R² of
  0.01623. The companion table computes descriptive Gaussian profile log
  likelihoods at RSS/n on each fitted sample. Avoid comparing likelihoods
  across outcomes or aggregation levels.

[Independent R calculations](comparisons_reference.R) use `lm` with sum
contrasts for FE, `sandwich` 3.1-1, `plm` 2.6-7, `gee` 4.13-30 with its
legacy scale convention and the existing [ML profile and Hessian](random_effects_ml_probe.R)
checked against `nlme` 3.1-171. The [audit](check_comparisons.py) verifies
178 numerical entries including every covariance element, coefficient,
SE, statistic and p-value, all positions, group labels and 5,320 exported
rows. The maximum absolute discrepancy was below 8×10⁻¹¹ for fit statistics
and 1.4×10⁻¹² for exports. The gates allow relative 2×10⁻⁹ for alternative
solvers and tail calculations, with absolute 2×10⁻¹¹ for values near zero
except p-values. Exported calculations use absolute 2×10⁻¹¹. IDs and input
values are exact, and text and JSON produce identical CSV bytes.

The three fixed-width sections agree on 108 of 109 numbers and all 73
empty data cells. The ML log likelihood is −266.91149706 on decimal input.
Reading the same tokens through binary32 gives −266.91154741, which rounds
to the printed −266.912. This precision check establishes a possible
explanation only. It leaves the more detailed historical SE differences in
[the ML evidence](README.md) open. For paired resampling, see the
[six bootstrap matrices](bootstrap_matrices.md).

# Which schooling returns are consistent with weak instruments?

This extension to MMA §4.9.6 uses the CSV precision and sample of
[the existing projection](README.md). The original program reports the
[Table 4.5 estimates](table_4_5.md) with float storage. The subset tests below
use the later method of [Guggenberger, Kleibergen, Mavroeidis and Chen
(2012), Theorem 1](https://patrikguggenberger.wordpress.com/wp-content/uploads/2018/09/pdf25.pdf).

## Reproduce the comparison

Obtain `DATA66.dat` from the [author's data page](https://cameron.econ.ucdavis.edu/mmabook/mmadata.html).
The checked file had SHA-256
`a3fc1600cee50ccf565128118b4f901d03b07c46fb471a9c08464250eb39486a`.
From the repository root, use a fresh directory for each run. Base R and
Python's standard library are only needed for validation.

```sh
cargo build --locked --release -p tabdat-explore-rs
bin="$PWD/target/release/tabdat-explore-rs"
p="$PWD/examples/mma04p4ivweak"
work=$(mktemp -d)
awk -f "$p/data66_to_csv.awk" /path/to/DATA66.dat > "$work/DATA66.csv"
(
  cd "$work" &&
  "$bin" --json -f "$p/schooling_iv_ar_subset.td" > results.jsonl &&
  Rscript "$p/reference_ar_subset.R" DATA66.csv > reference.csv &&
  python3 "$p/check_ar_subset.py"
)
```

Use `--text` in a separate directory to read the estimates and intervals.
[The script](schooling_iv_ar_subset.td) records source positions before
filtering. Of 5,225 rows, 5,139 satisfy `nlsflt = 1` and 3,010 are complete.
[The checker](check_ar_subset.py) verifies all candidate positions and
retained indices. The regression has a constant, 26 controls and three
excluded instruments (`col4`, `age76`, `agesq76`), leaving 2,980 auxiliary
residual degrees of freedom.

## Interpret the two procedures

After the fitted model, compare these commands.

```text
estat ar, ci coefficient(grade76)
estat ar, subset(grade76) ci
estat ar, subset(grade76) null(0.1)
estat ar, subset(exp76 grade76) null(0.04 0.1)
```

Both procedures leave the two experience slopes unrestricted for a
schooling-only question. The first projects the joint F region and gives
[−0.014388, 0.502853] at 95%. The second uses an asymptotic chi-square
bound with one degree of freedom. Its 95% set excludes zero while the
joint projection includes it. The choice of reference distribution matters
for this inference. Neither procedure establishes instrument validity.

| Target | Level | Lower | Upper |
| --- | ---: | ---: | ---: |
| `grade76` | 90% | 0.056091 | 0.243682 |
| `grade76` | 95% | 0.040127 | 0.281158 |
| `grade76` | 99% | 0.002808 | 0.409909 |
| `exp76` | 95% | −0.000511 | 0.107555 |

| Null in supplied order | Statistic | df | Upper-tail p |
| --- | ---: | ---: | ---: |
| `grade76 = 0.1` | 0.479093 | 1 | 0.488833 |
| `exp76 = 0.04` | 0.783112 | 1 | 0.376191 |
| `grade76 = 0.1, exp76 = 0.04` or reversed together | 4.552002 | 2 | 0.102694 |
| `grade76 = 0.1, expsq76 = −0.001` | 4.933818 | 2 | 0.084847 |

Supply a proper, nonempty subset of the endogenous names. All excluded
instruments enter the test. For a complete joint null use `estat ar, null(...)`
in the fit's endogenous order. To see a rank failure on the same sample,
run `estat ar, subset(expsq76) null(0)` immediately after 2SLS. The two
remaining slopes have dependent innovations because
`grade76 + exp76 = age76 − 6` on every retained row. Testing schooling alone
leaves independent nuisance innovations, even though its own conditional
residual after instruments and nuisance regressors vanishes.

## Statistical and numerical checks

Write C for the controls including any intercept, Z for q excluded instruments,
X for the tested columns and W for r other endogenous columns. For a proposed b,
regress `a = y − Xb − Wg` on C and on [C,Z]. Divide the reduction in residual
sum of squares by the unrestricted residual sum of squares. Minimize that
ratio over g and multiply by `n − rank[C,Z]`. The chi-square(q − r) tail
bounds the asymptotic null rejection probability under the maintained linear
IV model. The application assumes valid instruments, i.i.d. observations,
finite moments and joint conditional homoskedasticity of the structural and
nuisance reduced-form errors. This permits weak identification. The procedure
provides no finite-sample guarantee, conditional critical values, HC or
cluster inference.

Rust uses a normalized QR factorization and a small singular-value problem.
For one target it inverts the profiled quadratic analytically. A strictly
negative nuisance direction admits every target. Ambiguous curvature within
relative `1e-12` of the cutoff or a failed scaled positive-definiteness check
returns the full line with `all_real_conservative_fallback` set. Dependent
nuisance residuals or undefined conditional variance fail explicitly.

[Base R 4.6.2](reference_ar_subset.R) instead solves a generalized eigenvalue
problem with Cholesky whitening and finds interval endpoints by root search.
All 22 statistics, tail probabilities, critical values and endpoints agree
within `1e-9 × (1 + |reference|)`. This allows for different decompositions
of the age polynomial and numerical inversion. The largest absolute
difference was 9.03 × 10⁻¹¹. The DATA66 tests and endpoints also agree with
[ivmodels 0.10.0](https://ivmodels.readthedocs.io/en/stable/api.html#ivmodels.tests.anderson_rubin_test)
using `critical_values="chi2"`, `W` for the nuisance columns, `C` for the
controls and the default constant. Multiply that package's test statistic by
`q − r` to compare the chi-square scale.

For a separate numerical check, run `Rscript examples/mma04p4ivweak/reference_ar_subset.R`
from the repository root. On the [70 complete synthetic rows](../../crates/tabdat-stats/tests/fixtures/robust_ar_data.csv)
without controls or intercept, use all three instruments. For `x1` at 95%,
the nuisance-only scaled ratio is 5.504696, below 5.991465. A sufficiently
large nuisance coefficient therefore accepts every target. In this case
`ivmodels` 0.10.0's inverted quadric yields two rays excluding 1.7, while its
direct test at 1.7 gives p = 0.502768. TabDat follows the direct tests and
the analytic limit. For `x2` at 95% the two rays agree across methods, ending
at −33.496964 and starting at 0.115628. The [Rust tests](../../crates/tabdat-stats/tests/ar_subset.rs)
check both boundaries and the accepted sides.

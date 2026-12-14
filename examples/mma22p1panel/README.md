# Chapter 22 first-difference panel IV

Run the [five-column comparison](hours.md) to reproduce Table 22.2 with
OLS, both 2SLS and both GMM designs in one session. It checks updated and
fixed-weight inference separately, including the two printed discrepancies.
The [precision checks](hours.md#numerical-check-of-the-separate-relevance-regressions)
cover the 72-instrument GMM fit and five auxiliary joint tests.

## Base instruments

This workflow reproduces the base-instrument 2SLS column of Cameron and Trivedi
§22.3, Table 22.2, using the authors' [MOMprecise.dat](https://cameron.econ.ucdavis.edu/mmabook/MOMprecise.dat)
and [mma22p1pangmm.do](https://cameron.econ.ucdavis.edu/mmabook/mma22p1pangmm.do).
The precise data differ from Chapter 21's two-decimal `MOM.dat`. The source
SHA256 is `332c875eaa00ecc08a16c75424e4c56aa3fcf13c6ee5049768ed3d08a2bfef9c`.
The author program instruments all five differenced regressors, despite an
earlier comment describing only wage as endogenous; this workflow follows the
executable command.

[`base_2sls.td`](base_2sls.td) forms differences and lags within person, sorts by
person and year, drops 1979 and 1980, and fits no-intercept 2SLS to 4,256
person-years from 532 people. The dependent variable is the change in log
hours. The endogenous regressors are changes in log wage, children, age, age
squared and disability. The nine instruments are levels of the four other
regressors lagged one and two years, plus log wage lagged two years. No current
differenced exogenous variables are added to the instrument list. The script
prints classical and person-clustered covariance results and conventional
first-stage diagnostics, then exports the exact design and fitted/residual
values for the final fit.

The log-wage coefficient is 0.209109; its classical SE is 0.388633 and
person-clustered SE is 0.374170. The classical covariance uses residual
variance divided by `N-K`; the clustered sandwich uses person score sums times
`G/(G-1) * (N-1)/(N-K)` with a `t(G-1)` reference. Conventional first-stage F
for differenced wage is approximately 2.38. With multiple endogenous variables,
this statistic alone does not establish identification strength; ordinary 2SLS
Wald inference is not weak-instrument robust. Instrument validity and panel
independence assumptions are not established by reproducing the table.

The script requires each person to have exactly one finite observation per year
1979–1988; duplicates, missing years, nonfinite data and rank failures stop the
workflow before export. The export refuses to overwrite an existing file; prior
session effects are not rolled back. The converter below verifies the source
hash and publishes without clobbering an existing file. Python and R are needed
only for source conversion and reference checking, not the application. This
is a bounded source workflow, not a general panel-GMM command. The separate
base- and stacked-instrument GMM workflows do not implement dynamic-panel methods.

From a fresh directory:

```sh
python3 /path/to/repo/examples/mma22p1panel/prepare.py /path/to/MOMprecise.dat MOMprecise.csv
/path/to/tabdat-explore-rs --json -f /path/to/repo/examples/mma22p1panel/base_2sls.td > result.jsonl
Rscript /path/to/repo/examples/mma22p1panel/reference.R /path/to/MOMprecise.dat reference
python3 /path/to/repo/examples/mma22p1panel/check_reference.py /path/to/MOMprecise.dat result.jsonl panel_iv_design.csv reference
```

R 4.6.1 independently constructs all lags and differences and computes 2SLS
and both covariance matrices by QR projection. The check compares every exported
row and fitted/residual value, coefficients, standard errors, p-values and both
full covariance matrices at `1e-9 + 1e-9*abs(reference)`. It also compares the
15 coefficient and SE values at the author log's three-decimal display precision. The author's
Stata log records input variables as `float`, so its longer printed values are
not claimed to match the present double-precision input exactly. Focused CLI
tests cover complete panels, reverse row order, duplicated/missing years, rank
failure and no-clobber export; the converter was checked against a modified
source and an existing destination.

## Base-instrument clustered two-step GMM

[`base_gmm.td`](base_gmm.td) uses the same complete 4,256-row, 532-person
sample, five endogenous differences and nine lagged-level instruments without an
intercept. Wage coefficient is 0.54679608. The uncorrected fixed-pilot-weight
cluster sandwich SE is 0.32975788 and its J is 5.32649145. Separately, the
author's updated-residual inverse-information SE is 0.32762393 and its updated
J is 5.45038655, both distinct finite-sample quantities. Both J tests use four
asymptotic chi-square degrees of freedom. Normal coefficient inference assumes
independent people and valid instruments; it is not weak-IV-robust or causal.
Use the [72-instrument workflow](stacked_gmm.md) for the year blocks and
[postestimation examples](gmm.md#fixed-weight-inference) for Hansen J,
linear contrasts, Wald tests and pointwise predictions. This estimator
omits iterative weighting and finite-sample cluster corrections. See [gmm.md](gmm.md) for
numerical limits and both covariance definitions.

After preparing `MOMprecise.csv` and the independent base `reference` directory
as above, in a fresh output directory:

```sh
/path/to/tabdat-explore-rs --json -f /path/to/repo/examples/mma22p1panel/base_gmm.td > gmm-result.jsonl
Rscript /path/to/repo/examples/mma22p1panel/gmm_reference.R reference/design.csv gmm-reference
python3 /path/to/repo/examples/mma22p1panel/check_gmm.py /path/to/MOMprecise.dat gmm-result.jsonl panel_gmm_design.csv gmm-reference
```

R 4.6.1 independently forms the scaled QR pilot, moment covariances, second-step
fit, both full covariance matrices and objectives. The audit checks every source
row and prediction, sample/group provenance, coefficients, SEs, p-values,
intervals, matrices, and both J statistics and p-values at
`1e-9 + 1e-9*abs(reference)`. Selected author-log wage and J values use absolute
`1e-6` and `1e-5` respectively; historical float storage prevents a claim of
exact digit parity. Original text and JSON exports were byte-identical. Focused
script tests cover reversed input, missing/duplicate years, singular design and
no-clobber export. Earlier script effects are not rolled back on failure.

## First-difference OLS

[`first_difference_ols.td`](first_difference_ols.td) reproduces the Table 22.2
no-intercept OLS column on the same 4,256 person-years and five differenced
regressors. It reports classical, HC1 and person-clustered covariances and exports
all design rows, fitted values and residuals. The log-wage coefficient is
0.1115114; its three SEs are 0.0230566, 0.0791673 and 0.0960926. Classical
uses RSS/(N-K), HC1 uses N/(N-K), and cluster uses
G/(G-1)*(N-1)/(N-K); the t reference has N-K, N-K and G-1 degrees of
freedom respectively. Person clustering allows within-person dependence, not
cross-person dependence. This is an associational OLS fit, not evidence of
exogeneity or a causal effect. The [complete table](hours.md) adds IV and GMM.

Run the base R reference above first, then in a fresh directory containing
`MOMprecise.csv`:

```sh
/path/to/tabdat-explore-rs --json -f /path/to/repo/examples/mma22p1panel/first_difference_ols.td > ols-result.jsonl
Rscript /path/to/repo/examples/mma22p1panel/ols_reference.R reference/design.csv ols-reference
python3 /path/to/repo/examples/mma22p1panel/check_ols.py /path/to/MOMprecise.dat ols-result.jsonl fd_ols_design.csv ols-reference
```

R 4.6.1 independently reconstructs the source design in `reference.R` and
uses QR OLS and independently formed covariance matrices. The checker compares
all 4,256 exported rows and predictions, coefficients, standard errors,
p-values and all three full covariance matrices at `1e-9 + 1e-9*abs(reference)`,
plus the 20 author coefficient/SE facts at three-decimal table precision. The
historical Stata log used float storage; longer printed digits are not claimed
as identical. JSON and text exports are byte-identical on the original data.
The same complete-panel, finite-data and no-clobber rules apply; prior session
changes are not rolled back. Focused CLI controls cover reversed input, missing
or duplicate years, singular design and an existing export.

## Base-instrument wage first-stage diagnostic

[`base_first_stage.td`](base_first_stage.td) reproduces the author program's
wage relevance diagnostics on the same 4,256 person-years: regress differenced
log wages on an intercept and nine base instruments, then jointly test the nine
slopes. Person-clustered F(9,531) is 2.379005 (p=0.012093); classical
F(9,4246) is 2.800243 (p=0.002811), with centered R²=0.00590049. Cluster
covariance uses G/(G-1)*(N-1)/(N-K) and requires independent people. The author
program explicitly notes that the classical F was mistakenly reported in the
book text in place of the clustered F.

The diagnostic's intercept follows the author program, unlike the no-intercept
2SLS fit above. Its clustered F is numerically close to, but **not** the same as,
the no-intercept 2SLS first-stage classical F (2.375352, F(9,4247)). These
individual-equation relevance tests do not resolve identification strength with
five endogenous regressors, establish instrument validity, or provide weak-IV
robust structural inference. They do not implement GMM or the stacked diagnostics.

After creating `MOMprecise.csv` and the independent base R `reference` directory
as above, run in a fresh directory:

```sh
/path/to/tabdat-explore-rs --json -f /path/to/repo/examples/mma22p1panel/base_first_stage.td > first-stage-result.jsonl
Rscript /path/to/repo/examples/mma22p1panel/first_stage_reference.R reference/design.csv first-stage-reference
python3 /path/to/repo/examples/mma22p1panel/check_first_stage.py /path/to/MOMprecise.dat first-stage-result.jsonl first_stage_design.csv first-stage-reference
```

R 4.6.1 reconstructs the source design separately and uses QR, independently
formed covariance and joint Wald calculations. The checker compares all 4,256
exported design/prediction rows, both sets of coefficients/SE/p-values and full
10×10 covariance matrices, R², F and p-values at `1e-9 + 1e-9*abs(reference)`;
it also checks the author-log R² and F values at `1e-5` to account for its float
storage. Original JSON/text exports are byte-identical. The complete-panel and
no-clobber rules above apply; the focused test exercises reversed input, missing
years, rank failure and existing export. Scripts are not transactional.

## Author-program wage Shea diagnostic

The separate [wage Shea workflow](shea.md) reproduces the author's §22.3
intercept-including auxiliary regressions and squared residual correlation on
4,256 person-years. Independent R gives rho 0.0603937911 and squared correlation
0.0036474100; the author log prints 0.00364741. All design/prediction rows and
seven classical regression results are audited. This descriptive relevance measure
is not a joint weak-IV test or evidence of instrument validity. It differs in
intercept convention from the no-intercept structural 2SLS diagnostics above.

## Year-stacked wage diagnostic

[`stacked_first_stage.td`](stacked_first_stage.td) fits differenced log wages on
an intercept and 72 year-block instruments for the same 4,256 person-years.
The clustered joint test is F(72,531)=1.90009427 (p=0.000038076); the
classical test is F(72,4183)=1.34141287 (p=0.02961836), with centered
R²=0.02256803. The cluster correction is G/(G-1)*(N-1)/(N-K). Unlike the
no-intercept 2SLS first-stage output, this follows the author's separate
intercept-including diagnostic. Many instruments and multiple endogenous
regressors complicate interpretation; these tests do not establish instrument
validity or identification strength, nor are they weak-IV-robust structural tests.

After creating `MOMprecise.csv` and the base R `reference` directory as above:

```sh
Rscript /path/to/repo/examples/mma22p1panel/stacked_reference.R reference/design.csv stacked-reference
/path/to/tabdat-explore-rs --json -f /path/to/repo/examples/mma22p1panel/stacked_first_stage.td > stacked-stage-result.jsonl
Rscript /path/to/repo/examples/mma22p1panel/stacked_stage_reference.R stacked-reference/design.csv stacked-stage-reference
python3 /path/to/repo/examples/mma22p1panel/check_stacked_stage.py /path/to/MOMprecise.dat stacked-stage-result.jsonl stacked_stage_design.csv stacked-stage-reference
```

R 4.6.1 independently reconstructs the 72 blocks and uses QR and separately
formed covariances and joint tests. All 4,256 source/design/prediction rows,
coefficients, p-values, both full 73×73 matrices and F p-values use
`1e-9 + 1e-9*abs(reference)`; classical F uses that same tolerance. The
clustered F is additionally checked against a 60-digit Decimal solve of the
native covariance at that tolerance and against R within **absolute 2e-8**.
The observed native/R F difference is 1.17e-8: their maximum full covariance
entry difference is 1.38e-11, amplified by the restriction correlation matrix's
condition number approximately 2.75e7. Substituting native coefficients into
R's covariance yields F=1.90009428519; substituting R coefficients into native
covariance yields F=1.90009427355, isolating the difference to covariance
accumulation rather than the Wald solver. The checker limits that full matrix
entry difference to 2e-11 and separately verifies the native-covariance solve.

The author log's clustered F=1.9000813 differs by 1.30e-5. An independent
[`stacked_float_probe.R`](stacked_float_probe.R) rounds source values and
differences to float32, yielding F=1.90009438; float storage alone does not
explain the old log. Its precise numerical cause remains unresolved, so literal
historical clustered-F parity is not claimed. Original JSON/text exports are
byte-identical; incomplete panels, rank-deficient joint tests and existing
exports fail, with prior session changes not rolled back. This is not GMM or
coverage of the other stacked first-stage equations.

## Remaining year-stacked first-stage diagnostics

[`stacked_other_stages.td`](stacked_other_stages.td) fits the author program's
four remaining separate, intercept-including clustered stacked-instrument
relevance equations on the same 4,256 rows. Each jointly tests the 72 instrument
slopes with F(72,531):

| Dependent variable | F | p | Centered R² |
| --- | ---: | ---: | ---: |
| `dkids` | 8.41459202 | 3.34857e-52 | 0.16281613 |
| `dageh` | 24.00250866 | 6.29920e-126 | 0.22076423 |
| `dagesq` | 150.79906609 | 4.10096e-309 | 0.36856999 |
| `ddisab` | 25.78635384 | 4.69405e-132 | 0.28591864 |

Each is a distinct individual-equation relevance test, not a joint-identification
statistic, proof of valid instruments or weak-IV-robust structural inference.
Clustering assumes independent people. The author log's corresponding F values
are 8.4145744, 24.002499, 150.79951 and 25.786283; as for the wage test above,
literal historical values differ and their cause is unresolved.

After creating `MOMprecise.csv`, the base R `reference` and `stacked-reference`
directories as above, run in a fresh directory:

```sh
/path/to/tabdat-explore-rs --json -f /path/to/repo/examples/mma22p1panel/stacked_other_stages.td > stacked-other-result.jsonl
Rscript /path/to/repo/examples/mma22p1panel/stacked_other_reference.R stacked-reference/design.csv stacked-other-reference
python3 /path/to/repo/examples/mma22p1panel/check_stacked_other.py /path/to/MOMprecise.dat stacked-other-result.jsonl stacked_other_stages.csv stacked-other-reference
```

R 4.6.1 independently reconstructs the 72 blocks, QR fits, clustered covariances
and F tests. The checker compares all 4,256 design/prediction rows, coefficients,
SEs and p-values using `1e-9 + 1e-9*abs(reference)`. Each of 21,316 covariance
entries is bounded by 3e-9 times the corresponding reference standard-deviation
product; this scale-aware check accommodates the much larger age-squared
response, while additional case-specific absolute bounds are in the checker.
Restriction-correlation condition numbers range from 8.3e6 to 6.1e7. Cross-
substitution into 60-digit Decimal Wald solves isolates the R/native F differences
to covariance accumulation; reference-F absolute gates are 3e-8, 1e-8, 3e-6
and 2e-7 respectively, while native-covariance F is checked at the standard
tolerance. R separately evaluates the F survival function at each *native* F,
including the subnormal age-squared p-value, to 1e-10 relative plus 1e-320.
Original JSON/text exports are byte-identical. Incomplete panels, insufficient
cluster rank and existing exports fail; scripts are not transactional. Other
chapter requirements remain.

## Year-stacked instruments

[`stacked_2sls.td`](stacked_2sls.td) uses the same 4,256 observations and five
regressors, but puts the nine base instruments into separate year blocks for
1981–1988, giving 72 excluded instruments. Other year blocks are zero for each
observation. It reports classical and person-clustered covariance and exports
the full stacked design and predictions. The log-wage coefficient is 0.542827,
with classical SE 0.169135 and clustered SE 0.208522. The conventional wage
first-stage F is approximately 1.30; many instruments and multiple endogenous
regressors complicate interpretation, and this does not provide weak-IV robust
inference. The same complete-panel and no-clobber rules apply.

After creating `MOMprecise.csv` and the base R `reference` directory as above,
run in a fresh directory or after removing the earlier stacked export:

```sh
/path/to/tabdat-explore-rs --json -f /path/to/repo/examples/mma22p1panel/stacked_2sls.td > stacked_result.jsonl
Rscript /path/to/repo/examples/mma22p1panel/stacked_reference.R reference/design.csv stacked-reference
python3 /path/to/repo/examples/mma22p1panel/check_reference.py --stacked /path/to/MOMprecise.dat stacked_result.jsonl stacked_iv_design.csv stacked-reference
```

Independent R constructs each of the 72 instrument columns from the independently
prepared base design and uses QR projection for the two covariance estimators.
The check compares every design, fitted and residual value, coefficients,
p-values and both covariance matrices at `1e-9 + 1e-9*abs(reference)`, plus
the author coefficient and SE values at table precision. Focused tests cover
block placement, missing years, the two fits and no-clobber export. The separate
[stacked GMM workflow](stacked_gmm.md) validates the two-step GMM column using
these same 72 instruments, distinguishing the standard fixed-weight and author's
updated covariance and objective. This does not implement dynamic-panel GMM.

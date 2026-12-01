# Chapter 27 finite-complete-data marginal pooling

This sensitivity analysis pools the ten per-imputation marginal fits from the
Chapter 27.8.1 case 1 author log. Each complete-data regression uses 1,000 rows
and three coefficients, with 997 residual degrees of freedom. The author
program's MIANALYZE call omits EDF, so use the [original Rubin workflow](rubin_pooling.md)
to compare with the published combined output. The finite-DF report uses the same
30 rounded estimate/SE pairs with an explicit residual DF of 997.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma27p2milinear.sas)
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma27p2milinear.lst)

## Input and calculation

Supply `estimates.csv` with columns
`imputation,parameter,estimate,standard_error,complete_df`. Use 2–100
contiguous imputation IDs starting at 1, with each of `intercept`,
`x1missing` and `x2missing` present once per ID. Use integer CSV values for
the IDs and for one common `complete_df` in 1–1,000,000 that describes all the
fits. Estimates must be finite and within ±1,000,000, and standard errors must
be finite and in `1e-12..1e6`.

Within each parameter, let `Qbar` be the mean estimate over `m` imputations,
`W` the mean squared SE, `B` the sample variance of the estimates, and
`A=(1+1/m)*B`. Total variance is `T=W+A`. The report includes the relative
increase `A/W` and the between-imputation share of total variance `lambda=A/T`.
Compute the Barnard–Rubin observed-data degrees of freedom as
`nu_obs=complete_df*(complete_df+1)/(complete_df+3)*(W/T)`. The combined
degrees of freedom are `nu=nu_obs/(1+nu_obs*lambda^2/(m-1))`, the harmonic
combination with the original Rubin degrees of freedom. At `B=0`, `nu`
equals `nu_obs`. Use `Qbar/sqrt(T)` for a two-sided null-zero Student-t test
and `Qbar ± qt(0.975,nu)*sqrt(T)` for the pointwise 95% interval.
[Barnard and Rubin (1999)](https://doi.org/10.1093/biomet/86.4.948)
[SAS MIANALYZE formulas](https://support.sas.com/documentation/cdl/en/statug/65328/HTML/default/statug_mianalyze_details08.htm)

The inputs must come from proper imputations on compatible models. Use the
report for marginal inference. Assess the missing-data assumptions and the
quality of the supplied imputations before interpreting the intervals. See the
[joint-normal case-1 workflow](normal_mi.md) for imputation generation and
completed-data regression. Cross-parameter covariance and pooling of
predictions remain open.

## Run and verify

Download `mma27p2milinear.lst` from the author and use a fresh output
directory. The SHA-256 is
`0d0633bf3758205423cd909fb20a6b05c6c19ed729eca35e05ad7ce379ef7074`.
[Author program index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html)

```sh
root="$PWD"; work=/path/to/fresh/work; log=/path/to/mma27p2milinear.lst
example="$root/examples/mma27p1milinear"
sh "$example/prepare_pooling.sh" "$log" "$work/rounded.csv"
awk '{print $0 (NR==1?",complete_df":",997")}' "$work/rounded.csv" > "$work/estimates.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json -f "$example/barnard_rubin_pooling.td" > out.jsonl)
Rscript "$example/barnard_rubin_reference.R" "$work/estimates.csv" "$work/reference"
python3 "$example/check_barnard_rubin.py" "$work" "$work/reference" --author-log "$log"
```

The script creates `barnard_rubin_marginal_report.csv` and a table of the same
name, with a row per parameter. Use `--text` in another fresh output directory
for a terminal report. Invalid input or unresolved inference stops before the
report table is created. In particular, `|statistic|>1e6` and a Student-t
interval outside the finite DOUBLE range are errors. An export collision
preserves the existing file and can occur after the table is created. Pooling
creates no estimation model. A prior regression can still be used with
compatible data.

Base R 4.6.2 with `pt` and `qt` independently agrees on all 45 numerical fields
from the author rows (maximum absolute error `6.82e-13`). The adjusted DFs for
the intercept, `x1missing` and `x2missing` are 951.0833, 140.7678 and
106.5519. The audit also verifies the log hash, order of all 30 supplied pairs
and JSON/CSV agreement. Text and JSON exports match byte for byte. An
independent two-imputation control covers zero between variance, `nu<1`, and
a finite interval with endpoints of magnitude `8.84e195` (maximum scaled
error `7.35e-14`). The test scales interval tolerances to allow floating-point
rounding at that magnitude and uses a relative tolerance for nonzero p-values.
R and Python are only needed for validation.

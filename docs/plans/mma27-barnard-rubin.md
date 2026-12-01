# Chapter 27 finite-complete-data inference for supplied MI summaries

Extend the Chapter 27.8.1 case 1 workflow with a separate, executable
Barnard–Rubin sensitivity report using the same 30 rounded estimate/SE pairs.
The author log reports 1,000 observations and residual DF 997 for all ten
regressions. Its MIANALYZE call does not supply EDF. The finite report is a
sensitivity calculation on those rounded inputs. The original large-complete-DF
workflow and historical comparison retain their respective conventions.

Require one common positive integer complete-data DF and a rectangular 2–100
imputation grid with the three existing parameter names. Calculate Rubin
within/between/total variance and the fraction of total variance due to
between-imputation uncertainty. Combine the old and observed DF using the
Barnard–Rubin harmonic rule. Preserve the finite observed-DF limit when
between variance is zero. Report a two-sided null-zero t test and t95 interval,
with finite bounds required before publishing. Verify fractional DF below one
and heavy tails in the reusable Student-t path using independent references.

Compare text/JSON and CSV across published and generated controls against
Base R, with incomplete/duplicate/invalid input and output-collision cases.
The workflow retains no new estimation model. Full imputation generation,
completed-data fits and joint covariance remain separate work.

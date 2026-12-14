# Chapter 24 household OLS cluster comparison

[Run from the original DTA](native_sources.md) to check every source field,
reopen the saved data, fit the clustered model and export ordered CSV.

[Compare seven quantiles with commune-level covariance](../mma04p2qreg/sandwich.md)
using this household file and the Chapter 4 two-variable specification.

[Run Table 24.4 from the DTA](household_models.md) to compare the reported
correlation, two sample sizes, commune tests and RE squared correlations.
[Compare all seven named models](household_comparisons.md) with FE within
fit statistics and Gaussian ML standard deviations.
[Compare profiles across eight panel fits](profiles.md) with pointwise
confidence limits and joint restrictions using the same commune keys.

[Run the three household bootstrap lists](household_bootstrap_ratios.md)
for pooled OLS, conditional within estimation and feasible RE GLS.

This bounded workflow covers Cameron–Trivedi (2005) §24.7 Table 24.4,
OLS columns 1–4: intercept regression of `LNEXP12M` on `LNHHEXP AGE SEX
HHSIZE FARM EDUC`, comparing IID, HC1 and commune-clustered CR1 covariance.
The final `lnhhexp` test and confidence interval use the retained cluster fit.
These are alternative uncertainty assumptions for the same OLS coefficients;
they are not causal effects or a complex-survey design analysis. In particular,
cluster independence is an assumption, not established by this output. As in
the author regression, EDUC and FARM enter as their numeric codes, not as
one-hot factors; SEX retains its original 1/2 coding.
A separate [commune fixed-effects workflow](household_fe.md) covers the
household FE columns. A separate [commune RE-GLS workflow](household_re_gls.md)
validates native unbalanced Swamy–Arora estimation, **not** the author's different
RE component convention. The opt-in
[equal-group-between RE workflow](household_equal_group_re.md) separately
validates all 14 printed author coefficient/SE facts on the DTA. The separate
[Gaussian exchangeable GEE workflow](household_gee.md) validates both working and
uncorrected commune-sandwich inference, all source/prediction rows and16 printed
DTA author facts. The separate [whole-commune pooled-OLS bootstrap](household_ols_bootstrap.md)
uses500 deterministic native-stream refits and validates94 R quantities, every
source/prediction row and all500 replicate sizes. The separate
[whole-commune FE bootstrap](household_fe_bootstrap.md) independently checks
500 distinct-copy R QR refits, full covariance and all97,000 ordered draws,
including unbalanced observation-weighted intercept re-normalization. The
[whole-commune RE bootstrap](household_re_bootstrap.md) refits both variance
components and quasi-GLS on every distinct-copy draw; it independently checks
all500 refits, component diagnostics, full covariance and97,000 ordered draws.
Its bounded SQL composition has conservative numerical gates and substantial
memory use. A separate [household RE maximum-likelihood workflow](household_re_ml.md)
checks210 independent R/nlme quantities and all source/prediction rows on ASCII
and precise DTA. Seven author coefficient points and two of seven SEs match;
five coefficient and two component-SD printed SE discrepancies remain
explicit. Other RE diagnostics and genuine survey weights/strata remain required;
the [individual Poisson workflows](../mma24p2poiscluster/README.md) cover separate
portions of Table24.6, including pooled, FE and shared-gamma RE bootstraps.

The [source-pinned companion inventory](inventory.md) maps both Chapter24
programs, including still-open descriptive, graphical and remaining comparison
outputs. The separate [household BP LM workflow](household_bp_lm.md)
now validates the classical unbalanced pooled-residual squared-score diagnostic
against R QR/plm on all source/prediction rows, including balanced, singleton and
negative-score controls. It retains pooled OLS, not an RE fit; its legacy
chi-square1 p-value is not one-sided variance inference or the ML boundary LR.
The separate [joint household Hausman workflow](household_hausman.md) now validates
all six FE/equal-group-between RE slopes, full covariance differences and
separate native variance scales against139 R quantities/all source and prediction
rows, plus20 printed DTA author facts. It requires a positive-definite covariance
difference and retains the RE fit; it is not cluster-robust or survey inference.
The [mixed household report](household_mixed_report.md) now stores and compares
PA/FE/equal-group GLS/ML with327 independent R reporting gates, all source/ML
prediction rows on both modes and JSON/text byte-identical exports. It requires
an explicit GEE covariance choice, retains normalized FE t versus RE/GEE z and
reports no common R² or invented GLS/GEE likelihood. The active model remains
RE-ML. Printed historical ML SE discrepancies and remaining source outputs stay
required. The separate [household variable-wise source summaries](household_descriptives.md)
now validate45 independent R fields/all5999 source and prepared rows/memberships,
plus45 printed DTA log facts. Outcome N5006 is not a common filter for the other
source-variable N5999 summaries; HHEXP uses explicit DOUBLE EXP. [Compare Table 24.3](summary.md)
using three original DTA files, including Chapter 4 for urban residence and
schooling years. See the remaining differences in size and spending.

## Source and preparation

Download publisher [`vietnam_ex1.asc`](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.asc)
(SHA256 `74cb37e8c14609e382d334e368a54f63bccd4e952d02bcbf535baf19115d4061`).
It has 5,999 ordered records across physical line breaks, with quoted FARM and
EDUC value labels, not numeric codes. [`prepare.py`](prepare.py) uses the
standard Python library once to verify the source hash and decode these labels
to their actual numeric values; it refuses to replace any existing destination.
The mapping was checked against the numeric value-label metadata in publisher
[`vietnam_ex1.dta`](https://cameron.econ.ucdavis.edu/mmabook/vietnam_ex1.dta),
SHA256 `0ea6639f93a5bc3f53bcbd26b6865ad6908a04f41ab04d90e7c9aa4b7e9787bf`.
The data and publisher code are not redistributed. Alternatively, supply a CSV
with the same header, numeric category values and stable integer `source_row`;
Python and R are not needed by the Rust runtime.

From an otherwise empty work directory, with `repo` set to the repository path:

```sh
python3 "$repo/examples/mma24p1olscluster/prepare.py" /path/to/vietnam_ex1.asc vietnam.csv
"$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/mma24p1olscluster/household_ols.td" > run.jsonl
```

Build the binary first if necessary. `--text` provides the readable interface;
the same ordered prediction CSV is produced in either mode. The script validates
unique, positive, BIGINT source-row and commune keys and finite required
predictors. A nonmissing nonfinite outcome is invalid; a NULL outcome is
excluded. Source key types are intentional: loading a decimal key as floating
point can round a noninteger into an integer. The publisher sample excludes 993
missing outcomes but retains log-outcome zero, leaving 5,006 households in 194
communes. `source_row` identifies a source record, not a household identifier
in the original survey. The script also accepts smaller valid numeric CSVs,
but rejects missing required predictors, duplicate/invalid keys, singular
design, insufficient residual degrees of freedom and fewer than two clusters.
SQL guard failures can report only `sql failed`.

Classical covariance uses `RSS/(N-K)`; HC1 is `N/(N-K)` times the row-score
sandwich. CR1 uses `G/(G-1)*(N-1)/(N-K)` times the commune-score sandwich.
Here K=7 includes the intercept; IID and HC1 t inference uses 4,999 DF, while
CR1 t/one-constraint F inference uses 193 DF. The regression result's residual
DF remains 4,999; the named estimates table identifies inference DF and the
number of clusters. None of these adjustments accounts for additional survey
stratification, weighting or design features. A non-rejection or small SE does
not establish the relevant assumptions.

`household_ols_predictions.csv` contains the complete-case source fields,
fitted values and residuals in source-row order. It is created without clobber.
The final retained model is the commune-clustered OLS model; it replaces any
prior model. This multi-command script is not transactional: an export collision
preserves the existing output owner and source, but prior model/table changes
and output events may already have occurred. Use an empty work directory and
remove an old export deliberately before rerunning.

## Independent evidence and reproduction

R 4.6.2's base QR and separately constructed row/commune-score sandwiches
validate all 240 coefficient, full covariance, SE, t, p-value, R², adjusted R²
and root-MSE fields, plus eight clustered test/linear-combination/interval
fields. Absolute tolerance is `1e-9`; nonzero p-values use relative `1e-8`,
and an underflowed reference zero requires exact zero. Every field of all 5,999
prepared source rows is tied to the pinned ASCII and independently parsed R
source; all 5,006 retained rows and fitted/residual values are checked against R.
The two actual interface exports are byte-identical. Synthetic R-reference
fixtures also exercise the positive zero outcome, missing-row exclusion, all
three covariance matrices, small cluster DF and prediction order. Integration
tests cover duplicate/invalid/rounded-decimal keys, nonfinite inputs, singular
design, one cluster, source integrity and export-owner collision. Auditor
forgery checks altered source, coefficient, covariance, fitted/residual cells,
and dropped rows.

To repeat the original-source numerical audit (R and Python are development
reference/audit tools, not runtime dependencies):

```sh
Rscript "$repo/examples/mma24p1olscluster/reference.R" /path/to/vietnam_ex1.asc reference
python3 "$repo/examples/mma24p1olscluster/check_reference.py" . reference /path/to/vietnam_ex1.asc
```

The publisher's [program](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.do)
SHA256 `74672f14199ad5925594132e223887db61eb35752624a567818f433e4b38b2d3`
and [log](https://cameron.econ.ucdavis.edu/mmabook/mma24p1olscluster.txt)
SHA256 `5e74c8de58eaf833b0070d68b289d61fad43831f3eb8b57c06818a6bf549837e`
use the DTA's underlying binary floats rather than the rounded ASCII. The [combined audit](household_comparisons.md#reproduce) reads DTA directly with the
new `reference.R --dta` mode. In a separate investigation, R `foreign::read.dta` plus the same independent QR and
sandwich formulas matched all 42 displayed OLS coefficient/SE fields within
`5e-8`. All category codes, keys and missingness agree row-by-row; maximum
DTA/ASCII numeric difference is `4.99695e-6`. This explains why original
DTA-based author figures are not the strict oracle for the ASCII workflow;
no native/ASCII tolerance was widened and binary identity is not claimed.
Optional reproduction, in a fresh directory containing `vietnam.csv`:

```sh
Rscript "$repo/examples/mma24p1olscluster/dta_reference.R" /path/to/vietnam_ex1.dta dta.csv
Rscript "$repo/examples/mma24p1olscluster/reference.R" dta.csv dta-reference --csv
python3 "$repo/examples/mma24p1olscluster/check_author.py" /path/to/vietnam_ex1.dta /path/to/mma24p1olscluster.txt dta.csv dta-reference vietnam.csv
```

The converter's default CSV retains the earlier15-significant-digit formatting;
earlier household DTA audits use that representation and do not establish
bit-for-bit DTA-to-CSV identity. Its optional `--precise` emits17 significant
digits for binary64 round trips, as used in the FE-bootstrap DTA audit; the
default is unchanged for existing reproductions.

Reference directories are development outputs and existing reference files
may be overwritten. The DTA converter refuses an existing destination.

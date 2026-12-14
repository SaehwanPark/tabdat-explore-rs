# PSID density and centred-rank LOWESS workflows

The [linear reference curve](linear.md) adds pointwise confidence limits
to the same schooling and log-wage sample. [Test for curvature](spline.md)
with a restricted cubic spline and inspect the fitted profile by marital status.
[Local regression](local.md) compares fixed-bandwidth local means and lines
with pointwise HC1 uncertainty at observed and new schooling values.

## Bounded outcome and source

Cameron–Trivedi (2005), §9.2.1 pp.295–297, Figure9.2; March2005
`mma09p1np.do` blocks for preparation/plugin bandwidth/three kernel densities.
This required Chapter9 illustration opens a missing analytical family. Reuse
native SQL/table/export and SVG line composition rather than introduce a new
estimator API, command or production dependency for a fixed descriptive analysis.
The [Figure 9.1 histogram](histogram.md) and the [Figure 9.3 LOWESS workflow](lowess.md)
share the same preparation. The three-curve density plot uses a script composition.

Sources: https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html and
https://cameron.econ.ucdavis.edu/mmabook/mmadata.html. Original assets remain
external; acquire `psidf3050.dat`, `mma09p1np.do` and `mma09p1np.txt` explicitly.
SHA256 pins:
- data: `2f24024edd599e74305924165e981790f96badb5f03048587a1b57cb74ce8346`
- program: `fdd77b2a381aa4f62c41ea570388764b4f20a54ce0c2fd91af8a83bd8d525ae4`
- log: `7f126f34b82db86480c3fe47e86e241c74271b650bd7e708757785ef559c01f8`

Original4856 fixed-width records/nine fields, females30–50; retain positive
earnings, age36, education neither missing nor0/98/99:177 rows. Topcode earnings
at100000, derive hourly wage and log wage. Preserve raw fields and source ordinals;
education controls the author's cohort despite not entering the density. Kids
are births, NOT current household children, and are not used. Marital coding is
irrelevant here and will remain raw rather than advertise a recoding workflow.

For selected finite log wages x_i, KDE f(x)=sum K((x-x_i)/h)/(N*h),
K(u)=.75*(1-u²) for |u|<1,0 otherwise. This is conventional Stata `epan2`, NOT
Stata's variance-normalized `epan`; bandwidths differ by sqrt(5).
Use sample SD (N−1), type7 linear quartiles and
s=min(SD,(q75−q25)/1.349), h=1.3643*1.7188*s/N^.2, then h/2,h,2h.
For original177 rows the quartiles also equal Stata's order statistics45/133.
The author's rule is a normal-reference robust-scale plugin, not cross-validation
or a universally optimal bandwidth. h uses log-hourly-wage units; the curve is
density per unit LOG wage, not a probability or a density in wage levels. Half h
reveals more local variation; twice h smooths more. These are alternative smoothing
choices, NOT confidence bounds. No weights, conditional regression, uncertainty
or density-model test is implied.
Reject insufficient/degenerate samples and nonpositive/nonfinite selected hours
or derived quantities before exports. Bound raw input10000 rows and fixed512
common grid points. Grid covers [min(x)−2h,max(x)+2h], the full three-curve support;
it is explicit, not a claim about undocumented historical Stata grid defaults.
Existing scatter overlays render the three curves; coincident plug-in grid marks
are evaluation points, NOT raw wage observations. This is not a new line command.

Precision is deliberate: native double calculations give h=.5453854422894842.
Stata's two default-float generated columns give h=.5453854164300618, matching
printed .54538542. Likewise SD .8281614360257001 versus .8281614349441063.
Do not widen tolerances or force float32 into production to hide this known
generated-storage difference. Audit both paths separately and preserve source
integers exactly; source data itself needs no DTA conversion.

## Acceptance and independent reference

1. Actual JSON/text script produces identical selected-source/bandwidth/density
   CSVs and three-line SVG; original177 membership/source ordinals are exact.
   All1536 grid ordinates and every rendered vertex match independent R/reference
   and independent standard-library reconstruction.
2. R4.6.1 direct vectorized kernel sums, sample SD/type7 quantiles validate all
   primary values (1e-11 absolute+1e-10 relative; source integers exact).
   Analytic kernel normalization/direct piecewise-quadratic integration checks
   total mass1; `stats::density` FFT at increasing resolution is a secondary
   approximation check, not an excuse to relax primary exact-formula tolerances.
3. Source audit pins assets, reproduces original177-row selection, verifies
   original printed cohort summaries/bandwidth on a separately reconstructed
   float32 path and documents native double differences explicitly.
4. Small synthetic fixture covers excluded education/age/zero earnings, topcoding,
   NULL raw education and all three curves. Shared-R/native wrong normalization,
   source membership, bandwidth and SVG geometry forgeries must fail audit.
5. Selected invalid hours/constant or empty cohort/malformed source/duplicate
   ordinals/existing output fail with input files unchanged; script is ordered,
   not transactionally rolling back earlier commands or already-written outputs.

## Reproduce and evidence

Build `cargo build --locked` at the repository root. In a fresh analysis directory,
acquire the three pinned assets from the authors' mmabook directory, then run:

```sh
repo=/absolute/path/to/tabdat-explore-rs
python3 "$repo/examples/mma09p1np/prepare.py" psidf3050.dat psid.csv
"$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/mma09p1np/density.td" > native.json
Rscript "$repo/examples/mma09p1np/reference.R" psid.csv reference psidf3050.dat
python3 "$repo/examples/mma09p1np/check_source.py" \
  mma09p1np.do mma09p1np.txt psidf3050.dat . reference
```

R/Python are development-only preparation/audit tools; the native script itself
needs neither. The script exports psid_selected.csv (raw source fields plus
capped earnings/hourly/log wage), psid_bandwidth.csv, psid_density.csv and SVG.
No existing file is replaced; use another fresh directory for --text. Named SQL
results reactivate with `use name`; SQL queries read `active`, not bare named
relation identifiers. No private backend name is used.

Native composition, independent R/frozen14-row control and source/geometry audits
are implemented. Original JSON/text CSVs AND SVG are byte-identical;48560 exact
original/R source fields,177 selected rows,4870 direct-R cells,1536 ordinates/
vertices,512 evaluation marks and103 author printed summary/plugin facts pass.
Direct native/R maximum discrepancy is1.78e-15. Separate float32 author audit
passes at half-last-printed-unit without weakening native tolerances. R's binned
FFT is secondary: original fine262144-grid maximum discrepancy1.83e-6 falls
within an explicit padded-grid Lipschitz interpolation bound; primary direct-R
and independent Python tests remain strict. Three piecewise-quadratic masses
are1 within1e-12, never renormalized to pass.

Four new actual-script/conversion tests, eight adjacent SQL/plot-workflow tests
and16 runtime SQL/scatter contracts pass (28 distinct passes, no ignored tests).
Changed-target Clippy passes. Independent read-only source/statistical review
found no issues; it inspected implementation/artifacts, not fresh executions.
For the density-only PR338, no production Rust/API/dependency changed and full
workspace/other-platform/release validation was not rerun. GitHub Actions is
disabled: local evidence, not CI success.

## Native centred-rank LOWESS: Figure9.3 source-data adaptation

The [method/limits/evidence](lowess.md) specify deterministic numeric-X/input-order
centred rank windows, nonrobust tricube local-linear fits and exactly coincident-X
local means. The author program labels Figure9.3 as§9.4.3. This is NOT R's
nearest-neighbour/default-robust LOWESS or certified historical Stata tied-curve
geometry; the unresolved historical entry remains required, not completed.

In a fresh directory with the same pinned assets and converted `psid.csv`:

```sh
"$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/mma09p1np/lowess.td" > lowess.json
Rscript "$repo/examples/mma09p1np/lowess_reference.R" psid.csv lowess_reference psidf3050.dat
python3 "$repo/examples/mma09p1np/check_lowess.py" . psid.csv lowess_reference \
  mma09p1np.do mma09p1np.txt psidf3050.dat
```

The three spans.8/.4/.1 are explicit; the generic command's parser default remains
2/3. Shared `prepare.td` selects the same177 source observations. The native script
prints within-schooling counts/observed means/span.1 row-fit MIN/MAX and exports
`psid_lowess.csv` (all source/derived columns+three fits) and `psid_lowess.svg`
(177 raw observations/three curves). Both formats have identical CSV/SVG bytes.
All2832 exported R cells/531 per-window QR fits and actual SVG vertices/528
connected segments/177 raw markers/48560 source fields pass independent audit;
maximum fitted difference6.67e-15. The14-row/70-cell diagnostic is also checked.
Independent native centred moments, R Householder QR and Python2x2 normal equations
agree under1e-11 absolute+1e-10 relative (source integers/counts/order exact).
The audit checks complete M/L path grammar, not just coordinate substrings.

Within-X MIN/MAX are row-fit ranges, NOT confidence bounds. Tight spans can vary
within ties, so these are not a unique function for new X. Neither plot shape nor
span comparison establishes optimality, uncertainty or causal schooling returns.
New DOUBLE columns leave prior model state untouched; subsequent predict/test
refer to that model. The whole example deliberately loads new data and is ordered,
nontransactional/no-clobber, not a dataset/model/output rollback transaction.
All three spans require selected N>=5 and the documented per-command work bound.
Constant Y/X are supported (unlike degenerate KDE bandwidths).

Kernel and integration/source reviews identified two P2s, both fixed: global Y
normalization could erase tiny unrelated local values (now window-local scaling
with nonzero/relative regressions), and coordinate-only SVG matching could accept
disconnected/closed curves (now complete grammar plus both forgeries). Reviews
inspected code/supplied evidence, not independently rerun tests. Local scope:
1618 distinct passes/two pre-existing ignored across279 current Cargo test artifacts,
including corrected admission-message expectation replays. A workspace nextest
attempt timed out before test startup; current original stats discovery stalled in
`_dyld_start` while its SHA-identical fresh copy discovered55 tests immediately.
The documented fresh-copy standard harness (package cwd/two concurrent artifacts)
completed broad checks; this is NOT a nextest pass. Workspace/all-target Clippy
passes with one job after a parallel timeout. No platform/release/CI claim.

## Density-specific exclusions and remaining work

No new density
command/parser claim, general KDE API, weights, automatic bandwidth
selection beyond the declared rule, confidence bands,
or historical Figure 9.3 tied-curve parity.
[Figure 9.4](kernels.md) compares four kernels on the same PSID sample.
The [neighborhood regressions](neighborhoods.md) compare running means, LOWESS and Epanechnikov local means.
[Figures 9.5–9.7](../mma09p2npmore/README.md) have a separate workflow
on the author's generated sample.

# Difference in differences with unit and period effects

This [Table 25.4 companion](README.md#paired-beforeafter-and-difference-in-differences)
compares the change in earnings from 1975 to 1978 among NSW participants
and PSID controls. With two common dates, the coefficient on the treated
group interacted with the post indicator equals the difference between
the two groups' mean changes. The [script](did.td) shows all three
covariance choices, cell diagnostics, a linear contrast and a test.

## Reproduce

Download the original [nswpsid.da1](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1)
and follow the [conversion contract](README.md). From the repository root
use a fresh results directory.

```sh
source_dir=/absolute/path/to/author-files
ex="$PWD/examples/mma25p1treatment"
app="$PWD/target/debug/tabdat-explore-rs"
cargo build --locked -p tabdat-explore-rs
cd "$(mktemp -d)"
python3 -B "$ex/prepare.py" "$source_dir/nswpsid.da1" nswpsid.csv
"$app" --json -f "$ex/did.td" > events
Rscript "$ex/did_reference.R" "$source_dir/nswpsid.da1"
python3 -B "$ex/check_did.py"
```

Use `--text` instead of `--json` in another fresh directory for a readable
report. The application needs neither R nor Python. The converter is for
this source file and the last two commands are independent checks.

## What changes between groups

| Group | People | Mean in 1975 | Mean in 1978 | Change |
| --- | ---: | ---: | ---: | ---: |
| NSW treated | 185 | 1,532.056 | 6,349.145 | 4,817.090 |
| PSID controls | 2,490 | 19,063.337 | 21,553.921 | 2,490.585 |

The estimated difference in changes is **2,326.505**. With unit CR1 the
95% interval is [1,062.478, 3,590.532]. The PSID comparison is observational.
The large initial difference highlights the importance of assessing the
comparison group. A causal reading requires credible parallel untreated
trends, stable group composition, no anticipation, no spillovers and
appropriate treatment timing. A single pre-period cannot verify a trend.
Dependence across people, for example at an assignment site, would
require different uncertainty calculations.

## Model, sample and inference

Use `panel person year` before `did earnings, treat(treat) post(post) cluster(person)`. The time key must be an exact integer. The binary post
indicator may itself be the time key. Keep treatment group constant by
person and use one shared transition from pre to post. A treatment status
that switches on after treatment is already the interaction, so using it
as the group indicator is rejected. Incomplete numerical rows are omitted.
Observed flags are checked before exclusions. Units without complete
observations on both sides of adoption drop out. Both arms must appear
at each retained time. Panels can be unbalanced and dates can be uneven.

The regression uses a separate intercept for each unit, indicators for all
nonreference periods, optional controls in input order and `did_interaction`
equal to the treatment group times post. The implementation demeans every
column by unit, including the period indicators, and solves the projected
model by scaled QR. This handles unbalanced panels without assuming that
a single subtraction of both sets of simple means removes both effects.
Controls must survive the projection. See the [panel DID model](https://www.stata.com/manuals/causaldidregress.pdf)
for background. No particular package's small-sample defaults are assumed.

Let N be retained rows, G units, T periods and p the number of controls
plus one interaction and T−1 time indicators. Residual df = N−G−p.
The sample has N = 5,350, G = 2,675 and p = 2.

| Option | SE | Covariance convention | Student t df |
| --- | ---: | --- | ---: |
| Default | 813.859282 | Classical with RSS divided by residual df | 2,673 |
| `robust` | 644.692124 | Row HC1 with N/(N−G−p) | 2,673 |
| `cluster(source_row)` | 644.631824 | Unit CR1 with G/(G−1) × (N−1)/(N−p) | 2,674 |

Unit CR1 sums projected scores within each person. It counts the time
effects in p and treats person effects as nested in their clusters, as
in the [one-way FE workflow](../mma21p1panel/README.md). It assumes many
independent units. Row HC1 allows heteroskedasticity and does not allow
arbitrary serial dependence. The separate [stacked group-by-period
regression](paired.td) uses four regressors in its CR1 correction and
gives SE 644.752. The historical program also used a different row-based
specification. The point comparison with Table 25.4 is separate from the
uncertainty calculations here.

`estat did` displays the 16 fitted-sample metrics, including the raw
cell contrast. With covariates or different participation patterns the
raw and adjusted contrasts can differ. `lincom` and `test` use the
slope covariance and the selected reference df. `predict component, xb`
uses only the current controls and interaction under the fitted declaration.
In this example it is 2,326.505 for treated participants in 1978 and zero
elsewhere. It excludes both sets of fixed effects.

## Independent checks

[Base R 4.6.2](did_reference.R) regresses one earnings change per person
on an intercept and treatment. The classical slope variance and HC1 match
the two-date panel algebra. The sum of squared change-regression influences
uses the stated nested multiplier for the unit covariance. The [checker](check_did.py)
compares 60 report cells, all 16 diagnostics, the t interval and F test
and all 5,350 source-aligned slope predictions. Maximum absolute discrepancy
was 3.82e−8 across report cells, including variances above 400,000, and
1.06e−10 across predictions. Bounds are 2e−9 + 1e−11 times reference
magnitude for the report and 1e−9 absolute for predictions, allowing
independent QR, accumulation and CSV rounding.

Run `Rscript "$ex/did_reference.R" --fixture` in a separate empty directory
to regenerate the [interleaved fixture](../../crates/tabdat-stats/tests/fixtures/did).
Its 46 units, four periods, 169 rows and two controls allow an independent
regression with all unit and time indicators explicit. It verifies all
three slope covariance matrices and t inference. The raw contrast is
1.938278 and the adjusted contrast is 2.150607. Tests also cover one-sided
units, precise identifiers, rank loss, inconsistent flags, failed prediction,
changed controls and retained diagnostics. Repeated cross-sections, staggered
adoption and clusters above the unit level are outside the workflow.

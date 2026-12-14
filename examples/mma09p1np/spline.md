# Does a straight line fit the schooling and wage data?

The 177 women in the Chapter 9 PSID analysis report 14 distinct schooling
values. Sixty-two report 12 years. A restricted cubic spline lets the slope
change smoothly while keeping the tails linear. On this sample the joint
test of a straight line gives F(3,172) = 6.3362, p = 0.000423. After adding
a common shift for marital status, F(3,171) = 5.6208, p = 0.001067.

This is a method extension of Cameron and Trivedi (2005), §9.4.3, p. 297.
The [authors' program](https://cameron.econ.ucdavis.edu/mmabook/mma09p1np.do)
uses LOWESS for Figure 9.3. The [historical ordering of ties](lowess.md)
remains unresolved. The spline uses all observations at a given grade, with
one common fitted value per profile at that grade.

## Run the example

Build with `cargo build --locked --release` in the repository. In an empty
directory download the source files, convert the fixed-width data once and
run [spline.td](spline.td). The original files stay outside the repository.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/mma09p1np"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSLO "$base/psidf3050.dat"
curl -fsSLO "$base/mma09p1np.do"
curl -fsSLO "$base/mma09p1np.txt"
python3 "$example/prepare.py" psidf3050.dat psid.csv
"$repo/target/release/tabdat-explore-rs" --json -f "$example/spline.td" > native.jsonl
```

[Shared preparation](prepare.td) takes women aged 36 with positive earnings
and observed schooling excluding codes 0, 98 and 99, from 4,856 records.
All 177 have positive hours. Use the authors' log of earnings capped at
100,000 divided by hours. Source labels date earnings to 1993 and hours
to 1992. The [straight-line comparison](linear.md) explains this measure.
Marital code 1 enters as `partner=1`, with codes 2–5 as reference. The script
rejects unknown codes before exporting. It leaves `kids` out of the design.

## Fit and test curvature

```text
mkspline grade = educatn, cubic knots(8 10 12 14 16)
regress lnhwage grade1 grade2 grade3 grade4 partner, robust
test grade2 grade3 grade4
lincom partner
predict curve, xb interval
predict curve_se, stdp
```

The five fixed knots give four columns. `grade1` is years of education.
The three remaining columns span departures from linearity. Testing all
three together compares the fitted curve with a straight line. The knots
divide the range 8–16 at two-year intervals, with 11 observations below
8 and nine above 16. This simple choice avoids repeated percentile knots
in a sample concentrated at 12. Inference conditions on those knots.

| Model | N | Residual df | R² | Curvature F | p |
| --- | ---: | ---: | ---: | ---: | ---: |
| Schooling only | 177 | 172 | 0.2090 | 6.3362 | 0.000423 |
| Schooling plus married indicator | 177 | 171 | 0.2437 | 5.6208 | 0.001067 |

Both fits use an intercept and observation-level HC1 with correction N/(N−K).
The second model imposes one schooling curve and a constant vertical shift
of 0.3567 log points for married women (SE 0.1464, 95% CI 0.0678 to 0.6456).
At 12 years, the two predicted means of log hourly wage are 2.126 for married
women and 1.770 for the reference group. This is a descriptive association.
Row-level inference assumes independent observations. The straight-line
example also checks sensitivity to clustering by interview.

## Read the outputs

- `spline_wages.csv` keeps source order, the original indicator, four basis
  columns, and predictions, SEs and pointwise 95% t limits for the unadjusted
  curve and each adjusted profile.
- `spline_grid.csv` evaluates both adjusted profiles on 141 grades from 3 to
  17 in steps of 0.1. Recreate the four columns with the same knots after
  changing rows. `predict` uses the saved fit and the materialized columns.
- `spline_profiles.svg` compares adjusted profiles. `spline_married.svg` and
  `spline_other.svg` show pointwise limits. At grade 3 all three observed
  women are married. Interpret the reference profile there as extrapolation
  under the common-curve restriction. Grade 5 is unobserved in either group.

The limits describe a fitted conditional mean at a fixed grade and profile.
They exclude future residual variation and model selection. There is no
simultaneous coverage guarantee or smoothing-bias correction.

## Verify independently

```sh
Rscript "$example/spline_reference.R"
python3 "$example/check_spline.py"
```

[The R reference](spline_reference.R) samples the fixed-width file directly,
uses [natural splines](https://stat.ethz.ch/R-manual/R-devel/library/splines/html/ns.html)
and fits by QR. Three second differences of fitted values at the five
equidistant knots span the null of a straight line. The test uses their
joint sandwich covariance. For coefficient comparisons only, a separate
change of basis maps this fit and covariance to the
[restricted truncated-power convention](https://www.stata.com/manuals/rmkspline.pdf#page=6).

[The checker](check_spline.py) verifies the three source hashes and 40 events,
1,239 input fields, all 1,272 basis cells against rational arithmetic,
four fit summaries, 44 coefficient and inference fields, 61 covariance cells,
both F tests and probabilities, six shift fields, 2,124 observed-row
projections, 987 grid fields and 2,256 SVG coordinates. Tolerances are scaled
by one plus the absolute reference value. Allow 4e−15 for basis evaluation,
2e−10 for changed coordinates, Wald statistics and plotted positions, and
2e−11 for predictions. The powers have correlated columns, so changing
coordinates is less precise than predicting in the natural spline basis.
[Runtime tests](../../crates/tabdat-runtime/tests/spline_contract.rs) check
missingness, row order, a final-column collision, late overflow, work bounds,
empty data and scoring after a table change.

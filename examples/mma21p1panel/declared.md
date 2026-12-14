# Declare the MOM panel and compare wage slopes

Use [declared.td](declared.td) to compare within-person and between-person
associations in the Chapter 21 manual example. Each of the 532 people has
one observation per year from 1979 through 1988. All 5,320 observations
have finite log hours and log wages. The declaration and transformations
are a native route to the [manual comparison](manual_comparisons.md).

## Run the example

Download `MOM.dat` from the [source catalog](manual_inventory.md#publisher-catalog-and-provenance).
Keep the original file unchanged. From the repository root, use a fresh
directory for each run.

```sh
source_dir=/absolute/path/to/author-files
ex="$PWD/examples/mma21p1panel"
app="$PWD/target/debug/tabdat-explore-rs"
cargo build --locked -p tabdat-explore-rs
cd "$(mktemp -d)"
sh "$ex/prepare.sh" "$source_dir/MOM.dat" MOM.csv
"$app" --json -f "$ex/declared.td" > events
Rscript "$ex/declared_reference.R" "$source_dir/MOM.dat"
python3 -B "$ex/check_declared.py"
```

For a readable report use `--text` instead of `--json` in another fresh
directory. Only the last two commands above require R or Python. Both modes
export `declared.csv` with all source rows in their original order and four
additional columns.

## Interpret the comparison

```text
panel id year
panel
xtdata lnhr lnwg, within
xtdata lnhr lnwg, between
xtreg lnhr lnwg, fe
xtreg lnhr lnwg, be
regress lnhr_within lnwg_within, noconstant
```

| Regression | Log wage slope | Classical SE | Residual df |
| --- | ---: | ---: | ---: |
| Within fixed effects | 0.167675 | 0.018870 | 4,787 |
| Between people | 0.066838 | 0.019663 | 530 |
| Demeaned variables through the origin | 0.167675 | 0.017901 | 5,319 |

Within a person, a 1% higher wage is associated with about 0.168% more hours.
Comparing people by their averages yields about 0.067%. Persistent differences
between people can affect the second comparison. These are associations
under a one-slope model.

The demeaned regression reproduces the within slope. Its ordinary SE uses
5,319 residual degrees of freedom. The FE regression accounts for 532 unit
intercepts and one slope. Multiplying the ordinary SE by √(5319/4787)
reproduces the classical FE SE here. This adjustment applies to this
common-sample, no-intercept, model-based comparison. It is not a general
cluster correction.

`xtdata`, unlike a regression, computes each group's mean separately for
each requested variable. Select a common complete sample first to reproduce
an estimator with missing values. The between columns repeat each unit mean
on every source row. In an unbalanced panel, regressing these columns on all
rows weights people by row count. `xtreg ..., be` gives each contributing
person one observation.

## Key and data checks

`panel id year` validates complete, unique key pairs without sorting.
`panel` reports equal observation counts and a common observed time grid
separately. The script also checks that the ten periods are precisely
1979–1988. The declaration alone permits gaps. Explicit keys such as
`xtreg lnhr lnwg, fe id(id) time(year)` override the declaration for one
fit. `panel clear` releases the declaration while leaving stored estimates
and the active dataset in place. For the mutation rules see
[panel result contracts](../../docs/reference/command-results.md#panel-declarations-and-transforms).

The [base R reference](declared_reference.R) reads the original ASCII file,
computes individual means with `ave`, fits OLS with person indicators and
a separate equal-weight person-mean regression. The
[checker](check_declared.py) compares row identity and the nine converted
source fields exactly, all 21,280 transformed values, three residual df and
six coefficient or SE checks. The largest absolute differences were below
3.11e−15 for the transformations and 1.41e−15 for the fitted quantities.
Limits of 1e−12 for means and 1e−10 for fits allow for accumulation order,
indicator QR and the native within projection.

[Declaration tests](../../crates/tabdat-runtime/tests/panel_contract.rs)
exercise missing and duplicate keys, key mutations, named tables and changes
of observation unit. [Transformation tests](../../crates/tabdat-runtime/tests/xtdata_contract.rs)
cover interleaved groups, missing values, empty results and name collisions.
This adds no printed cells beyond the separately audited Chapter 21 reports.
[Integer-period lags, leads and changes](calendar.md) use the same
declaration. Date calendars, inline lag syntax and file-persistent metadata
remain outside this workflow.

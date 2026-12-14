# Estimate a weighted mean without losing the survey design

The NHANES II public example contains 10,351 observations. A count of
distinct PSU codes alone would give two units. The design uses two primary
sampling units within **each** of 31 strata, giving 62 PSUs and 31 design
degrees of freedom. The example below keeps those distinctions in both
full-sample and subpopulation uncertainty.

This is a supplementary example for stratified and clustered sampling.
The [MMA Vietnam household analysis](../mma24p1olscluster/README.md)
uses the commune as a cluster. We do not impute a survey design for it.

For a fitted age profile, continue with the
[survey regression example](regression.md) and its own NHANES II extract.
For a binary response, [estimate odds ratios and probabilities](binary.md)
using the same data as the summaries below.
For a count outcome, [model the number of other household members](poisson.md)
and keep the ten PSUs without rural respondents in the rural domain variance.

## Run

Build with `cargo build --locked --release` in the repository. In an empty
directory, obtain the [Stata survey manual dataset](https://www.stata-press.com/data/r19/svy.html).
The original DTA is external to the repository.

```sh
repo=/absolute/path/to/tabdat-explore-rs
example="$repo/examples/nhanes-survey"
curl -fsSLO https://www.stata-press.com/data/r19/nhanes2d.dta
"$repo/target/release/tabdat-explore-rs" --text -f "$example/summaries.td"
"$repo/target/release/tabdat-explore-rs" --json -f "$example/summaries.td" > native.jsonl
```

For an interactive analysis, enter the relevant commands from
[summaries.td](summaries.td). Declare the design explicitly after loading.
TabDat does not import saved survey settings from the DTA.

```text
use nhanes2d.dta
svyset psu [pweight=finalwgt], strata(strata)
svyset
svy: mean age height weight female
svy: total female rural
svy, subpop(female): mean age height weight
svy, subpop(female): mean heartatk
svy, subpop(female): total heartatk
```

## Inspect the sample and estimates

These are descriptive estimates for this historical survey population.
`finalwgt` is the probability weight. The field called `weight` is an
observed body measurement. They play different roles in the design.

| Quantity | Rows contributing to the point estimate | Estimate | SE |
| --- | ---: | ---: | ---: |
| Mean age | 10,351 | 42.25264 | 0.30267 |
| Share coded female | 10,351 | 0.52065 | 0.00573 |
| Population total coded female | 10,351 | 60,998,033 | 1,396,159.24 |
| Mean age within the female domain | 5,436 | 42.56537 | 0.37263 |
| Share with `heartatk=1` within that domain | 5,434 | 0.01932763 | 0.00170209 |
| Total with `heartatk=1` within that domain | 5,434 | 1,178,437 | 109,020.53 |

The full sample has weight sum 117,157,513. For the last two requests,
two women have no observed response. After omitting them, the design
contains 10,349 rows with weight sum 117,131,111. The 5,434 remaining women
represent 60,971,631 weighted units. Contributions outside the domain are
zero. Retaining those rows preserves their design information. All 62 PSUs
have members in this particular domain.

The weighted proportion is 1,178,437 / 60,971,631. Its 95% t interval is
[0.0158562, 0.0227991]. Estimate, SE and both endpoints agree at seven
decimal places with [Stata, Subpopulation estimation, example 1](https://www.stata.com/manuals/svysubpopulationestimation.pdf#page=1).
A change of weight units preserves a mean and its SE but changes totals
and total SEs proportionally.

## What contributes to the variance

For each observation, the total's influence is weight times value. For a
mean, replace the value by its deviation from the mean and divide by the
domain weight sum. Set both contributions to zero for nonmembers. Sum
these vectors by PSU within stratum, center them within each stratum,
and sum the outer products with multiplier `m/(m−1)` for m local PSUs.
This gives a full joint covariance for each requested variable list.

The one-stage [linearization](https://www.stata.com/manuals/svyvarianceestimation.pdf)
assumes independent strata and with-replacement PSU sampling. It omits
finite-population corrections and additional sampling stages. A stratum
with fewer than two PSUs fails explicitly. The t limits are pointwise and
unclipped, even for a proportion. Missing responses receive no imputation
or nonresponse adjustment.

## Independent verification

Use R with `survey` and `readstata13` for this development check. The
native application uses neither package. The reference run used versions
4.5 and 0.11.0 respectively.

```sh
Rscript "$example/reference.R"
python3 "$example/check.py"
```

[The reference](reference.R) reads the original DTA separately and uses
nested survey IDs, `svymean`, `svytotal` and `confint` with 31 df.
[The checker](check.py) pins the original SHA-256, checks eight events
and compares five analysis samples including all 51,751 selected weights
and 16,304 domain indices. All 44 estimates, SEs and confidence endpoints
and 31 covariance entries are compared to R. Counts and row identities
are exact. A tolerance of 3e−11 times one plus the reference magnitude
allows different summation orders and inverse-t routines. The printed
reference uses a separate half-unit-in-the-last-place tolerance.

The [synthetic design](../../crates/tabdat-stats/tests/fixtures/survey/reference.R)
has two, three and four PSUs per stratum and one PSU with no domain members.
[Session tests](../../crates/tabdat-runtime/tests/survey_contract.rs)
exercise invalid weights and indicators, wide identifiers, listwise
missingness, singleton strata, table ownership, renames and prior-model
preservation.

# Robust joint Anderson–Rubin inference

This synthetic method workflow fills a graduate-IV inference requirement; it is
not a newly replicated Cameron–Trivedi illustration. It uses 72 source rows,
two endogenous regressors, one included exogenous control,
three excluded instruments and an intercept. The supplied joint null is
`(x1,x2)=(1.7,-0.6)`. There are no weights, factors or endogenous nuisance
coefficients. The deterministic generator and independent base-R reference are
[robust_ar_reference.R](../../crates/tabdat-stats/tests/fixtures/robust_ar_reference.R).

## Run

From the repository root:

```sh
cargo build --locked --bin tabdat-explore-rs
repo="$PWD"
work=$(mktemp -d)
cp crates/tabdat-stats/tests/fixtures/robust_ar_data.csv "$work/"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$repo/examples/robust-ar/analysis.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/analysis.td")
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_reference.R "$work"
```

R is development-only. The native workflow needs only the committed CSV and Rust
binary. Compare the generated reference/data CSVs with their committed fixtures.
Source rows 2 (outcome) and 8 (instrument) are missing: HC1 retains 70 records in
source order. Cluster inference additionally excludes source row 17 (missing
group), retaining 69 records and all 12 interleaved groups. The tests check exact
retained source indices, including this difference, rather than merely N.

## Meaning and numerical evidence

Under the complete null, `y − 1.7*x1 + 0.6*x2` is regressed on `1,w,z1,z2,z3`.
All three excluded-instrument coefficients are jointly zero under the maintained
linear model and valid instruments. The unrestricted auxiliary residuals supply
the row or grouped scores. The auxiliary parameter count is 5, whereas the
parent IV parameter count is 4. HC1 multiplies the sandwich by `N/(N−5)`;
CR1 multiplies it by `G/(G−1)*(N−1)/(N−5)`. The full three-coefficient Wald
statistic has an **asymptotic chi-square(3)** reference. No F or G−1 t reference is
substituted. This follows the auxiliary-regression AR construction described in
[Stata's IV postestimation methods](https://www.stata.com/manuals/rivregresspostestimation.pdf),
with the corrections here explicitly selected; exact software-default parity is
not claimed.

| Covariance | Correction | Wald chi-square(3) | Upper-tail p |
| --- | ---: | ---: | ---: |
| HC1 | 1.07692307692308 | 3.53464562620592 | 0.316296420698153 |
| One-way CR1 | 1.15909090909091 | 35.2116876251244 | 1.099029699071e-7 |

Base R4.6.1 `lm.fit`, explicit sandwich matrix operations and `pchisq` independently
validate all six controlled/no-intercept/no-exogenous-control × HC1/cluster cases.
Correction, statistic and tail tolerances are 1e-10 relative (a 1e-30 numerical
floor for the smallest tail). The tests also vary instrument units and reverse
row/group order, and hold the adjusted outcome fixed while removing first-stage
relevance entirely. This checks the absence of a relevance denominator; the
fixture itself is not a simulation of weak-IV size or power. Runtime/CLI tests check retained behavior after edits, output
metadata, null errors, missing groups and rank failures, script stopping before
later file effects, and unchanged fit/data state. The existing classical F and
homoskedastic scalar/projected confidence-set tests remain in the suite beside
the robust scalar confidence-set tests documented below.

Weak-identification robustness does not relax instrument validity or correct-model
assumptions. HC1 requires independent observations; CR1 permits within-group
dependence but requires independent groups and many-group asymptotics. Twelve
synthetic groups validate arithmetic, not nominal coverage or few-cluster
accuracy. There is no automatic covariance-rank reduction: rank-limited joint
tests fail. The joint-test slice does not supply multiple-instrument robust
confidence sets, endogenous-subvector inference, HAC/survey inference,
overidentification or instrument-validity tests.

## Robust scalar confidence set

The separate [`scalar_ci.td`](scalar_ci.td) and
[`scalar_ci_clustered.td`](scalar_ci_clustered.td) workflows invert the HC1 or
one-way CR1 auxiliary Wald test for exactly one endogenous regressor and one
excluded instrument. Included exogenous coefficients remain unrestricted. This
is synthetic method evidence, not a Cameron–Trivedi illustration or a weak-IV
coverage simulation.

From the repository root:

```sh
repo="$PWD"
work=$(mktemp -d)
cp crates/tabdat-stats/tests/fixtures/robust_ar_ci_data.csv "$work/"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$repo/examples/robust-ar/scalar_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/scalar_ci_clustered.td")
```

The base R 4.6.2 generator and independent reference are
[`robust_ar_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_ci_reference.R).
It uses direct `lm.fit`, explicit observation/group score sandwiches and
`polyroot`; R is development-only. Source rows 2 and 8 are missing the outcome
and instrument, so HC1 retains 78 of 80 rows. The clustered script also excludes
source row 17 for its missing group, retaining 77 rows and 10 groups. Both
scripts change the current data after fitting and report the same set again,
confirming that inference reuses the retained sample and does not refit.

| Covariance | Auxiliary K / residual DF | Correction | 95% set |
| --- | ---: | ---: | --- |
| HC1 | 3 / 75 | 1.04 | [1.36445194119086, 1.96845342740648] |
| CR1, 10 groups | 3 / 74 | 1.14114114114114 | [1.20537141708336, 2.13637942939771] |

The reference distribution is asymptotic chi-square(1), with critical value
3.84145882069413. The one-instrument test inversion is a quadratic inequality;
the implementation solves it analytically without a finite grid. Tests check
sample indices, corrections, endpoints, test membership and retained-state
behavior within absolute 1e-10. HC1 assumes independent rows. CR1 assumes
independent groups with many-group asymptotics; neither gives finite-sample
coverage guarantees. This one-instrument result does not cover multiple
endogenous regressors or robust projection.

## Robust two-, three-, four- and five-instrument confidence sets

[`two_instrument_ci.td`](two_instrument_ci.td) and
[`two_instrument_ci_clustered.td`](two_instrument_ci_clustered.td) use one
endogenous regressor and two excluded instruments. The auxiliary regression
has K=4 and residual DF=16; the joint null uses chi-square(2), with 95% critical
value 5.99146454710798. The deterministic 20-row fixtures and independent base
R reference are in
[`robust_ar_multi_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_multi_ci_reference.R).
HC1 returns two rays and a bounded component; CR1 returns two rays. The
all-real scripts retain a small nonzero first-stage loading.

[`three_instrument_ci.td`](three_instrument_ci.td) and
[`three_instrument_ci_clustered.td`](three_instrument_ci_clustered.td) extend
the same workflow to three excluded instruments. These 36-row fixtures have
K=5, residual DF=31, and the chi-square(3) critical value 7.81472790325118.
The independent Base R 4.6.2 reference and generated data are in
[`robust_ar_three_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_three_ci_reference.R).
It validates a three-component HC1 set, a disjoint CR1 set, an all-real HC1
set, and a six-root CR1 boundary with four accepted components. The last case
is runnable with
[`three_instrument_ci_six_roots_clustered.td`](three_instrument_ci_six_roots_clustered.td).
Tests compare all endpoints and direct Wald probes, corrections, rank and
rescaling behavior, retained fit state, and text/JSON reporting. HC1 uses
correction 1.16129032258065; CR1 uses 1.2316715542522 for 12 groups.
R is development-only; native scripts need only the committed CSV and Rust
binary. See [`multiple-instrument.md`](multiple-instrument.md) for reference
endpoints and statistical limits.

[`four_instrument_ci.td`](four_instrument_ci.td),
[`four_instrument_ci_clustered.td`](four_instrument_ci_clustered.td) and
[`four_instrument_ci_all_real.td`](four_instrument_ci_all_real.td) extend the
same workflow to four excluded instruments. These 48-row fixtures have K=6,
residual DF=42 and the chi-square(4) critical value 9.48772903678115. The
independent Base R 4.6.2 reference and generated data are in
[`robust_ar_four_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_four_ci_reference.R).
HC1 and CR1 produce bounded sets for the multiple case, an empty set for the
all-real-labelled case, and a two-component CR1 set with four real boundary
roots. Corrections are 1.14285714285714 for HC1 and 1.22077922077922 for CR1
with 12 groups. The degree-eight method supports up to eight roots and five
accepted components; tests compare independent endpoints and probes, retained
state, text/JSON, rescaling and failure paths.

[`five_instrument_ci.td`](five_instrument_ci.td) and
[`five_instrument_ci_clustered.td`](five_instrument_ci_clustered.td) extend the
same workflow to five excluded instruments. The 100-row fixture has K=7 and
residual DF=93, with a 95% chi-square(5) critical value of 11.0704976935164.
Its independent Base R 4.6.2 reference and generated datasets are in
[`robust_ar_five_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_five_ci_reference.R).
For the multiple design, HC1 gives [1.06421221080996, 1.39773070439002] and
CR1 with 20 groups gives [1.16236801651081, 1.39363336463301]. Corrections are
1.0752688172043 and 1.12054329371817. A second design yields an empty CR1 set
and a bounded HC1 set. The degree-ten method supports up to ten boundary roots
and six set components. Tests compare endpoints and direct Wald probes,
rescaling, retained state, text/JSON and upper-bound rejection.

[`six_instrument_ci.td`](six_instrument_ci.td) and
[`six_instrument_ci_clustered.td`](six_instrument_ci_clustered.td) extend the
same workflow to six excluded instruments. The 150-row fixtures have K=8 and
residual DF=142, with a 95% chi-square(6) critical value of 12.591587243744.
The independent Base R 4.6.2 generator/reference is
[`robust_ar_six_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_six_ci_reference.R).
For the primary design, HC1 gives [0.915364151803677, 1.53507912187761] and
CR1 with 25 groups gives [0.951605392208714, 1.45797127952922]. Corrections are
1.05633802816901 and 1.09301643192488. A second design independently checks
HC1 [0.744654120556704, 1.63797231436378] and CR1
[0.848220516944529, 1.52707474910469]. The degree-twelve method supports up to
twelve real roots and seven accepted components. Tests compare reference
endpoints and direct Wald probes within 3e-8, correction and metadata, instrument
rescaling, retained state, JSON/text output and upper-bound rejection.

[seven_instrument_ci.td](seven_instrument_ci.td) and
[seven_instrument_ci_clustered.td](seven_instrument_ci_clustered.td) extend the
same workflow to seven excluded instruments. The deterministic 168-row designs
have one included control, K_aux=9 and residual DF=159; the 95% chi-square(7)
critical value is 14.0671404493402. The independent Base R 4.6.2 generator and
reference are in
[robust_ar_seven_ci_reference.R](../../crates/tabdat-stats/tests/fixtures/robust_ar_seven_ci_reference.R).
The primary HC1 set is [0.87058126469739, 1.50944638151829] and the CR1 set
with 24 groups is [1.03741500489376, 1.47495371597571]. Corrections are
1.05660377358491 and 1.09598031173093. A second design independently checks
HC1 [1.11163705575731, 1.51047538844265] and CR1
[1.17198974024994, 1.53810157793966]. The degree-fourteen method supports
fourteen real roots and eight accepted components. Tests compare endpoints and
direct Wald probes within 3e-8, rescaling, retained state, text/JSON and
upper-bound rejection.

Regenerate both data fixtures and the independent reference by running
robust_ar_seven_ci_reference.R with Base R 4.6.2; the script writes the two
CSV inputs and reference results to its output directory. From the repository
root, run:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_seven_ci_reference.R "$work" > "$work/robust_ar_seven_ci_reference.csv"
The eight- through twenty-five-instrument extensions are documented below;
q26 and higher remain unsupported.

[`eight_instrument_ci.td`](eight_instrument_ci.td) and
[`eight_instrument_ci_clustered.td`](eight_instrument_ci_clustered.td) extend
the same scalar workflow to eight excluded instruments. The deterministic
192-row designs have one included control, K_aux=10 and residual DF=182; the
95% chi-square(8) critical value is 15.5073130558655. The independent Base R
4.6.2 generator and reference are in
[`robust_ar_eight_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_eight_ci_reference.R).
For the primary design, HC1 gives [1.0887754541176, 1.40883145836894] and CR1
with 24 groups gives [1.22474047234525, 1.32397269272157]. Corrections are
1.05494505494505 and 1.09507883420927. A second design checks HC1
[1.11427595691973, 1.40051392176535] and CR1
[1.01318139921973, 1.37571882762637]. Rust compares all endpoints and six
direct Wald probes per design/covariance, rescaling, retained state and
text/JSON. The degree-sixteen method supports sixteen roots and nine accepted
components; the nine- and ten-instrument cases follow below.

Regenerate the inputs and reference from the repository root with Base R 4.6.2:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_eight_ci_reference.R "$work" \
  > "$work/robust_ar_eight_ci_reference.csv"
cmp examples/robust-ar/robust_ar_eight_ci_multiple_data.csv \
  "$work/robust_ar_eight_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_eight_ci_secondary_data.csv \
  "$work/robust_ar_eight_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_eight_ci_reference.csv \
  "$work/robust_ar_eight_ci_reference.csv"
```

[`nine_instrument_ci.td`](nine_instrument_ci.td) and
[`nine_instrument_ci_clustered.td`](nine_instrument_ci_clustered.td) extend
the same scalar workflow to nine excluded instruments. The deterministic
216-row designs have one included control, K_aux=11 and residual DF=205; the
95% chi-square(9) critical value is 16.9189776046204. The independent Base R
4.6.2 generator and reference are in
[`robust_ar_nine_ci_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_nine_ci_reference.R).
For the primary design, HC1 gives [0.911362825704433, 1.28291406681336] and CR1
with 24 groups gives [0.945792747726182, 1.20035149024702]. Corrections are
1.05365853658537 and 1.09437963944857. A second design checks HC1
[1.072618576308, 1.2584091894859] and an empty CR1 set. The Base R reference
cross-checks degree-eighteen determinant coefficients with numeric `det()` at
19 Chebyshev nodes before checking endpoints and six direct Wald probes per
design/covariance. Rust compares endpoints within 3e-8, rescaling, retained
state, text/JSON output and q25 rejection. The degree-eighteen method supports
eighteen roots and ten accepted components.

Regenerate both data fixtures and the independent reference from the repository
root with Base R 4.6.2:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_nine_ci_reference.R "$work" \
  > "$work/robust_ar_nine_ci_reference.csv"
cmp examples/robust-ar/robust_ar_nine_ci_multiple_data.csv \
  "$work/robust_ar_nine_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_nine_ci_secondary_data.csv \
  "$work/robust_ar_nine_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_nine_ci_reference.csv \
  "$work/robust_ar_nine_ci_reference.csv"
```

Twenty-six or more excluded instruments remain unsupported.

## Robust projected coefficient sets

[`projected_ci.td`](projected_ci.td) and
[`projected_ci_clustered.td`](projected_ci_clustered.td) project the full
chi-square(2) joint AR region for two endogenous regressors and two excluded
instruments onto either named coefficient. The other endogenous coefficient
remains unrestricted; no estimate is plugged in. The 48-row synthetic design
has an intercept, one included control, two endogenous regressors, two excluded
instruments and 12 four-row groups. K_aux=4, residual DF=44, and the 95% critical
value is 5.99146454710798. HC1/CR1 corrections are 1.09090909090909 /
1.16528925619835.

The committed data are `projected_ar_data.csv`. The independent development-only
Base R 4.6.2 generator/reference is
[`robust_ar_projected_reference.R`](../../crates/tabdat-stats/tests/fixtures/robust_ar_projected_reference.R).
It computes direct auxiliary-OLS HC1/CR1 Wald statistics, profiles the nuisance
coefficient over a broad pilot grid, refines local minima with `optimize`, and
brackets target endpoints with `uniroot`. Regenerate the data and reference CSV
from the repository root with:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_projected_reference.R "$work" \
  > "$work/robust_ar_projected_reference.csv"
cmp examples/robust-ar/projected_ar_data.csv "$work/projected_ar_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_projected_reference.csv \
  "$work/robust_ar_projected_reference.csv"
```

The four bounded 95% sets are:

| Covariance | Coefficient | 95% set |
| --- | --- | --- |
| HC1 | x1 | [0.789041366121279, 1.65982451868902] |
| HC1 | x2 | [-1.10737758826908, -0.234526183277661] |
| CR1, 12 groups | x1 | [0.331931575649699, 2.27083168350681] |
| CR1, 12 groups | x2 | [-2.01629567401708, 0.208762765550004] |

The Rust solver partitions target values using polynomial resultant roots and
roots where nuisance-polynomial coefficients vanish; it does not use a finite
search grid. The reported result is the closed conservative envelope, which can
include a target value approached only as the nuisance coefficient diverges.
Numerical boundary or candidate covariance ambiguity yields a marked all-real
fallback; a score covariance singular throughout the null plane is an error.
Polynomial tests additionally cover disjoint and singleton projection shapes.
CR1 needs at least three retained groups and independent groups with many-group
asymptotics; these fixtures do not establish few-cluster reliability or coverage.
This method evidence does not cover the three-endogenous/three-instrument DATA66
design in the textbook schooling example.

Run the examples from a temporary directory after building the binary:

```sh
repo="$PWD"
work=$(mktemp -d)
cp crates/tabdat-stats/tests/fixtures/robust_ar_multi_ci*csv "$work/"
cp crates/tabdat-stats/tests/fixtures/robust_ar_three_ci*csv "$work/"
cp crates/tabdat-stats/tests/fixtures/robust_ar_four_ci*csv "$work/"
cp examples/robust-ar/robust_ar_five_ci*csv "$work/"
cp examples/robust-ar/projected_ar_data.csv "$work/"
cp examples/robust-ar/robust_ar_six_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_seven_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_seven_ci_secondary_data.csv "$work/"
cp examples/robust-ar/robust_ar_eight_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_eight_ci_secondary_data.csv "$work/"
cp examples/robust-ar/robust_ar_nine_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_nine_ci_secondary_data.csv "$work/"
cp examples/robust-ar/robust_ar_ten_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_ten_ci_secondary_data.csv "$work/"
cp examples/robust-ar/robust_ar_eleven_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_twelve_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_thirteen_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_fourteen_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_fifteen_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_sixteen_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_seventeen_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_eighteen_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_nineteen_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_twenty_ci_multiple_data.csv "$work/"
cp examples/robust-ar/robust_ar_twenty_one_ci_multiple_data.csv "$work/"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/two_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/two_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$repo/examples/robust-ar/two_instrument_ci_all_real.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/three_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/three_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$repo/examples/robust-ar/three_instrument_ci_six_roots_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/four_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/four_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$repo/examples/robust-ar/four_instrument_ci_all_real.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/five_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/five_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/six_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/six_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/seven_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/seven_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/eight_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/eight_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/nine_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/nine_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/ten_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/ten_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/eleven_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/eleven_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/twelve_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/twelve_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/thirteen_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/thirteen_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/fourteen_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/fourteen_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/fifteen_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/fifteen_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/sixteen_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/sixteen_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/seventeen_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/seventeen_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/eighteen_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/eighteen_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/nineteen_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/nineteen_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/twenty_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/twenty_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/twenty_one_instrument_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/twenty_one_instrument_ci_clustered.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$repo/examples/robust-ar/projected_ci.td")
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$repo/examples/robust-ar/projected_ci_clustered.td")
```



## Ten excluded instruments

[`ten_instrument_ci.td`](ten_instrument_ci.td) and
[`ten_instrument_ci_clustered.td`](ten_instrument_ci_clustered.td) extend the
scalar HC1/CR1 workflow through ten excluded instruments. The 240-row designs
have one included control, K_aux=12 and residual DF=228. At 95%,
chi-square(10)=18.3070380532751; HC1/CR1 corrections are 1.05263157894737 and
1.09382151029748 (24 groups).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [0.954530263639083, 1.303078784421] | [0.967341667827175, 1.2132537558033] |
| secondary | [1.08640362505417, 1.35816576012896] | [1.22845849212421, 1.35889967966114] |

The Base R 4.6.2 reference checks the degree-twenty determinant at 21 Chebyshev
nodes, `polyroot` endpoints, and six direct Wald probes for each design and
covariance. Rust checks endpoints within 3e-8, metadata, corrections, rescaling,
JSON/text, and q=17 failure atomicity. The solver boundary test covers twenty
real roots and eleven accepted components. Regenerate fixtures and reference:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_ten_ci_reference.R "$work" \
  > "$work/robust_ar_ten_ci_reference.csv"
cmp examples/robust-ar/robust_ar_ten_ci_multiple_data.csv \
  "$work/robust_ar_ten_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_ten_ci_secondary_data.csv \
  "$work/robust_ar_ten_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_ten_ci_reference.csv \
  "$work/robust_ar_ten_ci_reference.csv"
```

Degree-four through degree-twenty boundaries are solved by
recursively isolating derivative roots and checking every intervening region,
without a finite grid.
Repeated or ambiguous roots and singular or ill-conditioned score covariance
fail explicitly. This remains synthetic method evidence, not a
Cameron–Trivedi illustration or a claim of instrument validity. Twelve or more
excluded instruments, robust projection outside the bounded two-endogenous/
two-instrument slice, larger endogenous systems, HAC/survey covariance and
few-cluster inference remain unsupported.

## Eleven excluded instruments

[`eleven_instrument_ci.td`](eleven_instrument_ci.td) and
[`eleven_instrument_ci_clustered.td`](eleven_instrument_ci_clustered.td) extend
the scalar HC1/CR1 workflow through eleven excluded instruments. The 240-row
designs have one included control, K_aux=13 and residual DF=227. At 95%,
chi-square(11)=19.6751375726825; HC1/CR1 corrections are 1.05726872246696 and
1.09864010725915 (24 groups).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.1070615225938, 1.36180085509442] | [1.23563485161083, 1.29735877469493] |
| secondary | [1.1005376881432, 1.36072501094486] | empty |

The independent Base R 4.6.2 reference checks the degree-22 determinant at 23
Chebyshev nodes and compares `polyroot` endpoints plus six direct Wald probes
for each design/covariance. Rust checks endpoints within 3e-8, metadata,
corrections, rescaling, retained state and JSON/text. The solver boundary test
covers 22 simple real roots and twelve accepted components. Regenerate fixtures
and reference:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_eleven_ci_reference.R "$work" \
  > "$work/robust_ar_eleven_ci_reference.csv"
cmp examples/robust-ar/robust_ar_eleven_ci_multiple_data.csv \
  "$work/robust_ar_eleven_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_eleven_ci_secondary_data.csv \
  "$work/robust_ar_eleven_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_eleven_ci_reference.csv \
  "$work/robust_ar_eleven_ci_reference.csv"
```

## Twelve excluded instruments

[`twelve_instrument_ci.td`](twelve_instrument_ci.td) and
[`twelve_instrument_ci_clustered.td`](twelve_instrument_ci_clustered.td) extend
the scalar HC1/CR1 workflow through twelve excluded instruments. The 288-row
designs have one included control, K_aux=14 and residual DF=274. At 95%,
chi-square(12)=21.0260698174831; HC1/CR1 corrections are 1.05109489051095 and
1.09298635353856 (24 groups).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.03010254615802, 1.28953391130388] | [1.14531210503888, 1.21665138888151] |
| secondary | empty | empty |

The Base R 4.6.2 reference checks the degree-24 determinant at 25 Chebyshev
nodes, `polyroot` endpoints and six direct Wald probes for each design and
covariance. Rust checks endpoints within 3e-8, metadata, corrections, rescaling,
retained state, JSON/text and q=26 rejection. The solver boundary test covers 24
real roots and thirteen accepted components. Regenerate fixtures and reference:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_twelve_ci_reference.R "$work" \
  > "$work/robust_ar_twelve_ci_reference.csv"
cmp examples/robust-ar/robust_ar_twelve_ci_multiple_data.csv \
  "$work/robust_ar_twelve_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_twelve_ci_secondary_data.csv \
  "$work/robust_ar_twelve_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_twelve_ci_reference.csv \
  "$work/robust_ar_twelve_ci_reference.csv"
```

## Thirteen excluded instruments

[`thirteen_instrument_ci.td`](thirteen_instrument_ci.td) and
[`thirteen_instrument_ci_clustered.td`](thirteen_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through thirteen excluded instruments. The
312-row designs have one included control, K_aux=15 and residual DF=297. At 95%,
chi-square(13)=22.3620324948269; HC1/CR1 corrections are 1.05050505050505 and
1.09266578831796 (24 groups of thirteen observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.17583577145803, 1.25479744110509] | empty |
| secondary | [1.06929085556435, 1.35865752789142] | empty |

The independent Base R 4.6.2 reference checks degree-26 determinant coefficients
at 27 Chebyshev nodes, `polyroot` endpoints and six direct Wald probes per
design/covariance. Rust checks endpoints within 3e-8, corrections, metadata,
retained state, rescaling, JSON/text and q=26 rejection. The solver boundary
test covers all 26 simple real roots and fourteen accepted components. Regenerate
fixtures and reference:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_thirteen_ci_reference.R "$work" \
  > "$work/robust_ar_thirteen_ci_reference.csv"
cmp examples/robust-ar/robust_ar_thirteen_ci_multiple_data.csv \
  "$work/robust_ar_thirteen_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_thirteen_ci_secondary_data.csv \
  "$work/robust_ar_thirteen_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_thirteen_ci_reference.csv \
  "$work/robust_ar_thirteen_ci_reference.csv"
```

## Fourteen-instrument reference

[`fourteen_instrument_ci.td`](fourteen_instrument_ci.td) and
[`fourteen_instrument_ci_clustered.td`](fourteen_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through fourteen excluded instruments. The
336-row designs have one included control, K_aux=16 and residual DF=320. At
95%, chi-square(14)=23.6847913048406; HC1/CR1 corrections are 1.05 and
1.09239130434783 (24 groups of fourteen observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.0483570279782, 1.27564768652857] | [1.09853101002636, 1.26311629893277] |
| secondary | [1.12815797073209, 1.31220370829782] | empty |

The independent Base R 4.6.2 reference checks degree-28 determinant
coefficients at 29 Chebyshev nodes, `polyroot` endpoints and six direct Wald
probes per design/covariance. Rust checks endpoints within 3e-8, metadata,
corrections, rescaling, retained state, JSON/text and q=26 rejection. The solver
boundary test covers all 28 simple real roots and fifteen accepted components.
Regenerate the fixtures and reference with:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_fourteen_ci_reference.R "$work" \
  > "$work/robust_ar_fourteen_ci_reference.csv"
cmp examples/robust-ar/robust_ar_fourteen_ci_multiple_data.csv \
  "$work/robust_ar_fourteen_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_fourteen_ci_secondary_data.csv \
  "$work/robust_ar_fourteen_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_fourteen_ci_reference.csv \
  "$work/robust_ar_fourteen_ci_reference.csv"
```

## Fifteen-instrument reference

[`fifteen_instrument_ci.td`](fifteen_instrument_ci.td) and
[`fifteen_instrument_ci_clustered.td`](fifteen_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through fifteen excluded instruments. The
360-row designs have one included control, K_aux=17 and residual DF=343. At
95%, chi-square(15)=24.9957901397286; HC1/CR1 corrections are
1.04956268221574 and 1.09215363163899 (24 groups of fifteen observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.09021173848078, 1.27421949335487] | [1.18150148333289, 1.27347361322705] |
| secondary | [1.10032473852914, 1.28538623900457] | [1.1515371520644, 1.2281531524211] |

The independent Base R 4.6.2 reference checks degree-30 determinant
coefficients at 31 Chebyshev nodes, `polyroot` endpoints and six direct Wald
probes per design/covariance. Rust checks endpoints within 3e-8, metadata,
corrections, rescaling, retained state, JSON/text and q=26 rejection. The solver
boundary test covers all 30 simple real roots and sixteen accepted components.
Regenerate the fixtures and reference with:

```sh
work=$(mktemp -d)
Rscript crates/tabdat-stats/tests/fixtures/robust_ar_fifteen_ci_reference.R "$work" \
  > "$work/robust_ar_fifteen_ci_reference.csv"
cmp examples/robust-ar/robust_ar_fifteen_ci_multiple_data.csv \
  "$work/robust_ar_fifteen_ci_multiple_data.csv"
cmp examples/robust-ar/robust_ar_fifteen_ci_secondary_data.csv \
  "$work/robust_ar_fifteen_ci_secondary_data.csv"
cmp crates/tabdat-stats/tests/fixtures/robust_ar_fifteen_ci_reference.csv \
  "$work/robust_ar_fifteen_ci_reference.csv"
```

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.


## Sixteen-instrument reference

[sixteen_instrument_ci.td](sixteen_instrument_ci.td) and
[sixteen_instrument_ci_clustered.td](sixteen_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through sixteen excluded instruments. The
384-row designs have one included control, K_aux=18 and residual DF=366. At
95%, chi-square(16)=26.2962276048642; HC1/CR1 corrections are
1.04918032786885 and 1.09194583036351 (24 groups of sixteen observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.11266606306348, 1.25891703334138] | [1.19071994538493, 1.2294493675657] |
| secondary | [1.10152242485367, 1.29356316438751] | [1.16084602287508, 1.24209372746074] |

The independent Base R 4.6.2 reference checks degree-32 determinant
coefficients at 33 Chebyshev nodes, polyroot endpoints and six direct Wald
probes per design/covariance. Rust checks endpoints within 3e-8, metadata,
corrections, rescaling, retained state, JSON/text and q=26 rejection. The solver
boundary test covers all 32 simple real roots and seventeen accepted components.
Regenerate the fixtures and reference with the following indented commands:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_sixteen_ci_reference.R "$work" > "$work/robust_ar_sixteen_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_sixteen_ci_multiple_data.csv "$work/robust_ar_sixteen_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_sixteen_ci_secondary_data.csv "$work/robust_ar_sixteen_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_sixteen_ci_reference.csv "$work/robust_ar_sixteen_ci_reference.csv"

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

## Seventeen-instrument reference

[seventeen_instrument_ci.td](seventeen_instrument_ci.td) and
[seventeen_instrument_ci_clustered.td](seventeen_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through seventeen excluded instruments. The
408-row designs have one included control, K_aux=19 and residual DF=389. At
95%, chi-square(17)=27.5871116382753; HC1/CR1 corrections are
1.04884318766067 and 1.09176260198949 (24 groups of seventeen observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.11927005953282, 1.24911390109925] | Empty set |
| secondary | [1.13863792577277, 1.28154941634978] | Empty set |

The independent Base R 4.6.2 reference checks degree-34 determinant
coefficients at 35 Chebyshev nodes, polyroot endpoints and six direct Wald
probes per design/covariance. Rust checks HC1 endpoints within 3e-8, verifies
the empty CR1 sets and checks metadata, corrections, rescaling, retained state,
JSON/text and q=26 rejection. The solver boundary test covers all 34 simple real
roots and eighteen accepted components.
Regenerate the fixtures and reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_seventeen_ci_reference.R "$work" > "$work/robust_ar_seventeen_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_seventeen_ci_multiple_data.csv "$work/robust_ar_seventeen_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_seventeen_ci_secondary_data.csv "$work/robust_ar_seventeen_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_seventeen_ci_reference.csv "$work/robust_ar_seventeen_ci_reference.csv"

## Eighteen-instrument reference

[eighteen_instrument_ci.td](eighteen_instrument_ci.td) and
[eighteen_instrument_ci_clustered.td](eighteen_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through eighteen excluded instruments. The
432-row designs have one included control, K_aux=20 and residual DF=412. At
95%, chi-square(18)=28.8692994303926; HC1/CR1 corrections are
1.04854368932039 and 1.09159983115238 (24 groups of eighteen observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.14897795120096, 1.28417758359007] | Empty set |
| secondary | [1.06781387965329, 1.24512393946379] | Empty set |

The independent Base R 4.6.2 reference checks degree-36 determinant
coefficients at 37 Chebyshev nodes, polyroot endpoints and six direct Wald
probes per design/covariance. Rust checks HC1 endpoints within 3e-8, verifies
the empty CR1 sets and checks metadata, corrections, rescaling, retained state,
JSON/text and q=26 rejection. The solver boundary test covers all 36 simple real
roots and nineteen accepted components. Regenerate the fixtures and reference
from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_eighteen_ci_reference.R "$work" > "$work/robust_ar_eighteen_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_eighteen_ci_multiple_data.csv "$work/robust_ar_eighteen_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_eighteen_ci_secondary_data.csv "$work/robust_ar_eighteen_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_eighteen_ci_reference.csv "$work/robust_ar_eighteen_ci_reference.csv"

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

## Nineteen-instrument reference

[nineteen_instrument_ci.td](nineteen_instrument_ci.td) and
[nineteen_instrument_ci_clustered.td](nineteen_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through nineteen excluded instruments. The
456-row designs have one included control, K_aux=21 and residual DF=435. At
95%, chi-square(19)=30.1435272056462; HC1/CR1 corrections are
1.04827586206897 and 1.09145427286357 (24 groups of nineteen observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.14449413799833, 1.24290275755195] | Empty set |
| secondary | [1.14004197948746, 1.31800191453891] | Empty set |

The independent Base R 4.6.2 reference constructs degree-38 determinant
coefficients from 39 Chebyshev nodes and checks them against direct determinants
at a second 39-node set. It brackets all observed direct-Wald crossings and
checks six additional probes per design/covariance. Rust matches HC1 endpoints
within 3e-8, verifies the empty CR1 sets, metadata, corrections, rescaling,
retained state and JSON/text output. The synthetic degree-38 boundary test
covers all 38 simple real roots and twenty accepted components within 5e-7;
the design-reference endpoint tolerance remains 3e-8. Regenerate fixtures and
reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_nineteen_ci_reference.R "$work" > "$work/robust_ar_nineteen_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_nineteen_ci_multiple_data.csv "$work/robust_ar_nineteen_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_nineteen_ci_secondary_data.csv "$work/robust_ar_nineteen_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_nineteen_ci_reference.csv "$work/robust_ar_nineteen_ci_reference.csv"

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

## Twenty-instrument reference

[`twenty_instrument_ci.td`](twenty_instrument_ci.td) and
[`twenty_instrument_ci_clustered.td`](twenty_instrument_ci_clustered.td) extend
the scalar HC1/CR1 workflow through twenty excluded instruments. The 480-row
designs have one included control, K_aux=22 and residual DF=458. At 95%,
chi-square(20)=31.4104328442309; HC1/CR1 corrections are 1.04803493449782 and
1.0913233339662 (24 groups of twenty observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.1545701526622, 1.28896396017128] | Empty set |
| secondary | [1.1353034144466, 1.26327828312882] | Empty set |

The independent Base R 4.6.2 reference constructs degree-40 determinant
coefficients from 41 Chebyshev nodes and checks them against direct determinants
at a second 41-node set. It brackets all observed direct-Wald crossings and
checks six additional probes per design/covariance. Rust matches HC1 endpoints
within 3e-8, verifies the empty CR1 sets, metadata, corrections, rescaling,
retained state and JSON/text output. The synthetic degree-40 boundary test
covers all 40 simple real roots and twenty-one accepted components within 5e-7;
the design-reference endpoint tolerance remains 3e-8. Regenerate fixtures and
reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_twenty_ci_reference.R "$work" > "$work/robust_ar_twenty_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_twenty_ci_multiple_data.csv "$work/robust_ar_twenty_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_twenty_ci_secondary_data.csv "$work/robust_ar_twenty_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_twenty_ci_reference.csv "$work/robust_ar_twenty_ci_reference.csv"

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

## Twenty-one-instrument reference

[`twenty_one_instrument_ci.td`](twenty_one_instrument_ci.td) and
[`twenty_one_instrument_ci_clustered.td`](twenty_one_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through twenty-one excluded instruments. The
504-row designs have one included control, K_aux=23 and residual DF=481. At 95%,
chi-square(21)=32.6705733409173; HC1/CR1 corrections are 1.04781704781705 and
1.09120491729187 (24 groups of twenty-one observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.16079113588054, 1.20960546902958] | Empty set |
| secondary | [1.16603488492654, 1.22736462081383] | Empty set |

The independent Base R 4.6.2 reference constructs degree-42 determinant
coefficients from 43 Chebyshev nodes and checks them against direct determinants
at a second 43-node set. It brackets observed direct-Wald crossings and checks
six additional probes per design/covariance. Rust matches HC1 endpoints within
3e-8, verifies the empty CR1 sets, metadata, corrections, rescaling, retained
state and JSON/text output. The synthetic degree-42 boundary test covers all 42
simple real roots and twenty-two accepted components within 1e-6; the
design-reference endpoint tolerance remains 3e-8. The scalar solver uses a
power-of-two enclosing radius so rescaling preserves the stored coefficients
without additional significand rounding. Python Decimal bisection of the
rounded degree-42 input locates the root near `-17/32` at
`-0.5312499705195911`. The regression test checks this reference within
`1e-7` alongside the existing all-endpoint comparison. Regenerate fixtures
and reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_twenty_one_ci_reference.R "$work" > "$work/robust_ar_twenty_one_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_twenty_one_ci_multiple_data.csv "$work/robust_ar_twenty_one_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_twenty_one_ci_secondary_data.csv "$work/robust_ar_twenty_one_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_twenty_one_ci_reference.csv "$work/robust_ar_twenty_one_ci_reference.csv"

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

## Twenty-two-instrument reference

[`twenty_two_instrument_ci.td`](twenty_two_instrument_ci.td) and
[`twenty_two_instrument_ci_clustered.td`](twenty_two_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow through twenty-two excluded instruments. The
528-row designs have one included control, K_aux=24 and residual DF=504. At 95%,
chi-square(22)=33.9244384714438; HC1/CR1 corrections are 1.04761904761905 and
1.09109730848861 (24 groups of twenty-two observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.17908288107397, 1.21622470286726] | Empty set |
| secondary | [1.19565086102171, 1.24103468248184] | Empty set |

The independent Base R 4.6.2 reference constructs degree-44 determinant
coefficients from 45 Chebyshev nodes and checks them against direct determinants
at a second 45-node set. It brackets observed direct-Wald crossings and checks
six additional probes per design/covariance. Rust matches HC1 endpoints within
3e-8, verifies the empty CR1 sets, metadata, corrections, rescaling, retained
state and JSON/text output. The synthetic degree-44 boundary test covers all 44
simple real roots and twenty-three accepted components within 5e-6; the
design-reference endpoint tolerance remains 3e-8. Regenerate fixtures and
reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_twenty_two_ci_reference.R "$work" > "$work/robust_ar_twenty_two_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_twenty_two_ci_multiple_data.csv "$work/robust_ar_twenty_two_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_twenty_two_ci_secondary_data.csv "$work/robust_ar_twenty_two_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_twenty_two_ci_reference.csv "$work/robust_ar_twenty_two_ci_reference.csv"

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

## Twenty-three-instrument reference

[`twenty_three_instrument_ci.td`](twenty_three_instrument_ci.td) and
[`twenty_three_instrument_ci_clustered.td`](twenty_three_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow to twenty-three excluded instruments. The
552-row designs have one included control, K_aux=25 and residual DF=527. At 95%,
chi-square(23)=35.1724616269081; HC1/CR1 corrections are 1.04743833017078 and
1.05703025627124 (92 groups of six observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.13685904241181, 1.25522047412454] | [1.15459896530081, 1.23993447983523] |
| secondary | [1.16403784267163, 1.27164132871261] | [1.15656769309532, 1.25872084449875] |

The independent Base R 4.6.2 reference constructs degree-46 determinant
coefficients from 47 Chebyshev nodes and checks them against direct determinants
at a second 47-node set. It brackets observed direct-Wald crossings and checks
six additional probes per design/covariance. Rust matches all bounded HC1/CR1
endpoints within 3e-8 and verifies metadata, corrections,
rescaling, retained state and JSON/text output. A synthetic degree-46 polynomial
with 46 simple roots is rejected as numerically ambiguous; the test preserves
that fail-closed behavior. The algebraic boundary allows up to 24 components
when its roots are numerically resolvable. The applied HC1 reference endpoints
match within 3e-8. Regenerate fixtures and reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_twenty_three_ci_reference.R "$work" > "$work/robust_ar_twenty_three_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_twenty_three_ci_multiple_data.csv "$work/robust_ar_twenty_three_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_twenty_three_ci_secondary_data.csv "$work/robust_ar_twenty_three_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_twenty_three_ci_reference.csv "$work/robust_ar_twenty_three_ci_reference.csv"

## Twenty-four-instrument reference

[`twenty_four_instrument_ci.td`](twenty_four_instrument_ci.td) and
[`twenty_four_instrument_ci_clustered.td`](twenty_four_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow to twenty-four excluded instruments. The
576-row designs have one included control, K_aux=26 and residual DF=550. At 95%,
chi-square(24)=36.4150285018073; HC1/CR1 corrections are 1.04727272727273 and
1.05645933014354 (96 groups of six observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.15534322417397, 1.22127762729015] | Empty set |
| secondary | [1.16487608457626, 1.23983220039085] | [1.20319568498801, 1.21333602188021] |

The independent Base R 4.6.2 reference constructs degree-48 determinant
coefficients from 49 Chebyshev nodes and checks them against direct determinants
at a second 49-node set. It checks clustered score covariance at near-real
determinant-root candidates, brackets observed direct-Wald crossings and checks
six additional probes per design/covariance. Rust matches all finite endpoint
pairs within 3e-8 and verifies metadata, corrections, rescaling, retained state
and JSON/text output. A synthetic degree-48 polynomial with 48 simple roots is
rejected as numerically ambiguous; the test preserves that fail-closed behavior.
The algebraic boundary allows up to 25 components when its roots are numerically
resolvable. Regenerate fixtures and reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_twenty_four_ci_reference.R "$work" > "$work/robust_ar_twenty_four_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_twenty_four_ci_multiple_data.csv "$work/robust_ar_twenty_four_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_twenty_four_ci_secondary_data.csv "$work/robust_ar_twenty_four_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_twenty_four_ci_reference.csv "$work/robust_ar_twenty_four_ci_reference.csv"

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

## Twenty-five-instrument reference

[`twenty_five_instrument_ci.td`](twenty_five_instrument_ci.td) and
[`twenty_five_instrument_ci_clustered.td`](twenty_five_instrument_ci_clustered.td)
extend the scalar HC1/CR1 workflow to twenty-five excluded instruments. The
600-row designs have one included control, K_aux=27 and residual DF=573. At 95%,
chi-square(25)=37.6524841334828; HC1/CR1 corrections are 1.04712041884817 and
1.05593456378797 (100 groups of six observations).

| Design | HC1 | CR1 |
| --- | --- | --- |
| multiple | [1.15926598977004, 1.25827034424879] | [1.17235942984971, 1.25073689114165] |
| secondary | [1.16543623360942, 1.24696207939887] | [1.18223895358456, 1.22121891426662] |

The independent Base R 4.6.2 reference constructs degree-50 determinant
coefficients from 51 Chebyshev nodes and checks them against direct determinants
at a second 51-node set. It checks clustered score covariance at near-real
determinant-root candidates, brackets observed direct-Wald crossings and checks
six additional probes per design/covariance. Rust matches all finite endpoint
pairs within 3e-8 and verifies metadata, corrections, rescaling, retained state
and JSON/text output. A synthetic degree-50 polynomial with 50 simple roots is
rejected as numerically ambiguous; the test preserves that fail-closed behavior.
The algebraic boundary allows up to 26 components when its roots are numerically
resolvable. Regenerate fixtures and reference from the repository root:

    work=$(mktemp -d)
    Rscript crates/tabdat-stats/tests/fixtures/robust_ar_twenty_five_ci_reference.R "$work" > "$work/robust_ar_twenty_five_ci_reference.csv"
    cmp examples/robust-ar/robust_ar_twenty_five_ci_multiple_data.csv "$work/robust_ar_twenty_five_ci_multiple_data.csv"
    cmp examples/robust-ar/robust_ar_twenty_five_ci_secondary_data.csv "$work/robust_ar_twenty_five_ci_secondary_data.csv"
    cmp crates/tabdat-stats/tests/fixtures/robust_ar_twenty_five_ci_reference.csv "$work/robust_ar_twenty_five_ci_reference.csv"

For determinant matrices above 12 rows, the solver scales each row by a
power of two and evaluates the resulting integer determinant by Bareiss
elimination at consecutive integer points. Exact finite differences
recover the polynomial coefficients before conversion to float64. The
existing root, conditioning and direct-Wald checks then apply.
For the 600-row `multiple` HC1 script with `tabdat-stats` at optimization
level 3, the previous subset calculation took 92.13 s of CPU time and
8.13 GB peak resident memory. The integer calculation took 3.44 s of CPU
time and 81.2 MB peak resident memory on the same local workload.

Twenty-six or more excluded instruments, robust projection outside the bounded
two-endogenous/two-instrument slice, larger endogenous systems, HAC/survey
covariance and few-cluster inference remain unsupported.

# How uncertain are the predicted fishing choices?

For the first person, the combined model estimates a **33.90%** probability
of choosing a charter boat. A pointwise 90% confidence interval runs from
**29.94% to 38.10%**. Charging one dollar more for that option lowers
the fitted probability to 33.34%, holding all other inputs fixed.

The [script](probability_limits.td) adds uncertainty to the current-person
probabilities in the [three Table 15.2 designs](README.md) from
[MMA §15.2, pp. 491–495](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.do).
These intervals extend the example. The original table reports fitted
coefficients.

## Run the comparison

From the repository root, use a new directory for the authors' data and
the three exports. The converter reads 16 fields per person across physical
lines. The model fits and predictions run in TabDat.

```sh
set -eu
root=$PWD
lab="$root/examples/mma15p1mnl"
bin="$root/target/release/tabdat-explore-rs"
cargo build --locked --release -p tabdat-explore-rs
work=$(mktemp -d)
(
  cd "$work"
  curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/Nldata.asc
  printf '%s  Nldata.asc\n' \
    1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22 | shasum -a 256 -c -
  awk -f "$root/examples/mma14p1binary/nldata_to_csv.awk" Nldata.asc > Nldata.csv
  "$bin" --json -f "$lab/probability_limits.td" > results.jsonl
  head -n 5 charter_limits.csv
)
printf 'Results in %s\n' "$work"
```

Use `--text` in a separate fresh directory for the terminal tables. Both
modes produce the same CSV bytes. To request just one outcome after `mlogit`,
use its numeric code. After `clogit` the current row selects the alternative.

```text
mlogit mode ydiv1000, baseoutcome(1)
predict charter, pr outcome(4) interval level(90)
predict charter_se, pr se outcome(4)
predict pier_log_ratio, xb outcome(2) interval
predict pier_index_se, stdp outcome(2)
```

## Follow one decision across the files

1. `person_limits.csv` has 1,182 rows. It reports four probabilities with
   SEs and 90% limits, plus four indices relative to beach with SEs and
   default 95% limits. The base index and its uncertainty are zero. Beach
   probability depends on all three nonbase coefficient blocks.
2. `choice_limits.csv` has 4,728 rows keyed by person and option. Beach,
   pier, private boat and charter have codes 1 through 4. `encoded` uses
   three alternative constants and three income interactions. It recovers
   the income-only MNL after reordering coefficients. `attributes` uses
   price and catch alone. `combined` uses all eight columns. The first
   person's charter estimates show how the conditioning variables matter.

   | Model | Probability | SE | Pointwise 90% interval |
   | --- | ---: | ---: | ---: |
   | Income only | 0.34385 | 0.02235 | [0.30807, 0.38150] |
   | Price and catch | 0.22775 | 0.00711 | [0.21627, 0.23965] |
   | Combined | 0.33900 | 0.02483 | [0.29943, 0.38095] |

3. `charter_limits.csv` scores the same people after increasing only
   charter price by one dollar. Mean charter probability falls from
   0.382403 to 0.377097. Beach, pier and private boat gain 0.06445,
   0.09124 and 0.37490 percentage points respectively. These modeled
   shifts sum to zero across the four alternatives, up to rounding.
   Each interval applies to a single probability. Subtracting its endpoints
   from another interval ignores dependence through the common fit. This
   exercise supplies a point comparison and makes no causal claim.

## How uncertainty is calculated

All four fits use the joint model-based inverse Fisher covariance without
a finite-sample multiplier. The independent units are the 1,182 decisions.
Every choice set is complete. The prediction design is held fixed.

For alternative j let η be the vector of utilities and let w be the
softmax over all competing alternatives with wⱼ set to zero. Form

```text
aⱼ = ηⱼ − log Σ(h≠j) exp(ηₕ)
gⱼ = ∇ηⱼ − Σ(h≠j) wₕ ∇ηₕ
sⱼ = sqrt(gⱼ′ V gⱼ)
```

The probability SE is pⱼ(1−pⱼ)sⱼ. Transform the normal limits aⱼ ± z sⱼ
through the logistic function to keep them on the probability scale.
Compute the log odds directly from utilities, including in tails where
pⱼ rounds to one. The `mlogit` index uses the selected category's linear
contrast against the fitted base. `xb se outcome(code)` and
`stdp outcome(code)` are equivalent. Probability and index limits are
pointwise and reflect parameter uncertainty. They provide neither a
simultaneous region nor a prediction set for an individual choice.

Current predictors determine the predictions even when the current
outcome is absent. With a missing predictor, `mlogit` blanks that row and
`clogit` blanks its entire choice set. Duplicate keys, incomplete sets,
incompatible columns or an existing target or endpoint abort prediction
without publishing any partial columns. A duplicate person ID stops this
script on line 2. A pre-existing `person_limits.csv` stops it before
either long export. Use fresh output paths.

## Independent check

After the JSON run above, run the following in the same shell. The optional
[checker](check_limits.py) uses standard-library Python and
[an R reference](reference_limits.R) tested with R 4.6.2 and survival 3.8.12.

```sh
python3 "$lab/check_limits.py" "$work"
```

R's [exact conditional likelihood](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/clogit.html)
fits each specification in long form. One event per set gives the same
likelihood as the corresponding categorical model. The checker reorders
the income-only covariance for MNL. R differentiates probabilities by
complex steps of 10⁻²⁰, then applies the delta method to log odds.

The audit checks the original hash, all 18,912 raw values, individual
identities, design and retained row order. Of 113,650 numerical checks,
166 cover fitted coefficients, covariance entries and likelihoods,
113,472 cover predictions, SEs and endpoints, and 12 cover the last four
summary rows. Absolute errors divided by max(1, |reference|) must be at
most 10⁻⁹. Positive probability quantities also require relative error at
most 10⁻⁹ so tiny tails cannot pass as zeros. These bounds allow for solver
and serialization differences. Observed maxima were 7.16 × 10⁻¹⁴ scaled
and 1.65 × 10⁻¹³ relative. The [small-sample tests](../../crates/tabdat-stats/tests/choice_prediction.rs)
also check closed-form shares, shifts, changes of base, singular covariance
and extreme scales independently of the original data.

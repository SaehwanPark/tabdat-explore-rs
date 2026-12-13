# Two-way interactions in linear and binary models

Use `regress y ib(West).region##c.x` to fit a separate line for each region.
The coefficient on `x` is the West slope. The East slope is
`lincom x + region_East__interaction__x`. For logit and probit this combination
describes the linear index. Use `estat margins` for probability derivatives.

Run [analysis.td](analysis.td) from this directory after building at the root.

```sh
../../target/debug/tabdat-explore-rs --text -f analysis.td
../../target/debug/tabdat-explore-rs --json -f analysis.td
```

## Design and interpretation

- `##` adds missing main effects in left-to-right order, then products. A
  previously declared reference carries through a later `i.region` operand.
  `i.group##i.period` crosses all nonreference indicators in left-major order.
  `c.x##c.z` adds both slopes and their product.
- A single `#` adds only products. For factors, first specify both main
  effects, as in `x ib(West).region i.region#c.x`. Factor interactions need
  an intercept. Reversed duplicates, contradictory coding, three-way syntax
  and rank-deficient designs (including empty cells) fail.
- `predict` reconstructs indicators and products from the current inputs.
  Unseen or missing levels give NULL. Binary effects always use the fitted
  rows. The derivative of the index with respect to x includes each slope
  adjustment times its indicator. Changing a factor level or setting a
  numeric input to 0 and 1 rebuilds every affected product before computing
  probabilities and their gradients.
- On these synthetic rows the robust logit average derivative for x is
  0.09840 (SE 0.03885). The retained-row average probability difference
  for East versus West is 0.08483 (SE 0.07484). This contrast holds the
  remaining inputs fixed and has no causal interpretation.

When one numeric source is used both as a factor and as a continuous input,
prediction still uses both encodings. Binary margins that would change or
differentiate that source fail because the two encodings cannot vary independently.

## Reproduction and scope

[reference.R](reference.R) uses base R 4.6.2 on the existing
[240-row synthetic data](../binary-factor-design/binary_factor_data.csv).
Run `Rscript reference.R` here to regenerate [reference.csv](reference.csv).
IDs 5, 12 and 18 lack region, x and y respectively. The same 237 rows enter
all fits. ID 18 has a current prediction. The script checks classical OLS
with 225 residual degrees of freedom, row-sandwich logit with 237/236
correction and 24-cluster probit with 24/23 correction. Binary inference is
asymptotic normal conditional on the retained inputs.

R constructs the matrix from a formula, fits lm/glm, polishes the binary
scores, and uses inverse observed information for the sandwich. Counterfactual
matrices come from the formula. Central differences with step 1e-5 give
the delta gradients. Each reference row has model and quantity followed by
12 entries. Rows contain coefficients, covariance rows, six effects followed
by their SEs, or current index, probability, probability SE and two link-scale
95% endpoints (unused entries padded with zeros). The effect order is x and
treated derivatives, the treated 0-to-1 change, East and North versus West,
and period 1 versus 0.

The [runtime test](../../crates/tabdat-runtime/tests/factor_interaction_contract.rs)
checks exact retained indices and names, all coefficients, SEs and covariance
entries, predictions on 12 selected rows plus both missing-input rows, all
six effects and intervals, edits and failed fits. The 2e-8 absolute tolerance
follows the existing binary factor tests and allows for link evaluation,
Newton stopping and finite-difference error on these unit-scale quantities.
The [CLI test](../../tests/cli_json_binary_factor_contract.rs) replays both
output modes and checks stored design metadata. This is synthetic method
evidence. No textbook illustration is counted as complete here.

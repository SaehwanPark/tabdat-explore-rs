# Conditional failure odds for tied re-employment times

What changes if a two-week interval is the time unit of the model?
There are 294 full-time exits in the first interval alone. Given that
count, `stcox ..., exactp` estimates how the covariates distinguish
the 294 who left from everyone else at risk. This is an extension of the
[Table 17.8 Cox design](cox.md). The author used Breslow.

## Fit the model

Use the [prepared source CSV](README.md#reproduce-the-original-analysis).
The [script](exactp.td) keeps all 3,343 spells and 1,073 full-time exits.
The 102 records with no status flag remain censored for this cause.
The 40 slope columns include unemployment insurance (UI) receipt, both
rates and their interactions with receipt. There is no intercept.

```sh
cargo build --locked --release --manifest-path "$repo/Cargo.toml"
ex="$repo/examples/mma17p4duration"
"$repo/target/release/tabdat-explore-rs" --json -f "$ex/exactp.td" > exactp.json
python3 -B "$ex/exactp_reference.py" duration.csv exactp-reference
python3 -B "$ex/check_strata.py" duration.csv exactp.json exactp.csv exactp-reference exactp
```

Run in a fresh directory. Only the independent reference requires NumPy
and SciPy. For a smaller interactive example use the following commands.

```text
use duration.csv
stset spell, fail(censor1=1)
stcox reprate ui age, exactp hr
estat phtest, detail
predict h, cumhaz
predict m, martingale
```

## Read the full design

For two people at risk at the same time, compare the probability that
the first fails and the second stays with the probability of the reverse,
holding the remaining failures fixed. Their ratio is exp((X₁−X₂)β).
The `hr` option displays this **conditional odds ratio** for a one-unit
change. When UI changes, both interactions change with it.

At replacement rate 0.5 and disregard rate 0.1,
`lincom ui + 0.5 * rr_ui + 0.1 * dr_ui, hr` gives **0.377785** with a
model-based 95% interval of **0.323146 to 0.441661**. The joint test
`test rr_ui dr_ui` gives χ²(2) = 3.382071, p = 0.184329.
The [continuous-time approximations](efron.md) give hazard ratios
0.412256 (Breslow) and 0.393623 (Efron). The estimands differ. None of
these associations identifies the causal effect of insurance.

All four score tests give evidence of changing slopes. Use caution when
interpreting a single constant odds ratio across the entire spell.

| Time function | Global χ²(40) | Upper-tail probability |
| --- | ---: | ---: |
| Analysis time | 140.968556 | 3.558e-13 |
| Log time | 204.147122 | 6.959e-24 |
| Midrank of all exits | 192.789474 | 6.954e-22 |
| Pooled KM failure probability before the event | 185.042227 | 1.550e-20 |

## Likelihood and prediction

For each stratum and failure time let Y be the number with
`entry < t <= exit` and d the number failing. Include same-time censors.
Assign each subset of d rows weight exp(sum of their linear predictors).
The conditional likelihood contribution is the observed subset's weight
divided by the sum over all such subsets. A fully depleted risk set
contributes log probability zero. A single failure gives the ordinary
Cox contribution. This [exact partial method](https://www.stata.com/manuals/ststcox.pdf#page=11)
assumes discrete failure times. Integrating over the possible order of
continuous failures grouped into intervals (`exactm`) remains outside scope.

The zero-slope contribution is −log choose(Y,d). The first binomial
coefficient here has 431 digits. The Rust recursion combines the log
weights of including or excluding each new row. It tracks the conditional
mean and covariance of the selected covariate sum. The score is the
observed sum minus that mean. Covariance of the sum gives observed
information. Newton estimation on centered and scaled covariates gives
log likelihood −3739.170448 versus −4026.679876 under zero slopes.
Inference uses inverse information with no finite-sample multiplier,
normal coefficient tests and asymptotic chi-square joint tests. Exact
refers to the tied likelihood. The tests remain asymptotic. Robust and
clustered covariance are unavailable for this method.

For the time interaction β + γg(t), multiply each score by g and each
information block by g and g² for the cross and interaction blocks.
Project out the common slopes before testing γ. The underlying conditional
likelihood does not determine an absolute baseline. The
[Peto–Breslow prediction convention](https://www.stata.com/manuals/ststcoxpostestimation.pdf#page=31)
uses d divided by the sum of relative risks at the fitted slopes.
`martingale` subtracts integrated Breslow exposure from the event. It
cannot supply the conditional likelihood score. `kp` separately solves
the product-limit equation. These net survival curves describe one cause.

## Independent checks

The [reference](exactp_reference.py) uses a Fourier calculation with
NumPy 2.5.5 and SciPy 1.18.1. For risk weights w, choose a positive λ so
the probabilities p = λw/(1+λw) sum to d. Extract coefficient d of the
product of (1−p+pz) on an odd grid longer than the degree Y. Multiply
by the product of (1+λw) and divide by λᵈ to recover the denominator.
Differentiate the polynomial with the tilt held fixed. Repeat the
calculation on a second grid of more than twice the size. Both grids
include every frequency, using conjugate symmetry.

The [checker](check_strata.py) verifies source order, sample membership,
predictor order, both log likelihoods, all 1,600 covariance entries,
normal inference, ratios, joint tests, 24 failure knots, 164 global
and individual time tests and six predictions per row. Across 29,221
numeric comparisons, the maximum absolute difference divided by
1 + |reference| was below 8.3e-14. The largest relative tail difference
was below 1.1e-12. The shared gate allows 1e-8 scaled and 1e-7 relative
tail error for separate optimizers, matrix inversion and tail routines.

Two further checks run on synthetic data from the repository root.

```sh
Rscript examples/mma17p4duration/exactp_control.R
(cd crates/tabdat-stats/tests/fixtures/cox_intervals/exactp && Rscript generate.R)
cargo test --locked --test cli_cox_exactp_contract
cargo test --locked -p tabdat-stats --test cox_intervals exactp
```

On the [400-row control](../../tests/fixtures/duration_exponential/input.csv),
[R survival 3.8-12](https://stat.ethz.ch/R-manual/R-devel/library/survival/html/coxph.html)
with `ties="exact"` agrees with the Fourier fit within 2.3e-12 on slopes,
2.4e-13 on the covariance and 2.3e-13 on the log likelihoods. The
[72-interval check](../../crates/tabdat-stats/tests/fixtures/cox_intervals/exactp/generate.R)
combines R fitting with exhaustive enumeration at 18 stratum-specific
knots. This checks strict entry, changing strata, full depletion,
conditional score tests and both prediction curves. Both controls
allow 1e-9 for independent Newton stopping and product-limit root solving.

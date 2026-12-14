# Table 22.2 base-instrument clustered two-step GMM

The bounded executable workflow reproduces §22.3's base-instrument column on
4,256 person-years/532 people, using the
existing complete-panel source preparation, five differenced endogenous
regressors, nine lagged-level instruments and no intercept. The author program
`mma22p1pangmm.do` specifies 2SLS pilot residuals u₁ and uncentered cluster sums
`S₁ = Σᵢ (Zᵢ′u₁ᵢ)(Zᵢ′u₁ᵢ)′`. With `A=Z′X`, `b=Z′y`, estimate
`β₂=(A′S₁⁻¹A)⁻¹A′S₁⁻¹b`. It then recomputes `S₂` from β₂ residuals and reports
`(A′S₂⁻¹A)⁻¹` and `u₂′Z S₂⁻¹ Z′u₂`. These are **not** the finite-sample
fixed-weight sandwich and objective used by standard two-step GMM. Do not call
them those quantities or silently replace the author's conventions.

This Table 22.2 specification uses `ivregress gmm` with person clusters,
no intercept and no included exogenous variables. The command supports up
to 10,000 retained rows, 8 regressors and 72 instruments. See the
[linear IV guide](../mma04linear/gmm.md) for row scores, constants and controls.
Both panel scripts report the standard fixed-weight two-step sandwich and
objective alongside the author's updated approximations, with
normal and chi-square asymptotics as applicable and no finite-sample correction.
Reject unsupported combinations, singular or unidentified designs and too few
clusters; no pseudoinverse, weights, GMM iterations, clustered finite-sample
correction. The separately validated [stacked workflow](stacked_gmm.md) uses
72 instruments. The pilot and updated fits reject
maximum absolute residual at or below 128 machine epsilons times the larger
maximum absolute response or fitted value, rather than treating floating-point
noise from an exact fit as an invertible moment covariance. GMM fits retain a
distinct owned state: 2SLS-only post-estimation is rejected rather than reusing
the wrong covariance or sample convention.

Acceptance: (1) source design, coefficients, both full covariance matrices,
both objective statistics and all predictions against independent R and selected
author-log facts at documented justified tolerances; (2) small synthetic
independent-reference case including just-identified behavior; (3) singular
instrument/cluster moment and unsupported-option failures with explicit state
and output invariants; (4) executable text and JSON script workflow. Historical
Stata float precision, weak instruments, asymptotic assumptions and the lack of
causal or entire-table guarantees remain explicit. Do not merge a kernel-only
milestone as this workflow.

## Independent reference and source audit

R 4.6.1 [`gmm_reference.R`](gmm_reference.R) uses the independently generated
base design from `reference.R`, scales X and Z columns, obtains the pilot by QR,
and calculates both covariances and objectives by direct solves. On the pinned
original data it yields wage β=0.5467960797, fixed-weight SE=0.3297578764,
author-updated SE=0.3276239308, fixed-weight J=5.3264914492 and updated
J=5.4503865499 (four overidentifying degrees of freedom). The author log
reports β=0.54679602, updated SE=0.32762396 and updated J=5.4503878; the
small differences are not evidence for digit-level historical parity. The
standard and author-updated quantities are materially distinct, not alternative
labels for the same finite-sample computation. The checked-in source audit and
reproduction commands are documented in the [example README](README.md).

## Fixed-weight inference

After both [base](README.md#base-instrument-clustered-two-step-gmm)
and [year-stacked](stacked_gmm.md) scripts, keep their CSVs, `reference`
and `stacked-reference` in the same directory. Set `q` to this example
directory and `exe` to the absolute executable path.

```sh
"$exe" --json -f "$q/gmm_inference.td" > profiles.jsonl
Rscript "$q/gmm_inference.R"
python3 "$q/check_gmm_inference.py"
```

The [script](gmm_inference.td) saves `base` and `stacked` and compares them
with `estimates table base stacked`. Both columns retain the 532 group IDs,
their respective instrument lists and the fixed-weight covariance. The
checker matches all saved terms and tests to the original fits.
The script estimates both equations and tests
`dlnwg = 0.1` and `dkids = 0` jointly. It also combines a 0.1 change
in log wages and one additional child, holding other regressors fixed.
The estimates describe a structural change in log hours under the model.
They require valid instruments, strong identification and independent
people. The test and confidence limits are conventional large-sample results.

| Instruments | Linear combination | SE | Wald χ²(2) | Fixed J | J df |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 9 | 0.009775 | 0.027674 | 2.937475 | 5.326491 | 4 |
| 72 | 0.016182 | 0.014586 | 4.228520 | 67.549157 | 67 |

[Base R 4.6.2](gmm_inference.R) uses singular vectors of the pilot
score array to whiten the moments and a second SVD to solve for the
coefficients and their influence on the moment sums. The
[checker](check_gmm_inference.py) verifies all IDs, years, cluster
assignments, indices, SEs, pointwise 95% limits, contrasts, joint tests
and the retained fixed-weight J. Across 34,068 numerical comparisons
the largest error divided by 1 + |reference| was 2.1 × 10⁻¹². The
threshold is 10⁻⁹. JSON and terminal exports agreed byte for byte.

For 72 instruments, applying the Wald quadratic to the older R
cross-product reference gives 4.2285199562. A separate 48-digit solve
of the exported design with mpmath 1.4.1 gave 4.228519949932.
The direct score SVD gave 4.228519949936 and native QR gave
4.228519949926. The score cross-product has condition number about
6.6 × 10⁷. The SVD check avoids compounding that loss of precision
in the new Wald statistic. Both original Table 22.2 coefficient,
covariance and objective checks remain in place.

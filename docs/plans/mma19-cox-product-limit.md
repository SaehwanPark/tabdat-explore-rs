# Recreate Figure 19.1 with Cox product-limit survivors

Add optional `stcox ..., kp` and `predict target, kpsurvival`. Retain
Kalbfleisch–Prentice baseline steps on the original Cox sample and evaluate
right-continuous current-row predictions at an explicitly chosen profile.
Maintain unweighted entry-zero Breslow coefficient fits and preserve the
existing cumulative hazard and `survival` prediction behavior.

Evaluate the tied-event equation with finite log-scale arithmetic. Handle a
terminal set where everyone still at risk fails, different covariate scores,
missing current inputs and held endpoint behavior. Independently check the
new estimator on same-time failures and censors, baseline-only reduction to
Kaplan–Meier, and the three Chapter 19 curves against R survival and direct
one-dimensional roots. Publish a zero-covariate three-series SVG and its
underlying table, with audited step vertices and no-clobber behavior.

[Stata baseline formulas](https://www.stata.com/manuals/ststcoxpostestimation.pdf)

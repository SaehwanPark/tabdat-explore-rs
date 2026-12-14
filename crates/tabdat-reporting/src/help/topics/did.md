# did

`did y [controls], treat(var) post(var) [robust | cluster(id)]`

Fit a bounded difference-in-differences regression on a declared panel.
Use a binary treatment **group** constant within unit and a common binary
post indicator that changes once from 0 to 1 over ordered integer periods.
A 0/1 time key can also serve as post. Use distinct variables otherwise.

```
panel person year
did earnings, treat(treated) post(post) cluster(person)
estat did
lincom did_interaction
test did_interaction = 0
predict component, xb
```

The model absorbs a separate intercept for each unit and each period.
`did_interaction` is the coefficient on treatment group times post.
Time-varying controls must remain identifiable after both sets of effects.
`estat did` reports the fitted contrast and the four cell counts and
means from the fit sample. Raw mean changes can give a different contrast
with controls or uneven participation across periods. `xb` uses only current
controls and the interaction, excluding absorbed effects.

Rows with missing or nonfinite inputs are excluded jointly. Observed group
and timing flags are validated before exclusion. Each retained unit must
have both pre and post data. Both arms must appear at every retained date.
Up to 100,000 candidate rows, 32 controls, 64 slopes including time indicators
and 20,000,000 row-by-squared-slope work units are supported.

Let N be retained rows, G units and p controls plus the interaction and
all nonreference time effects. Classical and row `robust` HC1 inference
use Student t with N−G−p degrees of freedom. Row HC1 does not allow
arbitrary within-person dependence. `cluster(id)` uses the declared unit,
G/(G−1) times (N−1)/(N−p), and G−1 degrees of freedom. It requires many
independent units. Cluster at the treatment assignment level when needed.
Only unit clusters are available here.

A causal reading needs parallel untreated trends, no anticipation and a
credible comparison group. Two dates alone cannot establish these.
Staggered adoption, separate adoption cohorts and repeated cross-sections
are unsupported. See `examples/mma25p1treatment/did.md`.

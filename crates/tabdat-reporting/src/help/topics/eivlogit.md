# eivlogit

`eivlogit y w, uniform01 ratio(r) [robust]`

Use this correction when a single continuous predictor is measured
with known Gaussian error. It assumes a latent X uniform on [0,1],
an observed W = X + U with independent normal U of mean zero and
variance r/12, and a binary 0/1 response with conditional log odds
a + bX. Supply the variance ratio r. It is fixed throughout estimation.

- Use r = 0 for an error-free predictor in [0,1]. Otherwise the
  accepted range is 0.000001 to 100. A proxy may be outside [0,1]
  by at most 12 measurement SDs.
- Fit the integrated response probability given W on 3 to 20,000
  complete finite rows. Include an intercept. The slope `latent(w)`
  refers to the unobserved X. Unknown measurement variance, extra
  covariates, weights and clusters are unsupported.
- Use inverse observed information or `robust` row scores with
  N/(N−1) scaling and asymptotic normal inference. Neither option
  checks whether the assumed measurement law describes your data.
- `predict p, pr` averages over X given the current W. `predict s, pr se`
  gives a delta-method standard error. `predict q, pr interval level(90)`
  adds `q`, `q_lower` and `q_upper` via a pointwise logit-Wald interval.
  Missing or nonfinite W gives NULL. The outcome can be absent. A latent
  `xb` cannot be recovered from W.
- Separation, an unresolved integral, weak numerical identification,
  an infinite-slope limit as good as the fit or failure to find an
  interior solution stops the fit. A failed fit clears active estimation.

```text
eivlogit event w1, uniform01 ratio(1) robust
predict probability, pr interval
predict uncertainty, pr se
```

See `help logit`, `help predict` and `examples/mma26p1melogit/correction.md`.

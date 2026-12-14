# bayesplot

`bayesplot trace|density|autocorrelation, saving(path.svg) noopen`

Use a fresh local SVG path after `bayes: regress`, `bayes: logit` or `bayes: sureg`.
Each panel shows one parameter in model order on the original scale
with posterior mean, SD, R-hat and effective sample sizes. An included
intercept comes first within each equation. A single Gaussian regression
also shows residual SD. A system shows two variances and a covariance. The
artifact uses the retained chains even if the active columns change.

```text
bayes, seed(42): regress wage educ exper
bayesplot trace, saving("trace.svg") noopen
bayesplot density, saving("density.svg") noopen
bayesplot autocorrelation, saving("acf.svg") noopen
```

- `trace` gives each chain a line in zero-based retained draw order.
  Look for drift, long flat stretches and persistent chain differences.
  At most 250,000 points across all parameters and chains. A system
  with 50000 draws has seven parameters. Use density and autocorrelation
  for that run or a shorter run for a trace.
- `density` pools the chains in each panel. Bin area gives posterior mass.
  Equal-width bins include their left edge. The last bin includes the
  sample maximum. Bin count is half the pooled size rounded down and
  clamped to 5 through 30.
- `autocorrelation` shows within-chain lags 0 through the smaller of 30
  and draws minus one. A lag is measured in retained draws. Subtract the
  chain mean and divide lagged products by the common sum of squares.
  A constant chain displays 1 at zero and 0 elsewhere with a warning.
  This convention cannot diagnose convergence.

`saving()` and `noopen` are required. A local hard-link-capable filesystem
is needed for atomic publication. Existing files are never replaced.
Parameter labels and the outcome must be valid XML text of 1 to 80
characters. SVG metadata contains plotted values, including all retained
samples on a trace plot. Review artifacts before sharing. The command
leaves data and estimation state intact on success and failure.

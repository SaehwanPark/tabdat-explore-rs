# sktest

Use `sktest varlist [if expr] [, noadjust]` to check marginal normality.
Each variable uses its own finite observations among rows passing the
filter. Inspect the separate sample counts.

```
regress lnmed age income
predict e, residuals
sktest lnmed e
sktest e if income > 0, noadjust
```

The skewness and kurtosis columns are two-sided normal-reference
probabilities. The joint test combines their transformed statistics and
uses the Royston adjustment by default. `noadjust` uses the sum of the
squared transformed statistics directly. Both use a chi-squared reference
with two degrees of freedom. JSON preserves the original moments, signed
statistics, raw sum of squares and log joint probability.

For each of 1 to 64 distinct numeric variables supply 8 to 100,000 finite,
nonconstant values. A failed column fails the command without changing
data or estimates. Small samples and very low kurtosis need caution.
These are approximate univariate checks. Regression residuals share fitted
parameters, so the probabilities on residuals are diagnostic. Inspect
the distribution and use `hettest` separately for constant variance.

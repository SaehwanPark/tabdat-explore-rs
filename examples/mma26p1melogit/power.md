# Attenuation in a power model

The six column headings of MMA Table 26.2 on p. 920 and the ten ratios
listed below it are different. The text also describes changing the
variance of the true predictor, though its displayed distribution has fixed
variance. The [companion index](https://cameron.econ.ucdavis.edu/mmabook/mmaprograms.html)
links a [logit experiment](README.md) for p. 919. It supplies no program
for this second experiment. The [authors' corrections](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
leave the ratios unresolved.

[Run both grids](power.td) to see how the measured slope changes, with
paired Monte Carlo standard errors (MCSEs). The seed, response measurement
variance and varying-signal design below are explicit choices. The original
simulation and its six printed slopes remain unreproduced.

## Run

Start at the repository root. No statistical package or data download
is required to generate the analysis.

```sh
set -eu
cargo build --release --locked -p tabdat-explore-rs
p="$PWD/examples/mma26p1melogit"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
cp "$p/power_design.csv" .
"$bin" --json -f "$p/power.td" > results.jsonl
cat power_heading.csv power_text.csv
```

Open `power_heading.svg` for the six printed comparisons. At a
noise-to-signal variance ratio of 0.25 the simulated slope averages
**0.31889** with MCSE 0.00142. The printed value is 0.217.
Setting response measurement error to zero gives 0.31945.
The largest absolute gap is 0.10189, at this ratio. None of the six
means matches the printing to three decimals.

Open `power_text.svg` for the difference between varying and fixed signal
variance at each of the ten ratios in the paragraph. The upper and lower
lines show two paired MCSEs in either direction. At ratio one the designs
coincide exactly. The other nine differences are within 1.07 paired MCSEs
of zero on this run. The result describes a finite simulation with common
draws. The lines do not provide simultaneous inference.

## Designs and interpretation

The [default configuration](power_design.csv) uses 100 replications of
1,000 observations with seed 10101. Each row takes four consecutive
uniform values from the [Park–Miller recurrence](../mma12p3draws/halton.md).
The first is `U`. Standard normal quantiles of the other three supply
`Z_u`, `Z_x`, `Z_y`. Every scenario uses the same row keys and shocks.

- Generate `X* = 100 + U` and `Y* = 4 (X*)^0.4 (10 + 0.01 Z_u)`.
  This interprets 0.0001 as the variance of the multiplicative shock.
- The fixed design uses `X = X* + sqrt(r/12) Z_x` for the six headings,
  the ten text ratios and a zero-error predictor. Each ratio `r` is in
  levels, relative to `Var(X*) = 1/12`.
- For the ten text ratios also use `X* = 100.5 + (U − 0.5)/sqrt(r)` and
  `X = X* + Z_x/sqrt(12)`. This preserves the mean and varies only
  the latent width while holding measurement variance fixed.
- Use `Y = Y* + s Z_y` with `s = 0.25`, approximately the conditional
  standard deviation of `Y*` at the predictor mean. Repeat with `s = 0`.
  The zero case removes only the additive response error.
- Regress `ln(Y)` on a constant and `ln(X)` by unweighted OLS. Positive
  observations are required throughout. The logarithms are centered by
  fixed scales before grouped fitting and the intercept is restored.
  Compare each slope with the same response regressed on `ln(X*)`.
  The paired change measures the contribution of predictor error for
  that response. The level-regression factor `0.4/(1+r)` is a reference
  curve. It has no exact attenuation interpretation for the log model.

`power_shocks.csv` contains the row keys and four random inputs.
`power_fits.csv` has 5,400 measured fits and their paired latent slopes.
`power_summary.csv` has 54 rows. The MCSE of a mean divides the sample
standard deviation across replications by the square root of their count.
Compute paired differences **before** taking that standard deviation.

The last regression uses the first replication, `r = 0.25` and `s = 0.25`.
`power_example.csv` includes fitted log responses and classical pointwise
95% mean intervals using the measured design, residual DF 998 and a t
reference. They illustrate ordinary homoskedastic regression output.
They omit measurement-error correction and simulation uncertainty.

## Check the calculations

Use a new directory to rerun with `--text` or an alternative design.
Supply one integer seed from 1 to 2,147,483,646, 10–1,000 observations
and 2–100 replications. The analysis fails before publishing any files
for inadmissible samples. Some seeds give a nonpositive measured predictor
at ratio 5,000. The script refuses the entire run so all comparisons
retain common membership. Existing files stop execution at that export.
Earlier successful exports remain.

Continue from the JSON run for optional independent validation with
R 4.6.2, `jsonlite` 2.0.0 and `xml2` 1.5.2.

```sh
Rscript "$p/power_reference.R" "$work"
```

[The independent replay](power_reference.R) advances the generator one
state at a time. TabDat jumps by modular exponentiation. R verifies all
row identities, regenerates the shocks with `qnorm`, fits both models
by QR, and checks 430,234 numbers including covariance, t tests, fitted
intervals and 48 rendered vertices. Maximum absolute error for measured
coefficients was 3.66e-13. The paired and latent calculations differed
by at most 4.58e-12. The 2e-11 measured and 2e-10 latent limits allow
for summation order and the very small spread in `ln(X*)` at high ratios.
Model statistics allow 2e-9 including a relative check on tail areas.
Text and JSON gave byte-identical tables and plots.

[Offline tests](../../tests/mma26_power_measurement.rs) include a
10-row stress case with seed 1 and two replications. At ratio 5,000 the
uncentered latent designs have condition numbers above 500,000. R uses
`log1p` after shifting the log origin to reduce cancellation. A separate
75-digit calculation on rational uniforms with inverse normal quantiles
and centered cross-products gives a paired MCSE of 9.759577049272392
for `s = 0.25`. Seed 1207672015 instead makes the third state 1 and
forces the nonpositive-predictor failure.

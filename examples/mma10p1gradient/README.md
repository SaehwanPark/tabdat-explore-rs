# Chapter 10 scoring iterations

Section 10.2.4 illustrates scoring for an intercept-only exponential mean.
Table 10.1 uses an outcome mean of 2 and starts at a log mean of 0.
The TabDat script runs the same six evaluation rounds.

## Run

Copy [scoring_input.csv](scoring_input.csv) into a fresh output directory.
From there run the script by its absolute path.

```sh
tabdat-explore-rs --text -f /path/to/examples/mma10p1gradient/scoring.td
```

`rounds.csv` reports the log mean, gradient, scoring weight and objective
for each round. `diagnostics.csv` reports the analytic optimum, final
estimate, signed estimate error, gradient and objective gap.

At log mean `b`, the fitted mean is `m = exp(b)`. Given outcome mean
`ybar`, the gradient is `(ybar - m) * m` and the inverse expected
curvature is `exp(-2*b)`. Their product is the step to the next round.
The reported criterion is `ybar*m - m^2/2`, following the companion
program's choice of additive constant. The maximizer is `log(ybar)`,
and the difference in objective values is computed as
`(ybar - m)^2/2` to retain precision close to the optimum.

After six rounds the default estimate is `0.6931471805600254`, within
`8.02e-14` of the analytic optimum. The final gradient is
`-3.206324095117709e-13`. The script uses a fixed round count so a more
distant start can retain a nonzero gap at the last round.

The input must contain one finite positive outcome mean and one finite
initial estimate. All rounds must produce finite quantities, with positive
fitted means and weights. Invalid input or unrepresentable arithmetic stops
before either report is published. Occupied output files retain their bytes.

## Verify

Place the author `.do` and `.txt` files in the same directory, then run
the audit from the repository root.

```sh
python3 examples/mma10p1gradient/verify_scoring.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-audit
```

The audit checks all 24 numerical trace fields against 80-digit reference
arithmetic, with maximum absolute difference `4.57e-16`. It checks
the historical displays at their printed precision, the remaining
gradient and objective gap, an exact stationary start and a distant start.
Text and JSON outputs match byte for byte. Invalid inputs and an occupied
report exercise the refusal paths.

[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma10p1gradient.do) ·
[Historical log](https://cameron.econ.ucdavis.edu/mmabook/mma10p1gradient.txt)

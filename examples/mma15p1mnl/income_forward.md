# Fishing choice probabilities after an income perturbation

`income_forward.td` replays the finite-difference block and the beach/pier
refit in §15.2, p. 494, on the original 1,182 fishing decisions.
See the [author program](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.do)
and [Stata 8 execution log](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.txt).

The script fits multinomial logit with beach as the base and income in
thousands. It stores input income, scaled income and shifted income as
binary32, using a step of 0.0001 in scaled units. It scores the same fitted
model before and after the step. Each forward difference is 10,000 times
the difference between the two probabilities after binary32 rounding,
then rounded to binary32 as in the author program. The four category
summaries use sample standard deviations. [The main workflow](README.md)
also reports analytic average derivatives and derivatives at mean income.

The final model repeats the author log's beach/pier comparison on the 312
people who chose one of those modes, retaining the shifted income and using
pier as the base. Its beach-versus-pier slope is 0.11347569. This comparison
is descriptive. It supplies neither a covariance for the difference between
full and reduced models nor a formal IIA test.

## Run and check

```sh
(
set -eu
cargo build --locked --bin tabdat-explore-rs
repo="$PWD"
work="$(mktemp -d)"
printf 'Work directory: %s\n' "$work"
cd "$work"
curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/Nldata.asc
curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.txt
printf '%s  Nldata.asc\n' \
  1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22 | shasum -a 256 -c -
awk -f "$repo/examples/mma14p1binary/nldata_to_csv.awk" Nldata.asc > Nldata.csv.tmp
mv Nldata.csv.tmp Nldata.csv
Rscript "$repo/examples/mma15p1mnl/reference_income_forward.R" Nldata.asc "$PWD"
"$repo/target/debug/tabdat-explore-rs" --json \
  -c "run \"$repo/examples/mma15p1mnl/income_forward.td\"" > income_forward.jsonl
python3 "$repo/examples/mma15p1mnl/check_income_forward.py" "$PWD"
)
```

The independent R check verifies all 4,728 binary32 differences exactly, the
9,456 probabilities within 2.00e-15 and the 20 grouped summary quantities
within 4.51e-17. A separate binary GLM checks the reduced fit. Both reduced
coefficients agree with the printed log. The reduced intercept standard
error differs from the displayed Stata value by 1.07e-7.

The pier summary has two unresolved historical differences. Native and R
give a mean of −0.02077845 and a standard deviation of 0.00460429. The author
log prints −0.0207849 and 0.0046004. The other 18 forward-summary cells agree at
the printed precision. The historical differences do not change the tight
independent R tolerances.

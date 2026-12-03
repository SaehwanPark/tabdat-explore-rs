# Proportional-odds score test on Australian doctor visits

The original [Cameron–Trivedi count-data extract](https://cameron.econ.ucdavis.edu/racd/racddata.html)
contains 5,190 Australian Health Survey observations. This workflow applies the
12-predictor design of the [SAS ordered-logit example](https://support.sas.com/documentation/cdl/en/statug/65328/HTML/default/statug_logistic_examples23.htm).
It groups two-week visits as 0 (4,141 rows), 1 (782), and 2 or more (267).
The first 12 original fields, including the stored age squared, are the
predictors. All rows are complete and retain their original order.

`estat proportionalodds` tests the null that each predictor's slope is equal
across cutpoints. It evaluates the score and full cut-specific expected
information at the fitted ordered logit. With three categories and 12
predictors, there are 12 slope-equality restrictions. Under the independent,
unweighted model, the asymptotic reference is chi-square with 12 degrees of
freedom. The calculation conditions on the retained design. The selected
survey extract oversamples young and old respondents.

## Run and check

```sh
(
set -eu
cargo build --locked --bin tabdat-explore-rs
repo="$PWD"
work="$(mktemp -d)"
example="$repo/examples/ordered-logit/doctor-visits"
printf 'Work directory: %s\n' "$work"
cd "$work"
curl -fsSLO https://cameron.econ.ucdavis.edu/racd/racd3.asc
printf '%s  racd3.asc\n' \
  345fa4de49f26737691f04364d1bb149b7f9b4f0988a7f692410bf9daa0ec553 | shasum -a 256 -c -
Rscript "$example/reference.R" racd3.asc "$PWD"
"$repo/target/debug/tabdat-explore-rs" --json \
  -c "run \"$example/score.td\"" > score.jsonl
python3 "$example/check.py" "$PWD"
)
```

R uses MASS `polr` and refines the restricted point with Fisher scoring.
The reference computes the full score and expected information using direct
CDF differences and block cross-products. Native score chi-square is
25.5966111236, p = 0.0122354463. The R score differs by 4.12e-10 and the
maximum difference across all 15,570 category probabilities is 1.16e-11.
The independent check also compares exact ordered source values and the
restricted-model log likelihood and likelihood-ratio statistic.

The restricted-model LR rounds to the published 734.2971. The SAS guide
reports 27.4256 for its separate parallel-lines diagnostic. Evaluating the
observed information at the converged R fit gives 27.4265436108. The TabDat
test uses expected information, as recorded in its output.

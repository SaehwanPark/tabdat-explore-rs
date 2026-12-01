# Chapter 21 whole-person exchangeable Gaussian GEE bootstrap

The [P4-EXCH-BOOT source block](gls_inventory.md) requests 500 person-level
draws from the 5,320 MOM person-years. The working Gaussian identity-link
mean is `lnhr ~ 1 + lnwg`, with 532 people and ten years per person in the
original input. The author's log reports 72 usable replications per
coefficient and a wage-slope bootstrap SE of 0.059895. The historical stream,
duplicate-person handling and reason for that shortfall remain unresolved.
[Author output](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.txt)

```text
xtgee lnhr lnwg, family(gaussian) link(identity) corr(exchangeable) id(id)
bootstrap lnhr lnwg, model(gaussian_exchangeable_gee) cluster(id) reps(500) seed(10001)
predict fitted, xb
```

The command samples G whole selected entities with replacement from the
first-seen order of jointly finite outcome, predictor and group rows. It
keeps every selected row in a sampled group. Repeated draws receive distinct
copy identifiers. Unequal group sizes and singletons are admitted, and each
replicate's row count is recorded. The original and copied designs need
an intercept, full numerical rank, G greater than the parameter count and
within-group pairs. The source workflow checks unique person/year keys for
provenance. The exchangeable estimator uses the group variable directly.

Each point fit starts from pooled QR and iterates GLS with Pearson
`phi = RSS/N`. At each step rho is the sum of within-copy ordered residual
cross-products divided by phi times the ordered-pair count. The retained
analytic fit supplies separate working and group-sandwich inference. The
bootstrap computes empirical coefficient covariance with B−1 and type-7
percentile 95% intervals from the replicate points. Each copied sample
must satisfy the native numerical scale, rank and score guards. Failure
aborts the report at the offending draw. The command preserves the dataset,
fitted model and named reports.

| Parameter | Point estimate | Bootstrap mean | Bootstrap SE | Percentile 95% interval |
| --- | ---: | ---: | ---: | ---: |
| Intercept | 7.3454791449 | 7.3451409251 | 0.1376661353 | [7.0387454048, 7.5741900026] |
| Wage slope | 0.1195474024 | 0.1197169587 | 0.0516092355 | [0.0333251865, 0.2349552479] |

## Reproduce and verify

From the repository root, after `cargo build --locked`:

```sh
root="$PWD"
work=$(mktemp -d)
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/MOM.dat -o "$work/MOM.dat"
sh examples/mma21p1panel/prepare.sh "$work/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json \
  -f "$root/examples/mma21p1panel/exchangeable_gee_bootstrap.td" > output.jsonl)
python3 crates/tabdat-stats/tests/fixtures/bootstrap/draws.py \
  --draws 10001 532 500 "$work/draws.csv"
Rscript examples/mma21p1panel/ar1_gee_bootstrap_reference.R \
  "$work/MOM.dat" "$work/reference" "$work/draws.csv" --exchangeable
python3 examples/mma21p1panel/check_ar1_gee_bootstrap.py \
  "$work" "$work/reference" "$work/MOM.dat" --exchangeable
```

The reproduction checks all 266,000 ordered native-stream draws, the full
500-replicate outcomes against dense Base R and the original rows and
post-bootstrap predictions.

An unbalanced control uses the first 32 people from the same source. Keep
all years for IDs congruent to 1 modulo 4. For IDs congruent to 2, retain
1979–1986. For IDs congruent to 3, omit 1986 and 1988. For IDs divisible by 4,
omit 1988. Repeat the commands with the resulting 280 rows, substitute 32
for 532 in the draw generator, and pass `--synthetic --exchangeable` to
the checker. All 16,000 draw positions, 500 copied sample sizes, 2,000 refit
quantities, and 280 source and prediction rows agree with the independent
references.

The CLI accepts 2–500 replications, with
at most 40,000 rows in the largest possible copied sample and at most
50,000,000 units of copied rows × replications × parameter-count squared.

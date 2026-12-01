# Chapter 21 whole-person AR(1) GEE bootstrap

The [P4-AR1-BOOT analysis](gls_inventory.md) resamples the 532 people in
the original MOM panel. All 5,320 rows on the shared 1979–1988 grid are
used with the marginal mean `lnhr ~ 1 + lnwg`. The
[native AR(1) fit](native_ar1_gee.md) documents the point estimator and
preparation. The author's bootstrap uses seed 10001 and reports 500 wage
coefficient replications with SE 0.050393. It omits the explicit time option
from the preceding point fit. This adaptation specifies the time key and
the treatment of repeated draws. The historical draw stream and repeated-ID
handling remain unresolved. [Author output](https://cameron.econ.ucdavis.edu/mmabook/mma21p4pangls.txt)

```text
xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year)
bootstrap lnhr lnwg, model(gaussian_ar1_gee) cluster(id) time(year) reps(500) seed(10001)
predict fitted, xb
```

Each replicate draws the original number of entities with replacement from
the first-seen entity order using one continuous native xoshiro256++ stream.
Two draws of the same source person contribute two distinct ten-period copies.
Every copy keeps its source period grid and contributes its own residuals
and keyed adjacent pairs at each update. Each replicate independently refits
both coefficients, scale and rho, starting from its own pooled QR solution.
Analytic sandwich inference is separate from these coefficient refits.

The report uses B−1 coefficient covariance and type-7 percentile 95%
intervals. Assumptions include independent entities and a well-defined
marginal mean fit. The bootstrap accepts 2–500 replications and bounds
`rows * replications * (slopes + 1)^2` at 50,000,000. Each refit must
converge on the complete balanced sample under the native point-fit limits.
The command aborts on the first failed draw without omission or redraw.
The active data, fitted model and named reports are preserved throughout.

| Parameter | Point estimate | Bootstrap mean | Bootstrap SE | Percentile 95% interval |
| --- | ---: | ---: | ---: | ---: |
| Intercept | 7.4398927534 | 7.4358343120 | 0.1006933629 | [7.2074282059, 7.6171755211] |
| Wage slope | 0.0843776791 | 0.0859616820 | 0.0374331178 | [0.0175524143, 0.1699641086] |

## Reproduce and verify

From the repository root, after `cargo build --locked`:

```sh
root="$PWD"
work=$(mktemp -d)
curl -fsSL https://cameron.econ.ucdavis.edu/mmabook/MOM.dat -o "$work/MOM.dat"
sh examples/mma21p1panel/prepare.sh "$work/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$root/target/debug/tabdat-explore-rs" --json \
  -f "$root/examples/mma21p1panel/ar1_gee_bootstrap.td" > output.jsonl)
python3 crates/tabdat-stats/tests/fixtures/bootstrap/draws.py \
  --draws 10001 532 500 "$work/draws.csv"
Rscript examples/mma21p1panel/ar1_gee_bootstrap_reference.R \
  "$work/MOM.dat" "$work/reference" "$work/draws.csv"
python3 examples/mma21p1panel/check_ar1_gee_bootstrap.py \
  "$work" "$work/reference" "$work/MOM.dat"
```

An independent Python RNG implementation verifies all 266,000 draw indices.
Base R 4.6.2 independently expands each draw, solves the dense GLS score
iteration, and checks all 2,000 coefficient/scale/rho values, the full
coefficient covariance and intervals. The native/reference maximum per-draw
absolute difference is 1.09e−12. Check thresholds are 1e−10 absolute for
replicate quantities, summaries and predictions and 1e−11 for the original
moments and covariance entries. All 5,320 original rows and both prediction
columns are checked in source order. An interleaved negative-rho, 32-person
control checks another 500 refits and 16,000 indices using the first-seen
entity order. On that input, use `--synthetic` in the checker and specify 32
people when generating the reference draws.

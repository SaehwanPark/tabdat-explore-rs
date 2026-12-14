# Chapter 21 whole-person GEE bootstrap matrices

[Run the three listings](gee_bootstrap_matrices.td) from [MMA §21.5.5](gls_inventory.md).
The question is how much the fitted association between log hours and log
wages varies when we resample people. Work on one cohort of 532 people,
each observed from 1979 through 1988. This comparison needs a fresh session
and output directory. Download [`MOM.dat`](https://cameron.econ.ucdavis.edu/mmabook/MOM.dat)
and see the [source inventory](gls_inventory.md).
Keep the fourth author program and log alongside it for the independent check.

```sh
source_dir=/absolute/path/to/author-files
repo=$PWD
ex="$repo/examples/mma21p1panel"
work=$(mktemp -d)
cargo build --locked -p tabdat-explore-rs
sh "$ex/prepare.sh" "$source_dir/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/gee_bootstrap_matrices.td")
```

The [four-structure comparison](gee_p4.md) first checks the input and
exports `panel_gee_p4_predictions.csv` in source order. Then sort on person
and year. Each estimator starts at seed 10001 and takes 500 samples of 532
people with replacement. Each copy contributes all ten observations as a
separate person. The independent fit uses pooled OLS because it solves the
same identity-link estimating equations. Refit correlation and scale for
exchangeable and AR(1) working correlation on every draw. Specify `time(year)`
for AR(1), even though the author bootstrap line omits that key.

`coefdraws` saves the ordered refits in `ind_draws`, `exch_draws` and
`ar1_draws` without activating them or replacing the fitted model.
The workflow joins copies by replicate and coefficient index. Check the
resampling unit, ordered sample, stream and seed before pairing other runs.
`panel_gee_bootstrap_draws.csv` has one slope and intercept per fit. Read
`panel_gee_bootstrap_matrices.csv` or the final screen table in slope,
intercept order. Each column uses the sample standard deviation with
denominator 499. No additional sandwich adjustment applies to these SEs.

| Matrix | Native slope SE | Native intercept SE | Logged slope SE | Logged intercept SE | Logged usable B |
| --- | ---: | ---: | ---: | ---: | ---: |
| `indbootse` | 0.02881287 | 0.07819234 | 0.03178369 | 0.08618590 | 72 |
| `exchbootse` | 0.05160924 | 0.13766614 | 0.05989501 | 0.15855561 | 72 |
| `ar1bootse` | 0.03743312 | 0.10069336 | 0.05039303 | 0.13673201 | 500 |

Exchangeable working correlation gives the largest bootstrap wage SE in
both comparisons. Interpret these as sampling uncertainty across people.
The model-based and group-adjusted analytic uncertainties remain available
in the initial comparison. For ordered sample indices and moment estimates
on each GEE replicate, run with `--json` in a second fresh directory.
An invalid fit or destination stops its bootstrap before publishing that
table. Previously completed commands keep their effects.

## Original program and log

All six point estimates in the bootstrap blocks agree to printed precision.
In particular the logged independent bootstrap slope rounds to 0.0827435,
one last digit below the earlier working-fit display. None of the six logged
matrix SEs agree. The native stream is reproducible across these commands.
A common numeric seed provides no guarantee of agreement with the original
draws. The source comments out the unstructured bootstrap and tries to list
an undefined `unstrbootse`. The log ends in `r(111)`. The example prints
that limitation after the three matrices and finishes successfully.

## Independent checks

These commands use Python and Base R only for verification. Run after the
setup above. The check executes the native example twice in its own fresh
directories.

```sh
Rscript --vanilla "$ex/gee_p4_reference.R" "$source_dir/MOM.dat" "$work/points"
python3 "$repo/crates/tabdat-stats/tests/fixtures/bootstrap/draws.py" --draws 10001 532 500 "$work/indices.csv"
Rscript --vanilla "$ex/pooled_bootstrap_reference.R" "$source_dir/MOM.dat" "$work/ind"
Rscript --vanilla "$ex/ar1_gee_bootstrap_reference.R" "$source_dir/MOM.dat" "$work/exch" "$work/indices.csv" --exchangeable
Rscript --vanilla "$ex/ar1_gee_bootstrap_reference.R" "$source_dir/MOM.dat" "$work/ar1" "$work/indices.csv"
python3 "$ex/check_gee_bootstrap_matrices.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/points" "$work"
```

[The checker](check_gee_bootstrap_matrices.py) pins the raw data, program and
log. It rechecks the eight point reports and predictions. Base R uses QR for
the pooled model and independent dense working matrices for the other two.
Compare all 1,500 ordered fits, the 266,000 sampled person indices in
each GEE report, 1,000 pairs of correlation and scale estimates, full
covariances, means, biases, SEs and type-7 percentile intervals. The text and
JSON exports must be byte-identical. Indices, labels, counts and ordering
are exact. Allow absolute 1e−10 for iterative estimates and quantiles,
1e−11 for original GEE moments, covariance and OLS summaries, and 1e−13
for recomputing the SEs from native draws. This allows QR, iterative-solve
and summation roundoff. The largest refit difference was 1.22e−12.

## Why 72 is insufficient evidence

[An optional probe](gee_size_probe.py) tests a possible panel-length effect.
Stata's [release 9 changes](https://www.stata.com/stata9/dm.html) mention
an earlier default matrix size of 40 in the Intercooled edition. We do not
know the author's edition, effective limit, or whether that limit affected
this command. If repeated copies share one identifier, a maximum length of
40 would permit at most four copies of any person. Counting equally probable
assignments of 532 draws to 532 people gives probability 0.1363914740.
In 500 independent samples that implies an expected 68.20 successes with
standard deviation 7.67.

Use the [documented KISS32 recurrence](https://www.stata.com/manuals14/fn.pdf#page=81)
with seed 10001. Compare one block of 532 uniforms per draw with a second
block for hypothetical tie breaking. A [later resampling discussion](https://www.stata.com/statalist/archive/2013-10/msg00263.html)
motivates that comparison. Neither source establishes the historical
bootstrap implementation.

```sh
python3 "$ex/gee_size_probe.py" "$work/probe.csv"
Rscript --vanilla "$ex/gee_size_probe.R" "$source_dir/MOM.dat" "$work/probe.csv"
```

One block retains 65 draws and two blocks retain 72. On those 72, the
[binary32-input sensitivity calculation](gee_size_probe.R) gives independent
SEs 0.02495587 and 0.06824067. Exchangeable SEs are 0.04577115 and 0.12310777
with distinct copies, or 0.05467712 and 0.14534766 with merged IDs. Neither
calculation recovers the logged SEs. The hypothetical limit also leaves the
500 successful AR(1) draws unexplained. This probe changes no production
stream or sample rule.

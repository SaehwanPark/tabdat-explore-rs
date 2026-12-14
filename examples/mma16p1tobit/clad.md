# Which observations determine the censored median?

Cameron and Trivedi (2005), §16.9.3, p. 565, compare Gaussian Tobit
with censored least absolute deviations (CLAD). On the [original
simulation](figure.md), 70 of the 200 outcomes are censored at zero.
The latent slope is 1,000. A unit increase in log wage changes the
fitted latent median by the CLAD slope. The observed median stays flat
where the index remains below zero. Tobit models the conditional mean
under Gaussian errors and estimates σ jointly.

## Run the comparison

From the repository root, keep the generated files in a fresh directory.

```sh
repo=$PWD
ex="$repo/examples/mma16p1tobit"
work=$(mktemp -d)
cargo build --locked -p tabdat-explore-rs
cp "$ex/mma16_seed.csv" "$work/"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/clad.td")
```

The [script](clad.td) generates and sorts the data by `lnwage`, then
fits three models. Inspect `mma16_clad_predictions.csv` for both the
latent indices and the observed mean or medians. Keep `source_row` to
join back to the original observations.

| Method | Final fit rows | Intercept | Log wage slope | Slope SE | Full censored absolute loss |
| --- | ---: | ---: | ---: | ---: | ---: |
| Gaussian Tobit | 200 | −2,244.567 | 956.488 | 116.838 | — |
| `clad ycens lnwage, ll(0) seed(10101) reps(100)` | 162 | −1,750.989 | 791.124 | 127.329 | 93,255.445 |
| Same with `dropboundary` | 159 | −1,897.847 | 838.237 | 135.518 | 93,228.099 |

Both local fits start with linear median regression on all 200 rows.
Permanently exclude those with a fitted index below the limit, then
refit until the sample stabilizes. The default retains numerical ties.
The sensitivity run also excludes ties. The two sequences of fit sizes
are 200, 184, 173, 166, 164, 163, 162 and 200, 184, 172, 165, 162, 161,
159. Their final linear pseudo R² values are 0.137524 and 0.123804.
Each uses its own final sample and a constant median benchmark.

**Check the full objective before interpreting a slope.** Sum
`abs(ycens − max(0, intercept + slope × lnwage))` over all 200 rows.
A line through original rows 135 and 40 with slope 935.464 and intercept
−2,249.889 gives 93,050.367, less than either fitted loss. This concrete
counterexample rules out a global minimum for both local fits. The
program reports the competing line separately. All retained predictions
and bootstrap calculations use the requested trimming rule.

Each run independently starts the same IID pairs stream at 10101.
For every draw it samples 200 complete rows with replacement, then
repeats all the trimming. In 60 of 100 draws with `dropboundary`,
a previously removed row ends above the threshold under the final line.
This occurs in zero of 100 default draws and neither original fit.
The standard errors and three intervals describe resampling of the
specific local procedure. Ties, the choice of rule and only 100 draws
limit their use. Review [the full contract](../../docs/reference/command-results.md#local-lower-censored-median-regression)
before applying it to another sample.

## What the historical comparison establishes

The [source program](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.do)
sets the seed before generating the two blocks of uniforms. It does
not reset it at CLAD. The [log](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.txt)
reports 159 final rows and 0.12380382 pseudo R². Only the strict
sensitivity recovers these and both point estimates at printed
precision after binary32 storage. The slope 838.2366515 rounds directly
to 838.2367 and through binary32 to the logged 838.2366.

[Jolliffe, Krushelnytskyy and Semykina, STB-58, sg153, pp. 13–16](https://www.stata.com/products/stb/journals/stb58.pdf#page=16)
describe the iterative procedure. The archived [clad.ado](https://www.stata.com/stb/stb58/sg153/clad.ado)
removes fitted values strictly below the limit and starts resampling
from the full data. The exact installed revision, arithmetic near zero
and draw identities of the historical run are unknown. Agreement of
the sensitivity point estimate does not establish its historical rule.
All 16 printed bootstrap fields differ, including the source slope SE
of 165.7476. The native benchmark uses joint Gaussian observed
information and normal inference. The log labels Tobit statistics as t.

## Independent check

Use the three local [source files and digests](README.md) and the
working directory above. Python and R are development tools only.

```sh
source_dir=/absolute/path/to/author-files
Rscript --vanilla "$ex/reference_figure.R" "$work/figure"
python3 crates/tabdat-stats/tests/fixtures/bootstrap/draws.py --draws 10101 200 100 "$work/indices.csv"
Rscript --vanilla "$ex/reference_clad.R" "$work/figure/means.csv" "$work/indices.csv" "$work/reference"
python3 -B "$ex/check_clad.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/reference"
```

[Independent R](reference_clad.R) uses `survival` for the Gaussian
benchmark and `quantreg::rq.fit.br` for each active median fit. It
checks separation of all near-zero indices and coefficient ties before
classifying them. It enumerates 19,900 lines through pairs and verifies
the lower-loss diagnostic. The [checker](check_clad.py) compares all
1,200 printed data fields, the 36 benchmark quantities, 14 original
passes, final identities, 40,000 ordered draw positions, 200 refits,
both complete covariance matrices, bias and interval calculations,
1,200 predictions and byte-identical text/JSON exports. Counts,
membership and signs are checked directly. For independent QR, LP,
CDF and CSV rounding, numeric bounds are 2e−9 absolute or 1e−11
relative, with relative-only 1e−8 for nonzero benchmark p-values.
Maximum absolute refit coefficient difference was 5.69e−12.

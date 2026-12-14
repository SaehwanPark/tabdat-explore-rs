# What changes when the working correlation loses a period?

Run [pooled_pivot.td](pooled_pivot.td) for the hours and wages comparison in
[MMA §21.5.5](gls_inventory.md). The default unstructured fit and the
pooled sensitivity fit have very similar slopes. Their person-cluster
uncertainty differs materially. Read the score row count before interpreting
either result.

## Run

Place `MOM.dat` in a local directory. The optional log audit also needs
`mma21p4pangls.do` and `mma21p4pangls.txt` from the
[source inventory](gls_inventory.md). From the repository root run

```sh
source_dir=/absolute/path/to/author-files
repo=$PWD
work=$(mktemp -d)
ex="$repo/examples/mma21p1panel"
cargo build --locked -p tabdat-explore-rs
sh "$ex/prepare.sh" "$source_dir/MOM.dat" "$work/MOM.csv"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/pooled_pivot.td")
```

The script first runs the [four-correlation comparison](gee_comparison.md).
It then estimates

```text
xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year) moments(pooledpivot)
estimates store pivot_work, covariance(working)
estimates store pivot_raw, covariance(sandwich)
```

The final table keeps both methods and both covariance choices. The file
`panel_pooled_pivot_predictions.csv` adds the fitted mean and response
residual in source order. Predictions cover every person-year, including
periods with zero score weight.

| Quantity | Period-standardized default | Pooled positive pivots | Author output |
| --- | ---: | ---: | ---: |
| People × years | 532 × 10 | 532 × 10 | 532 × 10 |
| Rows with score weight | 5,320 | 4,788 | Unknown |
| Log-wage slope | 0.09109908 | 0.09100233 | 0.0910023 |
| Intercept | 7.41963678 | 7.42626196 | 7.426262 |
| Working slope SE | 0.01343027 | 0.01377117 | 0.0137712 |
| Unit-sandwich slope SE, multiplier 1 | 0.03938450 | 0.05008730 | — |
| Unit-sandwich slope SE, multiplier 532/531 on covariance | 0.03942156 | 0.05013444 | 0.0501344 |

With pooled moments the working interval for the wage slope excludes zero.
The raw unit-sandwich interval runs from −0.00717 to 0.18917, with p = 0.06924.
The estimated marginal association is sensitive to the covariance assumption.
These are descriptive population-averaged regressions. The separately
calculated G/(G−1) comparison uses the same coefficients. The [P4 script](gee_p4.md)
requests that correction directly with `sandwich(adjusted)`.

## Which observations matter?

The [default fit](unstructured_gee.md) normalizes each residual cross-product
by the two period-specific residual scales and uses RSS/(N−K) for inference.
The explicit pooled calculation uses the following balanced-panel convention,
motivated by the nonstationary and unstructured moments in the
[Stata xtgee methods section, p. 18](https://www.stata.com/manuals/xtxtgee.pdf#page=18).
Each off-diagonal candidate entry is the mean residual cross-product over
people divided by RSS/N. The diagonal is one. All 5,320 observations enter
these moments and the common scale.

On MOM the initial candidate's smallest eigenvalue is about −0.01959. An
ordinary Cholesky factorization of the full matrix fails. The optional
method selects a principal block by taking the largest remaining Schur
diagonal above 1e-12, with ties resolved by ascending time. Only that block
is factored and used to weight the estimating equation. The final block
omits 1983, so each person's score uses nine years. The software selects
the periods anew at every update. The reported working correlation is the
selected block. JSON also provides the full candidate, score times,
zero-weight times and iteration history. See the
[result contract](../../docs/reference/command-results.md#pooled-pivot-gaussian-gee).

Starting from pooled OLS, the largest absolute coefficient change divided
by one plus the absolute previous coefficient must be at most 1e-6 within
100 updates. Recomputed weights must retain the same periods and pass the
scaled score check. Fewer than two positive pivots, incomplete or duplicate
keys, failed rank or invalid inference stop the fit and preserve session
state. Both covariances condition on the selected block. Selection can
change abruptly, and ordinary asymptotic inference ignores this risk.

## Verification and limits

```sh
Rscript --vanilla "$ex/pooled_pivot_reference.R" "$source_dir/MOM.dat" "$work/ref"
python3 "$ex/check_pooled_pivot.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/ref"
```

The [dense R check](pooled_pivot_reference.R) independently recomputes
conditional variances by solving principal systems. It uses full ten-period
precision matrices with zero rows and columns for excluded periods.
The [auditor](check_pooled_pivot.py) checks the four preceding fits, every
candidate and selected entry, both covariance matrices, slope tests, normal
intervals, named samples and 11,280 additional prediction values. The
interleaved synthetic panel has 320 observations and 192 score rows. Its
zero-weight times are 1982, 1983, 1985 and 1986. Text and JSON runs export
identical files. Absolute tolerances of 1e-11 for moments and covariances,
1e-10 for predictions and 1e-9 for inference allow QR versus dense solve
and CSV rounding. Nonzero normal tail probabilities use 1e-8 relative
tolerance.

The working calculation and a separate G/(G−1) adjustment to the raw
sandwich recover all 30 detailed coefficient, interval, test and scale
fields in the two logged fits. Of eight printed update sizes, four agree
directly. Binary32 input reconciles both first updates. Both last updates
round to 4.229e−7 versus 4.230e−7 in the log. The pivot rule is a
reproducible explanation of the printed fit, with no confirmation of
the historical internal algorithm. The source comments out the
unstructured bootstrap and fails when listing its missing matrix.

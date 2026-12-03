# Hausman–McFadden tests on fishing-mode choices

`estat iia, exclude(code)` checks whether the coefficients for the remaining
choices are stable when one alternative is omitted. It fits the reduced
model using only retained estimation rows that chose a remaining alternative.
The full and reduced coefficients use the same base. If the full base is omitted,
the smallest remaining outcome code becomes the comparison base.

The test uses both fits' model-based covariance matrices. It evaluates the
coefficient difference against the reduced covariance minus the aligned full
covariance. The asymptotic chi-square degrees of freedom count every compared
coefficient, including any intercepts. The covariance difference must be
numerically positive definite. See [Hausman and McFadden](https://dspace.mit.edu/entities/publication/60104703-16a2-4a19-bb21-31e7eaaf1ac7).

## Original fishing data

The full fit uses 1,182 people, beach as the base and monthly income in
thousands. Independent R fits produce these comparisons.

| Omitted mode | Reduced sample | Base | Chi-square (4 df) | p-value |
| --- | ---: | --- | ---: | ---: |
| Beach | 1,048 | Pier | 0.695494 | 0.951883 |
| Pier | 1,004 | Beach | 4.614965 | 0.329132 |
| Private boat | 764 | Beach | Unavailable | |
| Charter boat | 730 | Beach | Unavailable | |

The private-boat and charter comparisons have indefinite covariance
differences. The two computable statistics differ from R by at most
4.09e−8. The comparator allows 1e−6 absolute error because forming the
covariance difference amplifies rounding in these nearly cancelling matrices.
Interpret each statistic for its specified omission under the model assumptions.

## Reproduce

Prepare the source in a fresh directory using the
[main fishing workflow](README.md#run-and-independently-audit), through the
creation of `Nldata.csv`. From that directory, with `repo` set to the
repository path, run:

```sh
Rscript "$repo/examples/mma15p1mnl/reference_iia.R" Nldata.csv R_iia.csv
python3 "$repo/examples/mma15p1mnl/check_iia.py" "$repo/target/debug/tabdat-explore-rs" "$PWD"
```

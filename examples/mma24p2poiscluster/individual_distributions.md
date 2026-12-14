# Household log measure and pharmacy visits

The [script](individual_distributions.td) covers I-DETAIL and the companion
frequency table in I-FREQ, §24.7 lines 75–79 of
[the individual program](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.do).
It uses each variable's own nonmissing observations before any model selection.

Of 27,766 source records, 27,765 report visits. **20,668 (74.44%) report zero**,
3,829 report one and 1,716 report two. There are 22 observed levels through 30.
The [histogram and density overlay](individual_histogram.md) include the gaps.
The precise DTA log measure has median 2.535, mean 2.603, sample SD 0.624,
skewness 0.493 and Pearson kurtosis 3.584. The authors renamed `lnhhinc` to
`LNHHEXP`. We keep their values without assigning units or settling the
income/expenditure interpretation. Row 27,734 stays in the source with all
measurements missing. These are unweighted empirical distributions. The [Table 24.5 comparison](visits.md)
accounts for every count difference by source position. [Table 24.3](../mma24p1olscluster/summary.md)
separates the log measure from missing individual medical expenditure.

## Output and definitions

Use the [prepared CSV](README.md) in a fresh directory. The script requires
1–40,000 rows, unique positive BIGINT keys, nonnegative BIGINT visit counts
and finite DOUBLE-convertible log values. Keys and counts may reach 2^53−1.
Missing visits or log values are allowed. Each variable needs at least one
observation. The summaries and four exports follow the preflight in order.
A failed export preserves earlier files and the existing target. On success,
`distribution_source` is active with key, log measure and visits in key order.

- `log_quantiles.csv` compares nine percentiles. For fraction p, type 2 uses
  one-based rank ceil(Np) and averages ranks Np and Np+1 at integer Np. Native
  `summarize lnhhexp, detail` uses type 7, interpolating at 1+(N−1)p. All nine
  coincide here, so this log cannot identify the historical algorithm uniquely.
  An independent seven-value control has Q1 of 0.25 versus 0.375. A four-value
  control exercises exact-jump averaging.
- `log_moments.csv` reports N, unit-weight total, mean, sample SD and variance
  (N−1), skewness m3/m2^(3/2) and kurtosis m4/m2², where mk is the mean kth
  power of deviations from the mean. Shape is missing for constant samples.
  Singleton SD and variance are also missing.
- `log_extremes.csv` gives up to four observations per tail, low to high and
  high to low respectively. Smaller source keys break ties in both tails.
- `visit_frequencies.csv` adds cumulative counts and percentages to native
  `tabulate pharvis`. Observed levels are ordered numerically. Percentages use
  exact counts before rounding, including zero visits in the denominator.

## Reproduce and verify

From the repository root with a local copy of the [source files](README.md)
and [companion log](https://cameron.econ.ucdavis.edu/mmabook/mma24p2poiscluster.txt)
in `$src`, run the following for precise DTA. R and Python are development tools.

```sh
cargo build --locked --bin tabdat-explore-rs
repo=$PWD
d="$repo/examples/mma24p2poiscluster"
work=$(mktemp -d)
Rscript "$d/dta_reference.R" "$src/vietnam_ex2.dta" "$work/vietnam_individual.csv" --precise
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --json -f "$d/individual_distributions.td" > result.jsonl)
Rscript "$d/individual_descriptives_reference.R" "$src/vietnam_ex2.dta" "$work/ref" --dta
Rscript "$d/individual_distributions_reference.R" "$work/ref"
python3 -B "$d/check_individual_distributions.py" "$work" "$work/ref" "$src/vietnam_ex2.dta" --dta "$src/mma24p2poiscluster.txt"
python3 -B "$d/test_check_individual_distributions.py"
```

For rounded ASCII, prepare a separate working directory with
`python3 "$d/prepare.py" "$src/vietnam_ex2.asc" "$work/vietnam_individual.csv"`.
Use the ASC source in both audits, omit `--dta` for R and use `--ascii` for
Python. Use `--text` in another fresh directory for human-readable output.

The [base R reference](individual_distributions_reference.R) and
[auditor](check_individual_distributions.py) check both source modes, individual
memberships, 186 CSV cells each, previews and native results. Counts, keys and
tail observations compare exactly. Other values allow 1e−10 absolute difference
for independent floating-point accumulation and interpolation. Both modes match
90 frequency cells in the pinned log. Precise DTA also matches 24 detail
cells, each within half a printed unit. Text and JSON exports agree byte for
byte. The [offline tests](../../tests/mma24_individual_distributions_workflow.rs)
cover distinct samples, ties, undefined values, malformed inputs and each file
collision. The audit test checks 84 synthetic reference cells and rejects eleven
corruptions of reports and exports.

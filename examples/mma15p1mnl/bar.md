# Fishing choices and the most likely mode

A four-way choice model can give positive probability to every mode and
still predict only two modes as most likely. Compare the decisions in
[MMA Table 15.1](data_summary.md) with the in-sample classifications of
the [income-only multinomial logit](limdep.md) from §15.2.2.

Run from the repository root. Use the authors' original `Nldata.asc`.
The [converter](../mma14p1binary/nldata_to_csv.awk) reads 16 fields
per angler and assigns a one-based source row in input order.

```sh
(
set -eu
cargo build --locked --release --bin tabdat-explore-rs
root="$PWD"
work=$(mktemp -d)
echo "$work"
cd "$work"
curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/Nldata.asc
printf '%s  Nldata.asc\n' \
  1fb6f7d5abaf790d4df2c6a13a499ca42c0db4f950d941ba92565c30b4ab6c22 | shasum -a 256 -c -
awk -f "$root/examples/mma14p1binary/nldata_to_csv.awk" Nldata.asc > Nldata.csv.tmp
mv Nldata.csv.tmp Nldata.csv
"$root/target/release/tabdat-explore-rs" --json \
  -f "$root/examples/mma15p1mnl/bar.td" > bar.jsonl
python3 -B "$root/examples/mma15p1mnl/check_bar.py" "$work"
)
```

[The script](bar.td) requires the four choices and 1,182 complete records.
It normalizes beach utility to zero and estimates separate constants and
monthly income slopes for the three other modes. Income is in thousands.
For each observation, select the largest predicted probability, breaking
a tie in original mode-code order. All four probabilities are required.
The native command exports two horizontal SVG charts.

| Mode | `observed.svg` | Observed share | `classified.svg` | Classification share |
| --- | ---: | ---: | ---: | ---: |
| Charter | 452 | 38.24% | 855 | 72.34% |
| Private boat | 418 | 35.36% | 327 | 27.66% |
| Pier | 178 | 15.06% | 0 | 0.00% |
| Beach | 134 | 11.34% | 0 | 0.00% |

Each chart orders present categories by count. A full bar represents
100% of the plotted rows, so bar lengths can be compared directly. Beach and pier disappear from the second chart because neither
wins for any observed income. Their fitted probabilities remain positive.
The modal prediction is correct for 484 of 1,182 observations (40.95%).
Choosing charter for everyone would get 452 correct. An in-sample gain
of 32 is insufficient to establish performance on new observations.

`tabulate observed classified` reports the confusion table and `choices.csv`
records every assignment. [The verification](check_bar.py) computes the
utility ranking directly from the six printed LIMDEP ML coefficients
and the original whitespace stream. The gap between the two highest
indices exceeds 0.036 in every row, well beyond the printed rounding.
The audit requires exact classifications, counts, labels and displayed
shares. It also checks each SVG bar width within 1e-10 SVG units for
floating-point arithmetic. The [LIMDEP comparison](limdep.md) separately
checks probabilities, inference and differences in the historical output.

See [`help bar`](../../crates/tabdat-reporting/src/help/topics/bar.md) for
omitted observations, the optional missing category and file handling.

# Counting censors between failures

The first row in Table 17.2 on p. 582 has six failures and four censored
spells. In the [authors' artificial data](https://cameron.econ.ucdavis.edu/mmabook/mma17p2kmextra.do)
the six failures occur on day 10 and the four censors on day 15. The next
failure is on day 20. The [exit-time table](sts.md) shows each day separately.
[intervals.td](intervals.td) combines those exits for the printed calculation.

## Run from the repository root

The last line is optional and requires Python 3 and R with `survival`.

```sh
set -eu
cargo build --release --locked -p tabdat-explore-rs
p="$PWD/examples/mma17p2kmextra"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/mma17p2kmextra.do
sh "$p/prepare.sh" mma17p2kmextra.do censored.csv
"$bin" --json -f "$p/intervals.td" > results.jsonl
python3 "$p/check_intervals.py" . .
```

Use `--text` in another fresh directory for the two full tables and the
shorter interval table in the terminal. Both modes produce the same
`failure_intervals.csv` and refuse to replace an existing file.

## Read an interval

All 80 spells begin at zero. For each distinct failure time `t`, count
everyone observed up to and including `t` in the risk set `r`. Count the
`d` failures at `t` and the `m` censors from `t` up to the next failure,
excluding that next time. The final interval includes the remaining follow-up.
The next risk set has `r - d - m` observations. A censor before the first
failure leaves before the first risk set. A censor tied with a failure
contributes to the risk set at that time.

| Day | At risk | Failures | Censored in interval | Remaining | Cumulative hazard | Survival |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 80 | 6 | 4 | 70 | 0.075000 | 0.925000 |
| 20 | 70 | 5 | 3 | 62 | 0.146429 | 0.858929 |
| 30 | 62 | 2 | 1 | 59 | 0.178687 | 0.831221 |
| 40 | 59 | 1 | 32 | 26 | 0.195636 | 0.817133 |
| 50 | 26 | 26 | 0 | 0 | 1.195636 | 0 |

The first three rows evaluate the fractions in the book. The last two
follow the program's event flags. Add `d/r` to the Nelson–Aalen cumulative
hazard. Multiply Kaplan–Meier survival by `1 - d/r`. After the third failure
time these estimates equal 1551/8680 and 1443/1736. At day 50 all remaining
spells fail, giving zero survival. A final censor alone would leave survival
unchanged. Interpreting the curve as population survival requires independent
spells and noninformative censoring.

[The checker](check_intervals.py) pins the program, compares every input
row, verifies all nine exit times against [R survfit](reference.R), and
checks every interval against exact rational sums and products. It requires
exact counts and allows 2e-14 in absolute error for floating-point operations
and CSV serialization. [Offline tests](../../tests/cli_sts_contract.rs)
cover early, tied and trailing censors, missing or invalid values, no
failures, duplicate keys and an occupied destination.

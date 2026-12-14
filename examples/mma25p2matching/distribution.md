# Which score produced Table 25.5?

The caption on p. 894 cites the 1999 specification. The discussion on
that page and the [authors' program](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.do)
point to the 2002 specification. Among eight comparisons, **DW02 with the
corrected unemployment indicators** reproduces the minimum 0.000364, every
printed row and both group totals. This identifies a reproducible design
within the set considered here. It cannot authenticate the original run.

| Lower endpoint | Trainees | PSID controls | Total |
| --- | ---: | ---: | ---: |
| 0.00036433… | 9 | 960 | 969 |
| 0.10 | 10 | 56 | 66 |
| 0.20 | 14 | 33 | 47 |
| 0.40 | 24 | 22 | 46 |
| 0.60 | 33 | 7 | 40 |
| 0.80 | 95 | 8 | 103 |
| All | 185 | 1,086 | 1,271 |

## Run the comparison

From the repository root, use the [ASCII input](https://cameron.econ.ucdavis.edu/mmabook/nswpsid.da1)
and the [preparation check](../mma25p1treatment/prepare.py). The
[analysis](distribution.td) runs in TabDat.

```sh
set -eu
cargo build --locked --release -p tabdat-explore-rs
p="$PWD/examples/mma25p2matching"
bin="$PWD/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
base=https://cameron.econ.ucdavis.edu/mmabook
curl -fsSL "$base/nswpsid.da1" -o nswpsid.da1
python3 -B "$p/../mma25p1treatment/prepare.py" nswpsid.da1 nswpsid.csv
"$bin" --json -f "$p/distribution.td" > results.jsonl
tail -2 results.jsonl
```

The last two tables give the endpoints and group counts. For a terminal
report, run with `--text` in a second fresh directory. The export retains
all 2,675 keys per model, including people outside the selected range.
An existing `nsw_distribution.csv` is preserved. A source flag that no
longer describes the opposite year's zero earnings stops the script
before the first logit. Use the unmodified source in this exercise.

## Change one choice at a time

Each [assignment logit](README.md) has an intercept, uses the entire
sample and excludes the outcome. The `raw` suffix uses the original
reversed indicators, including in interactions. Without it, each zero
indicator refers to that year's earnings. The extra term for DW02 is
squared 1975 earnings from some Table 25.6 runs. The cross term for DW99
is the product of 1974 and 1975 earnings in the original footnote,
removed by the [authors' correction](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html).

| Model | Minimum treated | Controls retained | Treated in intersection | Adaptive blocks | Flagged contrasts |
| --- | ---: | ---: | ---: | ---: | ---: |
| dw02 | 0.0003643 | 1,086 | 185 | 6 | 0 |
| dw02raw | 0.0003524 | 1,095 | 185 | 6 | 0 |
| dw02extra | 0.0004232 | 1,058 | 185 | 6 | 0 |
| dw02extraraw | 0.0004150 | 1,066 | 185 | 6 | 0 |
| dw99 | 0.0006526 | 1,146 | 179 | 7 | 0 |
| dw99raw | 0.0004599 | 1,067 | 177 | 6 | 1 |
| dw99cross | 0.0005271 | 1,208 | 180 | 7 | 1 |
| dw99crossraw | 0.0004297 | 1,082 | 177 | 6 | 2 |

`in_range` keeps the extrema of treated probabilities and everything
between them, including all 185 trainees. `in_both` also applies the
control range. Both definitions select the same controls. Under DW99
six trainees score above the highest control (0.973526). The intersection
matches the sample used for the [earlier earnings comparison](../mma25p1treatment/training.md).

`printed_block` places each selected person in the same six intervals
across models, taking the upper bin at a cut and leaving excluded rows
blank. In contrast, `psbalance` starts each design with five equal
intervals and splits on pooled score tests at 0.005. For DW99 it adds
cuts at 0.10 and 0.05, recovering the seven lower endpoints in the text.
The [later logged DW99 run](README.md) starts with 200 intervals.
Under `dw99raw` the last block flags 1974 earnings. Under `dw99cross`
the first flags the Black indicator. Under `dw99crossraw` the last
flags both 1974 earnings and the cross product. The five-block start
is a controlled comparison. A failure to reject does not show that
selection bias is absent. In DW02, 95 trainees share the last block
with just eight controls.

## Independent check

Continue in the same shell for the optional [R reference](distribution_reference.R)
and [audit](check_distribution.py) against the pinned
[log](https://cameron.econ.ucdavis.edu/mmabook/mma25p2matching.txt).

```sh
curl -fsSL "$base/mma25p2matching.txt" -o mma25p2matching.txt
Rscript "$p/distribution_reference.R" nswpsid.da1 reference
python3 -B "$p/check_distribution.py" nswpsid.da1 mma25p2matching.txt results.jsonl nsw_distribution.csv reference
```

R 4.6.2 reads the original rows, reuses the [independent GLM and pooled
tests](score_reference.R) and classifies probabilities with `cut`.
Check 120 coefficient rows, 1,804 Fisher covariance cells, 21,400
probabilities, both selections, all adaptive assignments, 743 tested
contrasts and six unavailable ones. The [same tolerances](README.md#independent-evidence)
cover the likelihood stopping and matrix solves. Maximum relative score
error here was 5.95e-10 or less. Keys, membership, flags and all 48
fixed-interval counts must agree exactly. The first DW02 comparison also
matches the logged score summaries and balance decisions. The previously
documented differences in displayed logit statistics still apply.

# What does a $100 price effect mean?

Table 15.3 on p. 493 compares how the probability of choosing each fishing
mode responds to one option's price or catch rate. The difference between a
slope and a large move matters here. For the beach option the fitted baseline
share is 0.194207. Its price derivative is −0.271548 per $100. Applying this
slope directly over $100 would give a negative share. Raising just that price
by $100 and recomputing all four probabilities gives a change of −0.158654
and a new mean probability of 0.035553.

## Reproduce the three calculations

Use [substitution.td](substitution.td) from the repository root. The second
block adds the optional check against the [program](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.do),
[log](https://cameron.econ.ucdavis.edu/mmabook/mma15p1mnl.txt) and R.

```sh
set -eu
cargo build --release --locked -p tabdat-explore-rs
root=$PWD
p="$root/examples/mma15p1mnl"
bin="$root/target/release/tabdat-explore-rs"
work=$(mktemp -d)
echo "$work"
cd "$work"
curl -fsSLO https://cameron.econ.ucdavis.edu/mmabook/Nldata.asc
awk -f "$root/examples/mma14p1binary/nldata_to_csv.awk" Nldata.asc > prepared.tmp
mv prepared.tmp Nldata.csv
"$bin" --json -f "$p/substitution.td" > results.jsonl
```

```sh
for f in mma15p1mnl.do mma15p1mnl.txt
do
  curl -fsSLO "https://cameron.econ.ucdavis.edu/mmabook/$f"
done
python3 "$p/check_substitution.py" . .
```

Use `--text` for terminal output in a separate fresh directory. The CSV files
are identical across output modes. Existing destinations halt the script.
Earlier exports remain available.

## Read the outputs

The model uses the same [conditional logit](README.md#conditional-logit-table152-cl-column-and-section2b-point-contrasts)
on 1,182 independent decisions, each with four alternatives. Codes 1 to 4
denote beach, pier, private boat and charter. Utility depends only on price
in hundreds of dollars and catch rate, with common coefficients and no
intercepts. The design assumes independence of irrelevant alternatives.
The calculations describe model predictions. A causal interpretation would
require additional identification assumptions.

| Output | What to compare | Beach response to its price |
| --- | --- | ---: |
| `estat margins` | Average local derivative in scaled units | −0.271548 |
| `forward_rate` | Mean probability difference divided by the short step | −0.270382 |
| `full_change` | Mean probability difference for a full unit | −0.158654 |

For person-specific probabilities `P`, slope `b`, outcome `j` and option `k`,
the local derivative is `b * P[j] * (1[j=k] - P[k])`. `estat margins` averages
this over decisions. It uses the inverse conditional Fisher matrix and
fixed-design delta method for normal 95% intervals. Price units multiply the
original per-dollar derivatives, standard errors and bounds by 100. Test
statistics and p-values stay unchanged. The finite comparisons are point
estimates.

`fishing_base.csv` preserves every choice and both inputs. In
`fishing_changes.csv` each person has eight complete scenarios, one for
each combination of option and attribute. The short steps are $1 (0.01 in
scaled units) and 0.001 catch units. The full steps are $100 and one catch
unit. Both start from the same inputs. The 37,824 rows contain baseline,
short-step and full-step probabilities. Each set of four sums to one.
`fishing_substitution.csv` reports the 32 averages by attribute, outcome
and changed option. This layout supports up to 1,250 consecutive source
IDs under the 40,000-row conditional prediction limit.

## Reconcile the printed values

At three decimals, the analytic derivatives reproduce **31 of 32** printed
cells. The short-step rates reproduce 24. The full changes reproduce none.
The price response of private boat choice to beach price is 0.0849766.
The table shows 0.080 for that direction and 0.085 in reverse. With one
common price slope the cross derivative is symmetric, so both entries must
be equal. The [authors' correction to the accompanying prose](https://cameron.econ.ucdavis.edu/mmabook/mmacorrections.html)
retains 0.080. The inconsistency remains visible in the check.

[The checker](check_substitution.py) uses Python 3.10+ and the existing
[R conditional likelihood and numerical Jacobian](reference_clogit.R)
from `survival::clogit` in original dollars. It pins the source, checks all
4,728 baseline rows, transforms both covariance axes, verifies all 192
derivative and inference fields and checks 80,376 probabilities.
For the large steps it updates the R probabilities by multiplying just
the changed option's weight by `exp(b)` and renormalizing. The largest
probability discrepancy was 2.22e-15. Independent [small-sample tests](../../tests/mma15_substitution.rs)
also solve the likelihood and all three responses directly from group shares.

Probability checks allow 1e-13 absolute or 1e-10 relative for normalization
and text export. Numerical delta inference allows 2e-10 absolute or 2e-8
relative because differentiation amplifies solver error. The relative limits
for nonzero p-values are 1e-9 for the fit and 2e-6 for derivative tests in
the far tails. The historical log is compared separately at 2e-6 absolute
for small differences rescaled by up to 1,000. The largest gap there is
1.16e-6 or less. Exact historical storage and iteration order are unknown.

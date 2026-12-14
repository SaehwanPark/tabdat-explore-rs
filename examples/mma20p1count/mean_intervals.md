# How uncertain is the expected number of visits?

Use [mean_intervals.td](mean_intervals.td) with the
[Table 20.5 design and audited RAND person IDs](README.md#poisson-with-original-person-clustered-inference).
The script compares `poisson` and `nbreg` on the same 20,186 person-years.
With 5,908 independent person clusters, it tests whether LC and IDP have
jointly zero slopes and scores every row.

| Model | Wald χ²(2) | First expected count | Delta SE | 95% confidence limits |
| --- | ---: | ---: | ---: | ---: |
| Poisson | 31.26391 | 1.40995 | 0.11594 | 1.20007 to 1.65654 |
| NB2 | 33.28453 | 1.41723 | 0.11108 | 1.21541 to 1.65257 |

The first observed count is zero. A person can have zero visits even when
the estimated mean has a positive lower confidence limit. To ask how many
visits a new observation might have, use [`n interval`](../count-probability/README.md).
Its discrete quantiles assume the full count law with parameters fixed.
Cluster inference about the mean alone cannot establish that law.

## Interpretation

For log mean η = x′β + offset and s = √(x′Vx), hold current x and the
offset fixed. An exposure contributes its natural logarithm. With a
constant, x starts with one. V is the selected model, row-robust or
group-robust coefficient covariance. In NB2 take its block from the full
joint covariance of β and ln(α). The mean derivative for ln(α) is zero.

| Prediction | Output |
| --- | --- |
| `predict eta, xb interval` | η and η ± z s |
| `predict eta_se, stdp` or `predict eta_se, xb se` | s |
| `predict visits, mu interval` | exp(η) and exponentiated log-mean limits |
| `predict visits_se, mu se` | exp(η) s |
| `predict visits, mu` | exp(η) alone |

Use `interval level(90)` for a 90% interval. The default is 95%.
The normal reference is asymptotic even with person clustering. In
this replay the sandwich uses person-score sums and G/(G−1), with
G = 5,908. Residual degrees of freedom are 20,168 and 20,167. The count
fits use all five years, 17 predictors and an intercept, without weights
or an offset. The [survey Poisson workflow](../nhanes-survey/poisson.md)
uses design t limits instead.

Only the original predictors and any named fixed term are needed in the
current table. Missing or nonfinite cells and nonpositive exposures give
NULL. A missing column, type change to text, target collision or numerical
overflow leaves the whole request unpublished. `mu` requires a representable
positive mean. An interval adds `_lower` and `_upper` to the requested
name. The work bound is 100 million rows times squared mean-design width.

## Reproduce

Start at the repository root. The development references use R 4.6.2,
foreign 0.8.92 and MASS 7.3.66. [prepare_person.R](prepare_person.R)
checks all model cells in order before attaching the original keys.
It removes the four DTA rows with missing education and retains the
companion ASCII precision. The example keeps external files in scratch.

```sh
set -e
cargo build --locked --release --bin tabdat-explore-rs
root="$PWD"
ex="$root/examples/mma20p1count"
cd "$(mktemp -d)"
for file in mma20p1count.asc randdata.dta
do
  curl -fsSLO "https://cameron.econ.ucdavis.edu/mmabook/$file"
done
shasum -a 256 -c - <<'HASHES'
c8b1eee8ae1f637f4d4e4c6aa6b2dcbf2b8aa98f276b9369adcb4f02a528c58a  mma20p1count.asc
8364cf9e53e32c794bcf0313a1590adcedf4e0526ba792884c7978cde169a628  randdata.dta
HASHES
Rscript "$ex/prepare_person.R" mma20p1count.asc randdata.dta mma20p1count_person.csv
for model in poisson nb2
do
  Rscript "$root/crates/tabdat-stats/tests/fixtures/${model}_cluster_reference.R" \
    mma20p1count.asc randdata.dta "${model}_predictions.csv" > "${model}_ref.csv"
done
Rscript "$ex/mean_reference.R"
"$root/target/release/tabdat-explore-rs" --json -f "$ex/mean_intervals.td" > count_means.jsonl
python3 "$ex/check_mean.py"
```

The two independent R fits supply the coefficients and clustered
covariances. [mean_reference.R](mean_reference.R) uses matrix products
and `qnorm`. [check_mean.py](check_mean.py) checks exact sample positions,
group membership, design order, all 36 mean coefficients, 685 covariance
entries, two separate Wald calculations and 322,976 prediction fields.
The bound 2×10⁻¹⁰ times (1 + absolute reference) allows for the independent
score solves, matrix arithmetic and CSV precision. The largest scaled
difference was below 5.7×10⁻¹⁴. For the two small χ²(2) tail probabilities
the relative bound is 10⁻⁹.

From the repository root, `Rscript examples/mma20p1count/mean_reference.R --fixture`
regenerates the [small comparison](../../crates/tabdat-stats/tests/fixtures/count_mean.csv)
from the independent offset and exposure fit references. The runtime test
checks 864 fields for 36 fits, including no intercept and intercept-only
cases. This method extension leaves the [printed Table 20.6 discrepancy](README.md#printed-table206-discrepancy-remains-unresolved)
open.

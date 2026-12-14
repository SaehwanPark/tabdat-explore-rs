# How much does the GEE covariance change a fitted mean interval?

At LOGR 1.5 the exchangeable Poisson model estimates **18.298 patents**
per firm-year. A working Poisson variance gives a 90% interval from
17.906 to 18.699. Using firm scores gives 16.114 to 20.779. Both fits
use exactly the same firms and coefficients. Choosing a covariance
changes how much sampling uncertainty the fit assigns to the comparison.

```text
use patents.csv
xtgee pat logr, family(poisson) link(log) corr(exchangeable) id(id) covariance(sandwich)
lincom _cons + 1.5 * logr - 3
test (_cons + 1.5 * logr = 3) (logr = 0.55)
predict eta, xb interval level(90)
predict fitted, mu interval level(90)
predict mean_se, mu se
```

`lincom` evaluates the log mean at the chosen profile minus 3, with a
two-sided normal test and 95% limits. In the example the difference is
−0.09319 and its firm SE is 0.07728. `test` jointly tests
that the difference is zero and the elasticity is 0.55. Its Wald statistic
is 1.624 on two chi-square degrees of freedom (p = 0.444). Under working
covariance it is 68.988. Choose a variance model using the design and
assumptions before interpreting the test.

`predict` uses each current row. At a given profile x, `stdp` or `xb se`
gives s = √(x′Vx). The log-link mean is exp(x′b), its delta SE is
s exp(x′b) and its limits exponentiate the two normal index endpoints.
For identity links, index and response scales coincide. These are pointwise intervals for a population mean under the stated
assumptions. Simultaneous coverage and future outcomes require separate
methods.

## Evidence on the two designs

The [hours script](gee_intervals.td) extends [MMA §21.5.5](gls_inventory.md).
All 532 people contribute ten years, 1979–88. In a regression of log hours
on a constant and log wage, fix log wage at 2.5. The comparison value for
log hours is 7.6, and the slope hypothesis is 0.1. The [patent script](../mma23p1pannonlin/gee_intervals.td)
extends the [MMA §23.3 comparison](../mma23p1pannonlin/gee_comparison.md)
on 346 firms in 1975–79, including 22 with no patents. All designs are
unweighted. The profile values and hypotheses are illustrative extensions.

| Population model | Working 90% limits | Group sandwich 90% limits |
| --- | ---: | ---: |
| Log hours, independent | 7.64178–7.65497 | 7.63298–7.66377 |
| Log hours, exchangeable | 7.63141–7.65729 | 7.62572–7.66298 |
| Log hours, AR(1) | 7.64069–7.66099 | 7.63460–7.66707 |
| Log hours, period-standardized | 7.63465–7.66012 | 7.63061–7.66416 |
| Log hours, pooled pivots | 7.64141–7.66612 | 7.63725–7.67029 |
| Patents, Poisson log | 17.9061–18.6992 | 16.1142–20.7785 |
| Patents, Gaussian log | 25.1820–28.6952 | 21.2676–33.9767 |

Both matrices assume a correctly specified marginal mean. The working
choice also assumes its variance and correlation model. The sandwich
allows within-group dependence and needs many independent people or
firms. AR(1) and [pooled pivots](pooled_pivot.md) specify
`sandwich(adjusted)`, multiplying the raw person matrix by G/(G−1).
The other three identity fits use raw person scores. Both log-link
sandwiches include G/(G−1) by design. Pooled-pivot uncertainty conditions
on the retained score periods. The historical unstructured algorithm
and the [patent rounding differences](../mma23p1pannonlin/gee_comparison.md#historical-precision)
remain open.

Each fit retains both matrices and labels the selection. Refit with
`covariance(working)` or `covariance(sandwich)` to switch. `estimates store`
selects the named column independently. Omitting the fit option preserves
the earlier point predictions and leaves the covariance unset for new
inference. See the [GEE model](https://www.stata.com/manuals/xtxtgee.pdf)
and [postestimation](https://www.stata.com/manuals/xtxtgeepostestimation.pdf)
manuals for background. The selector, interval syntax and group corrections
above are specific to TabDat.

## Run and check

Use a fresh directory for each run. Replace `--json` with `--text` to
read the tables directly. Both scripts keep source order and protect
existing export files.

```sh
set -eu
repo=$PWD
p="$repo/examples/mma21p1panel"
q="$repo/examples/mma23p1pannonlin"
bin="$repo/target/release/tabdat-explore-rs"
cargo build --locked --release -p tabdat-explore-rs
d=$(mktemp -d)
mkdir "$d/orig" "$d/ref" "$d/run"
for file in MOM.dat patr7079.asc
do
  curl -fsSL "https://cameron.econ.ucdavis.edu/mmabook/$file" -o "$d/orig/$file"
done
sh "$p/prepare.sh" "$d/orig/MOM.dat" "$d/run/MOM.csv"
sh "$q/prepare.sh" "$d/orig/patr7079.asc" "$d/run/patents.csv"
(cd "$d/run" && "$bin" --json -f "$p/gee_intervals.td" > panel.out)
(cd "$d/run" && "$bin" --json -f "$q/gee_intervals.td" > patent.out)
```

Only the audit needs R 4.6.2 with `gee` 4.13-30 and Python 3.10+.
From the same shell, run the independent dense panel calculations,
legacy-moment Poisson reference and profiled exponential least squares.

```sh
Rscript --vanilla "$p/pooled_pivot_reference.R" "$d/orig/MOM.dat" "$d/ref/panel"
Rscript --vanilla "$q/exchangeable_gee_reference.R" "$d/orig/patr7079.asc" "$d/ref/gee"
Rscript --vanilla "$q/exponential_nls_reference.R" "$d/orig/patr7079.asc" "$d/ref/nls"
python3 -B "$p/check_gee_intervals.py" "$d/run" "$d/ref" "$d/orig"
```

The [audit](check_gee_intervals.py) verifies hashes, original positions,
selected rows and group assignments for all 14 fits. It computes joint
tests from the equivalent two-parameter point null, using the exact
chi-square(2) survival function. It checks 212,960 numeric results on
hours and 55,424 on patents. The tolerance 1e−10 × (1 + |reference|)
covers independent solver stops and cancellation near the fitted center.
The largest observed scaled discrepancy was 2.98e−11. Two-sided p-values
and chi-square tails use 1e−8 relative tolerance to resolve small
probabilities (maximum observed 8.76e−10). A separate [signed-response
test](../../crates/tabdat-runtime/tests/gaussian_log_gee_contract.rs)
checks missing rows, an overflow confined to a confidence endpoint,
protected target names and reuse of the selected fit.

# Censoring and truncation in Figure 16.1

Reproduce the simulation in Cameron and Trivedi (2005), §16.2.1, pp. 530–531.
The [author program](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.do)
generates 200 latent outcomes. Conditional on log wage x, the latent outcome
has mean μ = −2500 + 1000x and a Gaussian error with standard deviation
σ = 1000. The graph uses these known parameters. Estimation on the published
decimal export has [separate Tobit](README.md), [truncated](truncreg.md)
and [selection](heckman.md) workflows.

## Draw and inspect the curves

From the repository root, use a fresh working directory.

```sh
repo=$PWD
ex="$repo/examples/mma16p1tobit"
work=$(mktemp -d)
cargo build --locked -p tabdat-explore-rs
cp "$ex/mma16_seed.csv" "$work/"
(cd "$work" && "$repo/target/debug/tabdat-explore-rs" --text -f "$ex/figure.td")
```

Open `figure_16_1.svg` to compare the 200 latent outcomes with the three
means. The lines connect conditional means at the observed log wages in
ascending order. At x = 2.5 the latent mean is zero. Half the outcomes are
positive in the model, so their conditional mean is about 798 and replacing
the rest by zero gives an overall mean of about 399.

| Line | Population represented | Mean at log wage x |
| --- | --- | --- |
| Truncated | Only outcomes above zero | μ + σφ(z)/Φ(z) |
| Censored | All rows, negative outcomes recorded as zero | μΦ(z) + σφ(z) |
| Uncensored | All latent outcomes | μ |

Here z = μ/σ and φ and Φ are the standard normal density and CDF.
In this sample 70 outcomes are censored and 130 are positive. The CSV
`mma16_conditional_means.csv` retains generation order, the six source
fields, seven theoretical fields and a one-based `source_row`. Compare
`ytrunc` (empty below zero) with `ycens` (zero there). Use `--json` in a
fresh directory for full-precision summaries and counts. The SVG embeds
raw coordinates. The output is a native rendering of the illustration.

## Reproduce the sample

[simulation.td](simulation.td) takes the single supplied seed 10101 and
uses the [KISS32 recurrence, Functions Reference Manual pp. 75–76](https://www.stata.com/manuals14/fn.pdf#page=81).
It discards the first 100 state transitions. The next 200 uniforms drive
the errors and the following 200 drive log wages. All 400 are strictly
inside (0, 1). SQL `tabdat_gauss_quantile(p)` uses the smaller normal tail
and returns zero at p = 0.5. It is available for DOUBLE probabilities from
2⁻¹⁰²² inclusive to 1 exclusive. NULL, nonfinite, subnormal and out-of-range
inputs yield NULL. A bad seed file fails at the first SQL guard.

The [figure script](figure.td) evaluates expressions in double precision,
storing each generated real variable through binary32 and widening it
to double for the next calculation. This reproduces the rounding before
the ASCII export. It also explains why recomputing the latent outcome
from the rounded text fields need not return that export exactly. The
recurrence here is local to this simulation. Existing bootstrap streams
and the ASCII conversion are unchanged.

## Independent evidence

Use the original [text data](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.asc),
[log](https://cameron.econ.ucdavis.edu/mmabook/mma16p1tobit.txt) and program
in a local source directory. [File digests](README.md) are checked before
comparison. Only verification requires Base R and Python.

```sh
source_dir=/absolute/path/to/author-files
Rscript --vanilla "$ex/reference_figure.R" "$work/reference"
python3 "$ex/check_figure.py" "$repo/target/debug/tabdat-explore-rs" "$source_dir" "$work/reference"
```

[Base R](reference_figure.R) independently forms the stream with 16-bit
halves and uses `qnorm`, `pnorm` and `dnorm`. The [checker](check_figure.py)
verifies all 400 uniforms exactly, the quantiles within 5e−13 absolute for
CDF inversion and all 2,600 resulting cells exactly, including missingness.
Maximum quantile difference was 9.33e−15. Summaries allow 5e−11 absolute
for summation order. All 1,200 ASCII fields and the two sets of 30 and 65
logged summary entries agree at printed precision. Text and JSON runs
produce byte-identical artifacts. All 200 point locations and 600 path
vertices agree within 1e−8 pixel with independent coordinate projection.
An existing SVG is preserved and stops the later CSV export. Earlier
successful outputs remain in place if a later command fails.

# Chapter 18 exponential regression with gamma frailty

For a side-by-side comparison, [fit all four mixtures and baselines](duration_models.md)
from the original Stata file and check the ten differences from Tables 18.1 and 18.2.

The gamma frailty column of Table 18.1 uses the full-time re-employment
event on 3,343 displaced-worker spells, with 1,073 events, 40 predictors and
an intercept. It fits one independent gamma frailty per spell, with mean
one and variance `θ`.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.do)

Let `λ = exp(xβ)` and `μ = λt`. The marginal survivor is
`S(t) = (1 + θμ)^(-1/θ)` and the marginal event density is
`f(t) = λ (1 + θμ)^(-1/θ-1)`. For the binary event indicator, NB2 with mean
`μ` and dispersion `θ` assigns probability `S(t)` to zero and `t f(t)` to
one. Thus `nbreg ..., offset(log_spell) robust` fits the exact log-time
likelihood. Subtract the reported `sum(d * log(t))` to recover the
duration-density log likelihood. All 42 joint parameters use the
independent-spell sandwich with multiplier `N/(N-1)`.

The fitted variance is `0.23154181` with robust standard error
`0.07318574`. The log-time log likelihood is `−2695.351754`, and the
duration-density log likelihood is `−3941.242114`. The Cox–Snell diagnostic
uses `−log(S(t))` from the zero-count probability. Its largest residual is
`3.971096`, and the final negative log Kaplan–Meier survivor is
`3.050386`.

With `duration.csv` prepared by the [Chapter 17 converter](../mma17p4duration/prepare.R),
run `tabdat-explore-rs --text -f /path/to/examples/mma18p1heterogeneity/exponential_gamma.td`
in a fresh directory containing that file. It exports
`cox_snell_exponential_gamma_residuals.csv`,
`cox_snell_exponential_gamma_curves.csv` and `figure_18_3.svg`.

Run the source audit with R and the pinned author files from the other
[Chapter 18 diagnostics](README.md).

```sh
python3 examples/mma18p1heterogeneity/verify_exponential_gamma.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-output
```

The independent R likelihood checks 2,032 fitted quantities, including all
1,764 covariance entries, plus 10,029 predictions. The Kaplan–Meier audit
checks 3,343 risk rows and 4,296 SVG vertices. Text and JSON produce
identical artifact bytes. A nonbinary event fails before estimation and an
occupied residual export preserves the existing file.

All 16 compact table quantities and the largest residual match the author
log at displayed precision. Across the detailed and compact results, 279
of 280 quantities agree at displayed precision. The frailty interval's
lower endpoint differs by `5.54e-8` absolute.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma18p1heterogeneity.txt)

# Chapter 19 cause-specific Weibull regressions

The three Weibull columns without frailty in the Table 19.3 author program
use the same 3,343 spells and event counts 1,073, 339 and 574 as the
[Cox regressions](README.md). Each model includes all 40 predictors and an
intercept. Competing exits contribute exposure through their observed times.
The robust covariance uses full independent-spell scores, including shape,
and the multiplier `N/(N-1)`.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)

Fit the proportional-hazards parameterization with `H(t|x)=exp(xβ)t^p` and
positive shape `p`. The continuous-time log likelihood adds the logarithm
of each event time to give the Stata log-time normalization. Estimates of
`p` are 1.129225, 1.084984 and 1.177404 in cause order. Predictions report
current observed-time indexes, cumulative hazards and net survivors.

Run `weibull.td` with `duration.csv` prepared by the same DTA converter as
for Chapter 19 Cox. It retains the source keys in
`competing_weibull_predictions.csv`. Validate both output modes with R
`foreign` and `survival` installed using the same pinned author source folder.

```sh
python3 examples/mma19p1comprisks/verify_weibull.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-output
```

R `survival` 3.8.12 checks 6,093 fit fields, including every element of the
three 42-by-42 robust covariance matrices, and 30,087 predictions. Text and
JSON produce identical CSVs. All 48 compact author table cells match their
printed precision. Of the detailed and compact quantities checked, 832 match
at displayed precision. Two detailed values differ by at most `1.17e-6`
absolute. The independent R checks use the full numerical result.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.txt)

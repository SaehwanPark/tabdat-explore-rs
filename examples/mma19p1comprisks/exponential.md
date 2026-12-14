# Chapter 19 cause-specific exponential regressions

The first three columns of Table 19.2 fit separate exponential hazards for
full-time, part-time and unknown-status re-employment. All three regressions
use 3,343 spells, 20,887 two-week intervals of exposure, and the same 40
predictors plus an intercept. Each competing exit contributes exposure through
its observed time. The sample includes 1,255 still-jobless spells and 102
spells with all event flags zero.
[Author program](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.do)

| Event | Failures | Log-time log likelihood |
| --- | ---: | ---: |
| Full-time re-employment | 1,073 | −2700.690270 |
| Part-time re-employment | 339 | −1250.544636 |
| Re-employment with unknown full-/part-time status | 574 | −1742.396439 |

The script uses the Poisson event/exposure likelihood with the fixed offset
`log(spell)`. For each event indicator `d`, this gives the Stata log-time
criterion. Subtract the reported cause-specific `sum(d * log(spell))` to
recover the continuous-time log likelihood. Inference uses independent-spell
scores, the robust covariance multiplier `N/(N-1)`, and asymptotic normal
coefficient tests.

With `duration.csv` prepared by the [Chapter 17 converter](../mma17p4duration/prepare.R),
run `tabdat-explore-rs --text -f /path/to/examples/mma19p1comprisks/exponential.td`
in a fresh directory containing that file. The script exports the fitted log
hazard `xβ`, cumulative hazard `spell * exp(xβ)`, and net survivor at each
observed spell length for each cause. The CSV retains the source row keys,
times and event indicators in source order. The net survivors describe
individual cause-specific hazards and depend on independent external censoring.

Run the source audit with R `foreign` and `survival` and the same pinned author
files as the [Chapter 19 Cox audit](README.md#run).

```sh
python3 examples/mma19p1comprisks/verify_exponential.py \
  target/debug/tabdat-explore-rs /path/to/author-files /path/to/fresh-output
```

R `survival` 3.8.12 checks 5,808 fit fields, including all 5,043 robust
covariance entries, and 30,087 predictions. The tolerance for positive
hazards, survivors and p-values is `1e-8` relative, with an absolute floor of
`1e-300`. Other fields use `1e-9 + 1e-8 * abs(reference)`. Text and JSON
produce byte-identical CSVs. All 48 compact Stata cells match at printed
precision. Across the detailed and compact log tables, 803 of 807 quantities
match at printed precision and the four detailed differences are at most
`1.22e-6` absolute. Duplicate keys, overlapping events, missing predictors
and zero times fail before estimation. An occupied export path preserves the
existing file. The author's exponential frailty attempts appear in a
commented section of the log.
[Run all six native exponential fits](exponential_risks.md) directly from
the Stata file to compare the two groups in the printed table.
[Author log](https://cameron.econ.ucdavis.edu/mmabook/mma19p1comprisks.txt)

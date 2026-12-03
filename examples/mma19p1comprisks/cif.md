# Cumulative incidence of competing re-employment outcomes

This Chapter 19 extension uses all 3,343 original displaced-worker
spells. Three causes represent full-time re-employment, part-time
re-employment and re-employment with unrecorded full-/part-time status.
The 1,255 workers still jobless and the 102 spells with all four status
flags zero are right-censored. Time is measured in two-week intervals.

Build TabDat and run the audit with the author's original DTA.
The audit uses R with `foreign` and `survival`.

```sh
cargo build --locked --bin tabdat-explore-rs
python3 examples/mma19p1comprisks/verify_cif.py \
  target/debug/tabdat-explore-rs /path/to/ema1996.dta incidence-audit
```

The audit creates `duration.csv`, `native.jsonl` and `cif-reference.csv`.
Run `tabdat-explore-rs --text -f /path/to/examples/mma19p1comprisks/cif.td`
from that directory to view the report. The script validates the status
flags and recodes them into a single cause for `stcif spell event_code`.

The pinned original dataset can also be analyzed directly.

```text
use ema1996.dta
generate event_code = censor1 + 2 * censor2 + 3 * censor3
stcif spell event_code
```

`verify_stata_input.py` compares all 143,749 numeric cells and 43 variable
labels against the independent R decode in their original row order.

The Aalen–Johansen estimator starts with an event-free probability of one.
At each observed exit time, all events and censoring share the same
pre-exit risk set. Each cumulative incidence increases by the previous
event-free probability times the cause's event share of that risk set.
All state probabilities hold through censor-only times. Each row is one
independent spell starting at time zero, and inference assumes independent
right censoring. Standard errors use the pointwise infinitesimal jackknife.

By the last observed interval, the estimated cumulative incidences are
48.47% full time, 14.95% part time and 25.63% unknown job type. The
event-free probability is 10.96%. The R `survival::survfit` audit checks
28 complete risk sets, exact event and censor counts and all 224 state
probabilities and standard errors. The numeric audit uses absolute
tolerance 2e-12 and relative tolerance 2e-11.

[Original data](https://cameron.econ.ucdavis.edu/mmabook/ema1996.dta) ·
[R survival competing risks vignette](https://cran.r-project.org/web/packages/survival/vignettes/compete.pdf)

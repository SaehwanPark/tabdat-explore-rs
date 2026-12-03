# stcif

`stcif time cause`

Estimate overall survival and competing-risk cumulative incidence by
the Aalen–Johansen method. Each row represents one independent spell
entering at time zero. Use a finite nonnegative time and a nonnegative
integer cause code. Code zero denotes right censoring. Each positive
code denotes a distinct terminal event.

The risk set includes every same-time event and censoring. The table
reports the survival and cause probabilities after those events, with
pointwise infinitesimal-jackknife standard errors. Every complete exit
time appears in ascending order and cause codes appear in numeric order.
Rows with NULL time or cause are omitted. Invalid complete rows fail
with their source position.

The report preserves the source data, row order and retained estimation
state. Use `--json` for a reproducible machine-readable result.

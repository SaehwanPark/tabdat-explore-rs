# sts

Use the current table's `stset` roles to report unadjusted survival.

```text
stset duration, fail(failed=1)
sts list
sts list, na
sts list, failure by(group) level(90)
sts gen surv = s
sts gen lbsurv = lb(s)
sts gen ubsurv = ub(s)
sts gen haz = h
sts generate cumhaz = na
```

`sts list [, survival | failure | na] [by(group) level(95)]` reports one
row per distinct exit time in each group. `survival` is Kaplan-Meier S,
`failure` is 1-S, and `na` (also `cumhaz`) is Nelson-Aalen H. Each risk
set includes all rows with entry < t <= exit. Apply all failures before
removing same-time censors. Report continuations separately at touching
intervals of the same subject. A gap ends observation until the next entry.
No person may re-enter after failure. Group keys must be nonmissing and
constant within a subject. Tables are sorted by the text of the exact key.

`sts gen name = statistic [, by(group) level(95)]` appends one new
numeric column in original order. Use `s`, `f`, `na`, or wrap any of
them in `se()`, `lb()` or `ub()`. Use `h` for failures divided by the
number at risk at that exit. It is zero at a censor-only time. Outputs
are evaluated from the start of the group curve through the current
exit, including after delayed entry. Rows excluded by `stset` get NULL.
Both commands preserve any fitted model. `generate` also works for `gen`.

Assume independent subjects and noninformative entry and censoring.
Greenwood SEs and log-log limits apply to S. For 1-S reverse and
complement the bounds. H uses the sum of d/n² for its variance and
log limits. Before the first failure, SEs are zero and the limits equal
the estimate. After the risk set fails completely S stays zero, with
missing SE and limits for both S and 1-S. Intervals are pointwise.
No weighting or covariate adjustment. See `help stset` and `help stcox`.

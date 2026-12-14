# sts

Use the current table's `stset` roles to report unadjusted survival.

```text
stset duration, fail(failed=1)
sts list
sts list, na
sts list, failure by(group) level(90)
sts graph, gwood
sts graph, cna
sts graph, by(group) ci saving("survival.svg") noopen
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

`sts graph [, survival | failure | na] [ci by(group) level(95)]` draws
a step curve from first entry through last exit for each group. Use `ci`
to draw pointwise limits. `gwood` selects Kaplan-Meier limits and `cna`
selects cumulative hazard with limits. Specify at most one of these three.
`level()` requires limits. Counts at 0+ include entries at zero. Positive
ticks count subjects just before the time, including exits at that time.

Text output shows a terminal preview. JSON carries all underlying rows.
For an SVG add `saving("new.svg") noopen`. The file is never overwritten.
Use `title("...")`, `xtitle("...")` and `ytitle("...")` for printable
labels up to 56, 48 and 36 characters. The time variable label supplies
the default x title. Up to eight curves and 36 characters per group
label including the variable name are supported.

`sts gen name = statistic [, by(group) level(95)]` appends one new
numeric column in original order. Use `s`, `f`, `na`, or wrap any of
them in `se()`, `lb()` or `ub()`. Use `h` for failures divided by the
number at risk at that exit. It is zero at a censor-only time. Outputs
are evaluated from the start of the group curve through the current
exit, including after delayed entry. Rows excluded by `stset` get NULL.
All three commands preserve any fitted model. `generate` also works for `gen`.

Assume independent subjects and noninformative entry and censoring.
Greenwood SEs and log-log limits apply to S. For 1-S reverse and
complement the bounds. H uses the sum of d/n² for its variance and
log limits. Before the first failure, SEs are zero and the limits equal
the estimate. After the risk set fails completely S stays zero, with
missing SE and limits for both S and 1-S. Intervals are pointwise.
No weighting or covariate adjustment. See `help stset` and `help stcox`.

# stsum

`stsum [, by(group)]` reports subjects, failures, time at risk, incidence
and the 25th, 50th and 75th percentiles of survival time after `stset`.

```text
stset spell, fail(censor1=1)
stsum
stsum, by(ui)
```

Each rate divides failures by total time at risk in the time variable's
units. Quartiles use the first observed failure time where Kaplan-Meier
survival falls to or below 0.75, 0.50 and 0.25 respectively. A quartile
that is never reached is NA. Do not treat censored exits as events.
With groups the total row recomputes one pooled curve.

Use nonmissing group keys constant within subjects. Supply `id()` to
check split histories. As for `sts list`, observation after a failure
is unsupported. For recurrent events use `stdescribe` for descriptive
counts. A summary rechecks current data and preserves any model.
See `help stset`, `help sts` and `help stdescribe`.

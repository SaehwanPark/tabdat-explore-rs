# xtdata

`xtdata varlist, within|between|lag(k)|lead(k)|diff(k)`

After `panel id time`, append transformed numeric variables in the requested
order. Original columns, row order, keys, labels and fitted models are
retained. Each transformation uses the rows currently in the table.

- `within` adds `name_within` with the value minus its entity mean.
- `between` adds `name_between` with the entity mean repeated on every row.
  Use `xtreg y x, be` for an equally weighted regression on entity means.
- `lag(1)` adds `name_lag1` using the same entity at time t−1.
- `lead(2)` adds `name_lead2` using the same entity at time t+2.
- `diff(3)` adds `name_diff3` equal to the current value minus its value
  at time t−3. A three-period change is a single subtraction.

Specify exactly one transform. Use k from 1 to 4294967295, in the units
of the declared integer time variable. Periods must be numeric, integral
and fit signed 64 bits. Floating time must also have magnitude below
2^24 for FLOAT or 2^53 for DOUBLE. An absent exact neighbor gives NULL.
For 2019 and 2021 without 2020, 2021 has no one-year lag but its two-year
lag uses 2019. A missing source value also gives NULL. Lags and leads keep
the numeric source type. Differences and mean transforms use DOUBLE.

Each mean omits missing values of its own variable. An all-missing group
gives NULL. A missing source stays missing for within. It can receive a
between mean if the entity has another observed value. Duplicate or existing
targets, unknown or nonnumeric inputs and nonfinite results reject the
whole command.

```
panel id year
xtdata lnhr lnwg, lag(1)
xtdata lnhr lnwg, diff(1)
regress lnhr_diff1 lnwg_diff1, cluster(id)
```

Compute lags before restricting the sample when earlier periods supply
history. For a within regression with missing data, restrict to the joint
sample before computing means. Ordinary regression on demeaned variables
does not adjust its residual degrees of freedom for the absorbed effects.
See `help xtreg` and `examples/mma21p1panel/calendar.md`.

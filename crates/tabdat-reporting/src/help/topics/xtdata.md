# xtdata

`xtdata varlist, within|between`

After `panel id time`, append DOUBLE columns in the requested variable order.
Each uses the current rows grouped by the declared id. Row order, original
columns, keys, labels and fitted models are retained.

- `within` adds `name_within` with each value minus its entity mean.
- `between` adds `name_between` with the entity mean repeated on every row.
  This retains all source rows. Use `xtreg y x, be` for an equally weighted
  regression on one observation per entity.

Each mean uses the nonmissing cells of that variable. An all-missing group
gives NULL. A missing source stays missing for within. It can receive a
between mean if the entity has another observed value. Duplicate or existing
targets, unknown or nonnumeric inputs and nonfinite results reject the
whole command.

```
panel id year
xtdata lnhr lnwg, within
xtdata lnhr lnwg, between
xtreg lnhr lnwg, fe
```

With missing values, restrict to the joint model sample before reproducing a
regression manually. Ordinary regression on demeaned variables does not adjust
its residual degrees of freedom for the absorbed effects. See `help xtreg`.

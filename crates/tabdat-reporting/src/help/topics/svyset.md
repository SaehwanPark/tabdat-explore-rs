# svyset

Declare the active table's one-stage probability sample before using `svy`.
Supply the primary sampling unit (PSU) and a positive probability weight.
If sampling is stratified, also name the stratum variable.

```text
svyset psu [pweight=finalwgt], strata(strata)
svyset
svy: mean age
svy: regress height age female
svy: logistic highbp height weight age female
generate others = houssiz - 1
svy: poisson others age female
svyset, clear
```

A PSU is identified by its stratum and its own identifier. Without `strata`
the entire sample is one stratum. Each stratum requires two or more PSUs.
All rows need observed PSU and stratum keys and a finite positive numeric
weight. Roles must be distinct. Weights are on the supplied population scale.

The declaration belongs to this table in the current session. `svyset` alone
rechecks the design. `status` shows its column names. Renaming a design column
updates the declaration. Removing it clears the declaration. New loads and
new tables have no inherited design. Reopening an existing named table
restores its own declaration. File exports do not save declarations. Declare
any design recorded in a source DTA explicitly here.

The supported variance is one-stage Taylor linearization with replacement.
No replicate weights, additional stages, finite population correction or
single-PSU adjustment are applied. At most 250,000 current rows.

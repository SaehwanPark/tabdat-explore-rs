# stset

Declare how to read survival times on the active table.

```text
stset duration, fail(failed=1)
stcox, kp
predict km, kpsurvival interval

stset stop, failure(event) enter(start) id(patient)
stcox age surgery, cluster(patient) kp
stset
stset, clear
```

`stset time [, failure(event) enter(start) id(subject)]` uses intervals
`(start, time]`. Entry defaults to zero. Without a failure column every
observed exit counts as a failure. `failure(d)`, `fail(d)` and their
`d=1` forms all require binary data. Recode other indicators first.

Use distinct columns. Entry, exit and event must be numeric. Rows missing
any of these or containing nonfinite values there are excluded. Require
`0 <= entry < exit` and exact 0/1 events on 1 to 10,000 complete rows.
With `id()`, supply a nonmissing key on each complete row. Intervals of
one subject can touch or have gaps, but cannot overlap. Recurrent events
count separately. Without `id()`, each row represents a separate subject.

Use `stdescribe` for records and gaps per subject. `stsum` reports
incidence rates and estimated survival quartiles.

Use `sts list` for the Kaplan-Meier table or `sts list, na` for the
Nelson-Aalen cumulative hazard. `sts gen surv = s` appends the survival
estimate at each eligible exit. See `help sts` for groups and limits.

`stset` alone rechecks the current rows and reports subjects, failures,
gaps and total time at risk. `status` shows the saved roles. `stset, clear`
removes them. A failed declaration leaves the previous settings intact.
These operations preserve data, row order and estimates. A rename follows
the variable. Dropping a role clears the declaration. Each named table
keeps its own settings. Loading a new dataset starts without a declaration.

Omit both the time variable and `failure()` in `stcox` or `streg` to use
the declaration. Each such fit rechecks the histories before excluding
rows with incomplete model variables. A fit needs at least one failure.
`streg` requires entry at zero and no `enter()`. Specify `cluster(patient)`
in `stcox` or `streg ..., dist(exponential)` for grouped covariance. `id()` alone checks histories.
For discrete times use `stcox age, exactp` with model-based covariance.
Explicit time and failure arguments bypass the declaration.

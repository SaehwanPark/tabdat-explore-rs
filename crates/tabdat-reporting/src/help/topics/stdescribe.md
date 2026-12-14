# stdescribe

Use `stdescribe` or `stdes` after `stset` for an unweighted description
of current follow-up. Both forms preserve data and the fitted model.

```text
stset stop, enter(start) failure(event) id(pid)
stdes
```

Report records, first entry, final exit, total time at risk and number of
failures per subject. The median averages the two central observations
for an even number of subjects. Only subjects with gaps contribute to the
gap-time distribution. When there are no gaps, total gap time is zero
and that distribution is unavailable. Time before first entry is excluded.
Adjacent intervals do not form a gap. Multiple failures count separately.

Without `id()` each eligible row is one subject. The median final exit
can differ from median survival because exits include censoring. See
`help stsum` for survival quartiles and `help stset` for eligibility.

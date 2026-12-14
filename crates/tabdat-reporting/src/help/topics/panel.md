# panel

`panel [id time | clear]`

Declare two distinct columns that together uniquely identify the observations
in the current dataset. Both keys must be present and finite on every row.
Keys retain their native types. A declaration neither sorts the data nor
changes a retained model. Estimators apply their own type and period checks.

- `panel id year` validates and stores the pair. On failure the old declaration
  stays in force.
- `panel` reports the current keys and counts or says that no keys are set.
  Balanced means equal numbers of observations per entity. A common time grid
  additionally requires every entity to span the same observed periods.
  Neither check implies a gap-free calendar. Use `xtdes, i(id) t(year)` for
  detailed patterns or to diagnose duplicate pairs before declaring keys.
- `panel clear` removes the declaration on the current table only.

`xtreg` and `xtabond` use the declaration when both key options are absent.
An explicit pair overrides it for one command. `xtdata`, `xtlogit`, `did` and `drdid` require a declaration.
Read-only `xtdes` and `xtsum` still take their own explicit keys.

Filters, sorts, appended columns and key renames preserve the declaration.
Dropping either key clears it. Changes to key values through `replace` or
`recode` are validated before publication. Each named table owns its keys
until cleared or replaced. Loading a file, creating a table with SQL, joining,
appending rows, reshaping or collapsing starts the resulting data without a
declaration. Keys are session metadata and are not written to files.

```
panel person year
panel
xtreg lnhr lnwg, fe
xtdata lnhr lnwg, within
panel clear
```

See `examples/mma21p1panel/declared.md` for the Chapter 21 workflow.

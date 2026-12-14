# bar

`bar varname, [missing] saving(path.svg) noopen`

Compare category frequencies in the active data. Bars use descending count
and break ties by the original category value. For example, numeric 2
precedes 10. A variable label supplies the subtitle. Attached value labels
do not replace raw categories. Use `decode` to create a text column first
if you want the label text as the grouping variable.

```text
bar region, saving("regions.svg") noopen
bar region, missing saving("with missing.svg") noopen
```

- By default, exclude SQL NULL. With `missing`, the missing category is
  always last and missing displays as `<missing>`. A literal `<missing>`
  and the missing category get distinct labels in the chart. Blank text,
  NaN and infinities remain ordinary categories.
- Counts refer to all rows in the current dataset. Shares divide each
  count by the plotted total. The full track spans 0% through 100%. There is no weighting or subset option.
- Use a new local `.svg` path and `noopen`. No viewer starts. Existing
  files are preserved. Publication requires hard links. At most 60
  categories and 80 characters per category or subtitle are supported.
  Empty selections and invalid XML labels fail. The plot leaves the
  dataset, attached labels and fits intact.

Use `tabulate` for a table and `histogram` for numeric intervals.

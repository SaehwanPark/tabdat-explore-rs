# histogram

`histogram varname, saving("file.svg") noopen [bins=n density]`

Plot a numeric column in equal-width bins. The default is ten bins on a
count scale. Use `bins=n` for 1 through 512 bins and `density` to scale
the bar heights by count divided by the finite sample size and bin width.

The command uses finite values converted to float64. Null and nonfinite
rows are omitted and reported. The range is the observed minimum through
maximum. For a constant sample, the range extends on each side by the
larger of 0.5 and 5% of the absolute value. Each bin includes its lower
edge. The final bin also includes its upper edge. Ranges and densities
must be representable as finite float64 values.

Choose a fresh SVG path and include `noopen`. The terminal and JSON
reports give each interval, count and density.

- `histogram age, saving("age.svg") noopen`
- `histogram lnhwage, bins=20 density saving("log_wage.svg") noopen`

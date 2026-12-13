# histogram

`histogram varname, saving("file.svg") noopen [bins=n | discrete] [density] [kdensity]`

Plot a numeric column in equal-width bins. The default is ten bins on a
count scale. Use `bins=n` for 1 through 512 bins and `density` to scale
bar heights by count divided by the finite sample size and bin width.

The command uses finite values converted to float64. Null and nonfinite
rows are omitted and reported. The range is the observed minimum through
maximum. For a constant sample, the range extends on each side by the
larger of 0.5 and 5% of the absolute value. Each bin includes its lower
edge. The final bin also includes its upper edge. Ranges and densities
must be representable as finite float64 values.

`discrete` centres unit-width bins on integers from the minimum to the
maximum, including empty levels. It requires integer observations with
absolute value below 2^52 spanning at most 512 levels. Omit `bins`.
Hover over a level in the SVG to see its count and percentage.

`kdensity` adds a continuous Epanechnikov density and selects the density
scale. It needs 2 to 100,000 distinct finite values. The bandwidth is
0.9 times the smaller of sample SD and type 7 IQR / 1.349, divided by
the fifth root of N. A zero IQR uses SD. The kernel radius is sqrt(5)
times bandwidth. The curve uses observations before binning and has no
boundary correction. It can assign density to negative x even for counts.
Use bar areas for probabilities. Very narrow or indistinguishable grids fail explicitly.

Choose a fresh SVG path and include `noopen`. The terminal and JSON
reports give each interval, count and density. JSON also gives the curve
coordinates when requested.

- `histogram age, saving("age.svg") noopen`
- `histogram lnhwage, bins=20 density saving("log_wage.svg") noopen`
- `histogram visits, discrete kdensity saving("visits.svg") noopen`

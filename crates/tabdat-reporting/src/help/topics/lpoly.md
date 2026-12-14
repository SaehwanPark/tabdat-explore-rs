# lpoly

`lpoly y x, bwidth(h) kernel(epan2) generate(name) [degree(0|1) at(grid) se(name) slope(name) slopese(name) neighbors(name)]`

Fit a local mean or line using all current rows with finite x and y. Supply
a positive fixed bandwidth in x units. The Epanechnikov kernel gives positive
weight only within h of the evaluation point. Equal x values receive equal
weight. No automatic bandwidth selection, interpolation or graph is applied.

```text
lpoly wage years, bwidth(3) kernel(epan2) degree(1) generate(fit) se(uncertainty) slope(change) slopese(change_se) neighbors(used)
line fit years, saving("wage.svg") noopen
```

- `degree(0)` is the default local constant fit. `degree(1)` fits a local
  line centered at the evaluation point. `generate` (alias `gen`) stores
  its fitted level. `slope` and `slopese` require a line. Request `slope`
  when requesting its SE. The slope uses the original predictor units.
- By default evaluate at every finite x, including rows with missing y.
  `at(grid)` instead evaluates at every finite grid value, even on rows
  with missing x. Grids can be unsorted and repeated.
- `neighbors` counts strictly positive weights. No neighbors or a deficient
  local design gives a NULL fit. Missing or nonfinite locations give NULL
  in all outputs. With no residual degrees of freedom the fit has NULL SEs.
- `se` and `slopese` are pointwise HC1 standard errors with local N/(N−p)
  and p equal to one or two. They assume independent rows and fixed design
  and bandwidth. They omit smoothing bias and bandwidth selection.
- Up to 50,000 current rows and 25 million finite training row and distinct
  grid value pairs. Requires at least one usable pair of x and y and one
  finite evaluation point. A name collision or arithmetic failure leaves
  the data unchanged. The command keeps the previous model.

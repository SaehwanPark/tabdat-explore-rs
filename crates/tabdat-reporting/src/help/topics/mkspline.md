# mkspline

`mkspline stub = variable, cubic knots(values)`

Generate a restricted cubic spline basis for a numeric column. Supply 3 to 32
strictly increasing finite knots, including both boundary knots, separated by
spaces. They use the source variable's units. Specify the same knots in every
sample you want to compare.

```text
mkspline grade = educatn, cubic knots(8 10 12 14 16)
regress lnhwage grade1 grade2 grade3 grade4, robust
test grade2 grade3 grade4
predict curve, xb interval
```

K knots generate K−1 DOUBLE columns. The first copies the numeric source on
the double-precision scale. Each remaining column is a restricted truncated
cubic power divided by the squared distance between the outer knots. The fitted
function has linear tails. Include the first column once. Test the nonlinear
columns jointly to assess a departure from a straight line. The command itself
does not estimate a model. Unsupported designs can still be singular at fit time.

NULL or nonfinite inputs give NULL in every output. A name conflict, invalid
knots, unrepresentable result or more than 2,000,000 generated cells stops
publication. The active rows, labels, order and prior fit are preserved.
The columns are materialized. If the source changes, drop and regenerate the
basis with the same stub and knot list before scoring the new rows.
No automatic knot selection, sample quantiles, weights or smoothing penalties
are applied.

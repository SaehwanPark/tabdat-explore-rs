# cvelasticnet

`cvelasticnet linear y x1 x2 [, cv(k) l1_ratio(r1 r2 ...) noconstant]`

Choose a mix and penalty for elastic net on complete, finite rows. Use one or
more distinct numeric predictors in their supplied units. An intercept
is included and unpenalized unless you specify `noconstant`.

Supply one or up to 16 ratios in [0,1]. The default search tries
0.1, 0.5, 0.7, 0.9, 0.95, 0.99 and 1 in this order. Each ratio uses the
same eight penalties. At ratio zero the equivalent Ridge penalty is
alpha times the training count.

- `cv(5)` is the default. Use 2 to 20 folds, at most the complete row count.
  Shuffled rows (PCG64, seed 42) are shared by all candidates. Earlier
  folds get one extra row when necessary. Center on training rows only.
- Try alpha 0.0001, 0.001, 0.01, 0.1, 1, 10, 100 and 1000. Take the first
  minimum of the equally weighted fold MSEs. Failed fits stop the search.
- Save the grid and fold errors under `artifacts/` in the current directory.
  Repeated runs use numbered filenames. A write failure clears the fit.
- `predict fitted, xb` and `predict e, residuals` use the full-sample refit.
  Use a separate test set to evaluate the selected model. These folds
  shuffle individual rows, so they do not preserve clusters or time order.

```text
cvelasticnet linear wage educ exper, cv(5) l1_ratio(0.1 0.5 0.9)
predict fitted
```

See `help elasticnet`, `help predict` and `examples/mma16p3selection/cv.md`.

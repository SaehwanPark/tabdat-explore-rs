# condition

Measure near dependencies before fitting or on an existing linear fit.

```
condition age income health if selected == 1
condition x z, noconstant
regress y i.region##c.age, wls(precision)
estat condition
```

`condition varlist [if expr] [, noconstant]` reads distinct numeric columns
in the requested order. It keeps rows with a true predicate and finite values
in every column, adding `intercept` first by default. Values are converted to
double precision. Very large adjacent integers can coincide at that precision.

`estat condition` uses the actual retained design, intercept choice, sample
and weights of OLS, WLS, diagonal GLS or 2SLS. This includes expanded terms.
A later edit to the data does not enter that matrix. WLS uses the square
roots of the precision weights and GLS the inverse square roots of the supplied
variances. For 2SLS the matrix is structural X, before projection. For
instrument relevance see `estat firststage`.

Each column is scaled to unit Euclidean length without centering. Read down the
table from the largest squared singular value to the smallest. An index divides
the largest singular value by that component's singular value. A large index
with large variance shares for several coefficients suggests which columns
may be involved. The terminal shows shares at least 0.5 to save space. This
display choice has no significance level. The shares describe the inverse
scaled cross-product, even after robust or clustered fits.

JSON includes every component, the parameter-by-component variance shares,
the source and zero-based sample positions. Singular values at or below
`N * epsilon * largest` have null indices. A deficient design has a null
condition number. Shares are null for rank deficiency or a tie within the
same tolerance. A zero column cannot be normalized.

Use 2 to 64 columns including the constant, at least as many complete rows as
columns and at most 100,000 complete rows. The computation stops after 60
sweeps or 200 million row and column-pair visits. Both commands are read-only.

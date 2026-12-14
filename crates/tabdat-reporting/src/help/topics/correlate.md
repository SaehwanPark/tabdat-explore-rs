# correlate

Compute a Pearson correlation matrix or sample covariance matrix. `corr`
is a short form. Specify 2 to 64 distinct numeric columns in display order.

```text
correlate MED fitted DMED probability
corr LNMED fitted_log MED fitted_positive if MED > 0
correlate income spending if year == 2, covariance
```

The optional `if` keeps only true rows. False and NULL do not qualify.
Every entry uses the **same rows**. Exclude a row if any requested
column is NULL or nonfinite. Missing values in unused columns do not
matter. At least two complete observations must remain. In contrast,
`summarize` can have different counts for different columns.

Pearson correlation divides a centered cross-product by the two centered
column norms. A constant column has undefined correlations, including
with itself. They appear as `.` in text and `null` in JSON. The covariance
option divides centered cross-products by N − 1 and gives zero for a
constant column. The displayed df is this denominator. This command
does not test for independence or adjust for clustering.

The terminal shows the lower triangle in blocks. The JSON result has
the full symmetric matrix, variable names, sample counts and df.
The limit is 200,000,000 for complete rows times the squared column count.
No data, labels or retained estimates change. Weights and pairwise
deletion are unavailable.

# MMA 5.9.2–3 companion comparison of NLS under a Gaussian working density.
use nls.csv
isid source_row
sql """
SELECT CASE WHEN count(*) BETWEEN 3 AND 10000 AND min(source_row)=1
  AND max(source_row)=count(*) AND count(*) FILTER (
    WHERE source_row=floor(source_row) AND isfinite(x) AND isfinite(y) AND y>0
  )=count(*) AND stddev_samp(x)>0 THEN count(*)
  ELSE error('expected dense IDs, positive y and finite varying x') END AS n
FROM active
"""
nl y = exp(-a-b*x), params(a b) start(1 0)
estimates store ordinary
nl y = exp(-a-b*x), params(a b) start(1 0) robust
estimates store hc1
nl y = exp(-a-b*x), params(a b) start(1 0) gaussian
estimates store bnlsbymle
nl y = exp(-a-b*x), params(a b) start(1 0) gaussian robust
estimates store bnlsbymlerobust
estimates table ordinary hc1 bnlsbymle bnlsbymlerobust
predict mu, mean
predict residual, residuals
export gaussian_predictions.csv

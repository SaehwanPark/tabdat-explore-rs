# MMA §16.9.3, p. 565. Start with the original simulated precision.
run simulation.td
sort lnwage source_row
tobit ycens lnwage, ll(0)
predict gaussian_index, xb
predict gaussian_mean, mean
# Keep boundary ties in the first comparison. Restart the same stream
# for the strict-positive sensitivity and keep both sets of predictions.
clad ycens lnwage, ll(0) seed(10101) reps(100)
predict keep_index, xb
predict keep_median, median
clad ycens lnwage, ll(0) seed(10101) reps(100) dropboundary
predict positive_index, xb
predict positive_median, median
sql """
SELECT count(*) AS observations,
  sum(abs(ycens - keep_median) ORDER BY lnwage,source_row) AS keep_loss,
  sum(abs(ycens - positive_median) ORDER BY lnwage,source_row) AS positive_loss,
  count(*) FILTER (WHERE positive_median=0) AS zero_medians
FROM active
"""
export mma16_clad_predictions.csv

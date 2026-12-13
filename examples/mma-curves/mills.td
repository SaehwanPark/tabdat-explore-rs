# MMA equation 16.22 and corrected Figure 16.2. Keep descending source order.
use cutoff_grid.csv
sql """
SELECT CASE WHEN count(*)=1 AND count(*) FILTER (
  WHERE spacing>0 AND isfinite(spacing) AND tabdat_gauss_phi(-50*spacing)>0
) = 1 THEN min(spacing) ELSE error('expected one positive spacing with representable normal tails') END AS step
FROM active
"""
sql """
WITH grid AS (
  SELECT i, (50-i)*spacing AS c FROM active CROSS JOIN range(1,101) AS points(i)
), normal AS (
  SELECT *, tabdat_gauss_phi(c) AS cdf, exp(-0.5*c*c)/sqrt(2*pi()) AS density FROM grid
)
SELECT c, cdf, density, density/cdf AS mills FROM normal ORDER BY i
""" into cutoff_curves
label variable c "Cutoff c"
label variable cdf "Standard normal CDF"
label variable density "Standard normal density"
label variable mills "Inverse Mills ratio"
summarize c cdf density mills
line mills cdf density c, title("Conditional mean E[Z | Z > -c] and the standard normal") saving("figure_16_2.svg") noopen
export cutoff_curves.csv

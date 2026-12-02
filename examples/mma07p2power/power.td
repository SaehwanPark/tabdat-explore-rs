# Figure 7.1. Asymptotic power of the degree-one Wald test.
use power.csv
sql """
SELECT CASE WHEN count(*) = 201 AND count(DISTINCT noncentrality) = 201 AND count(*) FILTER (
  WHERE noncentrality BETWEEN 0.0 AND 20.0
    AND abs(noncentrality * 10.0 - round(noncentrality * 10.0)) <= 1e-12
    AND power01 BETWEEN 0.0 AND 1.0 AND power05 BETWEEN power01 AND 1.0
    AND power10 BETWEEN power05 AND 1.0
) = 201 THEN count(*) ELSE error('Wald power plot requires 201 grid points and three ordered probabilities') END AS grid_points
FROM active
"""
sql """
SELECT *, CASE WHEN noncentrality = 0.0 THEN power10 END AS rejection_probability
FROM active ORDER BY noncentrality
""" into wald_power_plot
label variable noncentrality "Noncentrality parameter"
label variable rejection_probability "Rejection probability"
label variable power10 "Test size 0.10"
label variable power05 "Test size 0.05"
label variable power01 "Test size 0.01"
scatter rejection_probability noncentrality, lines(power10 power05 power01) title("Asymptotic power of the Wald test") saving("figure_7_1.svg") noopen

# MMA section 9.3.3, supplementary kernel plots on a symmetric 251-point grid.
use kernel_grid.csv
sql """
SELECT CASE WHEN count(*)=1 AND count(*) FILTER (
  WHERE spacing>0 AND isfinite(spacing) AND isfinite((125*spacing)^2)
) = 1 THEN min(spacing) ELSE error('expected one finite positive kernel grid spacing') END AS step
FROM active
"""
sql """
WITH grid AS (
  SELECT i, i*spacing AS z FROM active CROSS JOIN range(-125,126) AS points(i)
), basis AS (
  SELECT *, abs(z)<1 AS inside, abs(z)<sqrt(5) AS wide, exp(-0.5*z*z)/sqrt(2*pi()) AS phi
  FROM grid
)
SELECT z, CAST(inside AS INTEGER) AS abszltone,
  CASE WHEN inside THEN 0.5 ELSE 0 END AS kuniform,
  CASE WHEN inside THEN 1-abs(z) ELSE 0 END AS ktriangular,
  CASE WHEN inside THEN 0.75*(1-z*z) ELSE 0 END AS kepanechnikov,
  CAST(wide AS INTEGER) AS abszltsqrtfive,
  CASE WHEN wide THEN 0.75*(1-z*z/5)/sqrt(5) ELSE 0 END AS kepanstata,
  CASE WHEN inside THEN (15/16)*(1-z*z)^2 ELSE 0 END AS kquartic,
  CASE WHEN inside THEN (35/32)*(1-z*z)^3 ELSE 0 END AS ktriweight,
  CASE WHEN inside THEN (70/81)*(1-abs(z)^3)^3 ELSE 0 END AS ktricubic,
  phi AS kgaussian, 0.5*(3-z*z)*phi AS k4thordergauss,
  CASE WHEN inside THEN (15/32)*(3-10*z*z+7*z^4) ELSE 0 END AS k4thorderquartic
FROM basis ORDER BY i
""" into kernel_curves
label variable z "Standardized distance"
label variable kuniform "Uniform"
label variable kepanechnikov "Epanechnikov, support (-1, 1)"
label variable kepanstata "Epanechnikov, unit variance"
label variable kgaussian "Gaussian"
label variable ktriangular "Triangular"
label variable kquartic "Quartic"
label variable ktriweight "Triweight"
label variable ktricubic "Tricube"
label variable k4thordergauss "Fourth-order Gaussian"
label variable k4thorderquartic "Fourth-order quartic"
line kuniform kepanechnikov kepanstata kgaussian z, title("Kernel shapes and support") saving("kernel_shapes.svg") noopen
line ktriangular kquartic ktriweight ktricubic z, title("Compact kernels on (-1, 1)") saving("kernel_compact.svg") noopen
line k4thordergauss k4thorderquartic z, title("Fourth-order kernels and negative weights") saving("kernel_fourth.svg") noopen
export kernel_curves.csv

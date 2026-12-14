# Reuse the five source-order figure exports. Keep their original stable fits.
use pooled_figure.csv
lowess lnhr lnwg, gen(fit08) bandwidth=0.8 tiebounds(lo08 hi08)
sql """
SELECT 'pooled' AS sample, COUNT(*) AS observations,
  MAX(abs(fit08-figure_lowess)) AS fit_difference, MAX(hi08-lo08) AS widest_range
FROM active
"""
export pooled_ties.csv

use between_figure.csv
lowess mean_lnhr mean_lnwg, gen(fit08) bandwidth=0.8 tiebounds(lo08 hi08)
sql """
SELECT 'between' AS sample, COUNT(*) AS observations,
  MAX(abs(fit08-figure_lowess)) AS fit_difference, MAX(hi08-lo08) AS widest_range
FROM active
"""
export between_ties.csv

use within_figure.csv
lowess within_lnhr within_lnwg, gen(fit08) bandwidth=0.8 tiebounds(lo08 hi08)
sql """
SELECT 'within' AS sample, COUNT(*) AS observations,
  MAX(abs(fit08-figure_lowess)) AS fit_difference, MAX(hi08-lo08) AS widest_range
FROM active
"""
export within_ties.csv

use fd_figure.csv
lowess dlnhr dlnwg, gen(fit08) bandwidth=0.8 tiebounds(lo08 hi08)
sql """
SELECT 'fd' AS sample, COUNT(*) AS observations,
  MAX(abs(fit08-figure_lowess)) AS fit_difference, MAX(hi08-lo08) AS widest_range
FROM active
"""
export fd_ties.csv

use figure_data.csv
lowess lpat logr, gen(fit08) bandwidth=0.8 tiebounds(lo08 hi08)
sql """
SELECT 'patents' AS sample, COUNT(*) AS observations,
  MAX(abs(fit08-figure_lowess)) AS fit_difference, MAX(hi08-lo08) AS widest_range
FROM active
"""
export patents_ties.csv

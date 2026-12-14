# Reproduce the companion variants first. Keep their full-sample scores fixed.
run matching.td
psmatch re78 treat p99, strata(5) comsup

# Rebuild strata *after* restricting support for the two Table 25.6 comparisons.
sql """
SELECT source_row, treat, re78, p02, p99 FROM active ORDER BY source_row
""" into fitted_scores

sql """
SELECT source_row, treat, re78, p02 FROM active
WHERE p02 BETWEEN (SELECT min(p02) FROM active WHERE treat=1)
  AND (SELECT max(p02) FROM active WHERE treat=1)
ORDER BY source_row
""" into dw02_range
psmatch re78 treat p02, strata(5) comsup
export dw02_range.csv

use fitted_scores
sql """
SELECT source_row, treat, re78, p99 FROM active
WHERE p99 BETWEEN (SELECT min(p99) FROM active WHERE treat=1)
  AND (SELECT max(p99) FROM active WHERE treat=1)
ORDER BY source_row
""" into dw99_range
psmatch re78 treat p99, strata(5) comsup
export dw99_range.csv

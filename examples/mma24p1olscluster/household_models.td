# Table 24.4. Keep the seven companion fits alongside the printed rho comparison.
run household_source.td
sql """
SELECT source_row, lnexp12m, age, sex, hhsize, farm, educ, lnhhexp, commune::BIGINT AS commune
FROM active ORDER BY source_row
""" into comparison_source
export vietnam.csv
run household_comparisons.td
run household_bp_lm.td
run household_hausman.td

# Squared correlations for the RE index at three levels.
sql """
WITH means AS (
  SELECT *, avg(lnexp12m) OVER w AS ybar, avg(re_xb) OVER w AS xbbar
  FROM active WINDOW w AS (PARTITION BY commune ORDER BY source_row
    ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING)
), between_units AS (
  SELECT DISTINCT commune, ybar, xbbar FROM means
)
SELECT count(*) AS households, count(DISTINCT commune) AS communes,
  pow(corr(lnexp12m,re_xb ORDER BY source_row),2) AS overall_r2,
  pow(corr(lnexp12m-ybar,re_xb-xbbar ORDER BY source_row),2) AS within_r2,
  (SELECT pow(corr(ybar,xbbar ORDER BY commune),2) FROM between_units) AS between_r2
FROM means
""" into re_correlations
head 1
export re_correlations.csv

# Hold the book's rho fixed. The last-commune omission is a sensitivity check.
use comparison_source
sql """
SELECT * FROM active WHERE lnexp12m IS NOT NULL ORDER BY source_row
""" into observed
sql """
WITH groups AS (SELECT commune, count(*) AS n, max(source_row) AS last_row
  FROM active GROUP BY commune)
SELECT sum(n) AS all_n, arg_max(commune,last_row) AS final_commune,
  arg_max(n,last_row) AS final_n, sum(n)-arg_max(n,last_row) AS remaining_n,
  count(*) FILTER (WHERE n=(SELECT arg_max(n,last_row) FROM groups)) AS same_size_communes
FROM groups
"""
sql """
SELECT * FROM active WHERE commune<>(SELECT arg_max(commune,source_row) FROM active)
ORDER BY source_row
""" into earlier_communes
run household_quasi.td
estimates store rho12_earlier
export earlier_quasi.csv

use observed
run household_quasi.td
estimates store rho12_all
estimates table rho12_earlier rho12_all
export all_quasi.csv
use observed
estimates table household_iid household_hc1 household_cluster pa fe refgls remle

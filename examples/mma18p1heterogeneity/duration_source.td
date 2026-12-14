# Preserve spell order and promote the original numeric values before products.
use ema1996.dta
sql """
SELECT row_number() OVER () AS source_row, CAST(COLUMNS(*) AS DOUBLE)
FROM active
""" into duration_source
isid source_row
sql """
SELECT CASE WHEN COUNT(*) NOT BETWEEN 44 AND 10000 OR COUNT(*) FILTER (WHERE NOT COALESCE(
  typeof(source_row) = 'BIGINT' AND source_row > 0 AND isfinite(spell) AND spell > 0
  AND censor1 IN (0,1) AND censor2 IN (0,1) AND censor3 IN (0,1) AND censor4 IN (0,1)
  AND censor1 + censor2 + censor3 + censor4 <= 1 AND ui IN (0,1)
  AND list_bool_and(list_transform(list_value(
    reprate, disrate, logwage, tenure, slack, abolpos, explose, stateur,
    houshead, married, female, child, ychild, nonwhite, age, schlt12, schgt12,
    smsa, bluecoll, mining, constr, transp, trade, fire, services, pubadmin,
    year85, year87, year89, midatl, encen, wncen, southatl, escen, wscen,
    mountain, pacific
  ), x -> x IS NOT NULL AND isfinite(x))), FALSE)) > 0
  OR SUM(censor1) < 1
  THEN error('Duration models need positive complete spell times, the full finite design and valid event indicators')
  ELSE COUNT(*) END AS spells,
  SUM(censor1) AS full_time_events, SUM(censor2) AS part_time_events,
  SUM(censor3) AS unknown_job_events, SUM(censor4) AS still_jobless,
  COUNT(*) FILTER (WHERE censor1 + censor2 + censor3 + censor4 = 0) AS uncoded_status,
  SUM(spell) AS intervals_at_risk
FROM active
"""
sql """
SELECT *, reprate * ui AS rr_ui, disrate * ui AS dr_ui, ln(spell) AS log_spell FROM active ORDER BY source_row
""" into duration_design

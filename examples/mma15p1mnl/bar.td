# Compare observed modes with the most probable mode in each fitted row.
use Nldata.csv
isid source_row
sql """
SELECT CASE WHEN count(*)=1182 AND min(source_row)=1 AND max(source_row)=1182
  AND count(DISTINCT mode)=4
  AND count(*) FILTER (WHERE mode IN (1,2,3,4) AND isfinite(income)
    AND source_row=floor(source_row))=count(*)
  THEN count(*) ELSE error('expected complete fishing sample') END AS n FROM active
"""
generate ydiv1000 = income/1000
mlogit mode ydiv1000, baseoutcome(1)
predict p1, pr outcome(1)
predict p2, pr outcome(2)
predict p3, pr outcome(3)
predict p4, pr outcome(4)
sql """
WITH scores AS (
  SELECT source_row,mode,CASE greatest(p1,p2,p3,p4)
    WHEN p1 THEN 1 WHEN p2 THEN 2 WHEN p3 THEN 3 WHEN p4 THEN 4 END AS modal
  FROM active
  WHERE p1 IS NOT NULL AND p2 IS NOT NULL AND p3 IS NOT NULL AND p4 IS NOT NULL
)
SELECT source_row,
  CASE mode WHEN 1 THEN 'Beach' WHEN 2 THEN 'Pier'
    WHEN 3 THEN 'Private boat' WHEN 4 THEN 'Charter' END AS observed,
  CASE modal WHEN 1 THEN 'Beach' WHEN 2 THEN 'Pier'
    WHEN 3 THEN 'Private boat' WHEN 4 THEN 'Charter' END AS classified,
  (mode=modal)::INTEGER AS hit
FROM scores ORDER BY source_row
""" into choices
sql """
SELECT CASE WHEN count(*)=1182 AND count(hit)=1182
  THEN count(*) ELSE error('incomplete predictions') END AS n FROM active
"""
label variable observed "Fishing mode chosen by each angler"
label variable classified "Most probable mode from the income-only model"
bar observed, saving("observed.svg") noopen
bar classified, saving("classified.svg") noopen
tabulate observed classified
summarize hit
export choices.csv

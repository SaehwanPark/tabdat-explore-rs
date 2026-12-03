use Nldata.csv
isid source_row
sql """SELECT source_row,mode,CAST(CAST(CAST(income AS FLOAT) AS DOUBLE)/1000.0 AS FLOAT) AS ydiv1000
  FROM active ORDER BY source_row""" into baseline
mlogit mode ydiv1000, baseoutcome(1)
predict p1, pr outcome(1)
predict p2, pr outcome(2)
predict p3, pr outcome(3)
predict p4, pr outcome(4)
sql """SELECT *, ydiv1000 AS income_before,
  CAST(CAST(ydiv1000 AS DOUBLE) + 0.0001 AS FLOAT) AS income_after
  FROM active ORDER BY source_row""" into change_points
replace ydiv1000 = income_after
predict new1, pr outcome(1)
predict new2, pr outcome(2)
predict new3, pr outcome(3)
predict new4, pr outcome(4)
sql """SELECT source_row,mode,income_before::DOUBLE AS income_before,income_after::DOUBLE AS income_after,
  CAST(10000*(CAST(p_new AS FLOAT)::DOUBLE-CAST(p_old AS FLOAT)::DOUBLE) AS FLOAT)::DOUBLE AS difference,
  category, p_old, p_new
FROM active
CROSS JOIN LATERAL (VALUES (1,p1,new1),(2,p2,new2),(3,p3,new3),(4,p4,new4)) AS points(category,p_old,p_new)
ORDER BY source_row,category""" into forward_fishing
export fishing_forward_rows.csv
sql """SELECT category,count(*) AS count,avg(difference ORDER BY source_row) AS mean,
  stddev_samp(difference ORDER BY source_row) AS std_dev,min(difference) AS minimum,max(difference) AS maximum
FROM active GROUP BY category ORDER BY category""" into forward_summary
head 4
export fishing_forward_summary.csv
use change_points
keep if mode <= 2
mlogit mode income_after, baseoutcome(2)

# Additional PSID neighborhood regressions from the Chapter 9 companion.
run prepare.td
lowess lnhwage educatn, gen(lowess_30) bandwidth=0.3
lowess lnhwage educatn, gen(lowess_50) bandwidth=0.5
sql """
WITH ranked AS (
  SELECT *, row_number() OVER ordered AS rank_index, COUNT(*) OVER () AS n
  FROM active WINDOW ordered AS (ORDER BY educatn,source_row)
), radii AS (
  SELECT *,floor((n*0.3-0.5)/2)::BIGINT AS radius
  FROM ranked
), means AS (
  SELECT i.source_row,AVG(j.lnhwage) AS running_mean,COUNT(*) AS neighbors
  FROM radii i JOIN ranked j ON abs(j.rank_index-i.rank_index)<=i.radius
  GROUP BY i.source_row
)
SELECT r.source_row,r.educatn,r.lnhwage,r.rank_index,m.neighbors,m.running_mean,
  CASE WHEN m.neighbors=2*r.radius+1 THEN m.running_mean END AS full_window_mean,
  r.lowess_30,r.lowess_50
FROM radii r JOIN means m USING (source_row)
ORDER BY r.source_row
""" into neighborhoods
export psid_neighborhoods.csv
label variable educatn "Years of schooling"
label variable lnhwage "Log hourly wage"
label variable running_mean "Centered running mean"
label variable lowess_30 "LOWESS, span 0.3"
scatter lnhwage educatn, lines(running_mean lowess_30) title("Centered Neighborhoods of PSID Log Wages") saving("psid_neighborhoods.svg") noopen

use psid_sample
sql """
WITH bounds AS (
  SELECT MIN(educatn) AS lower,MAX(educatn) AS upper FROM active
), grid AS (
  SELECT r.range AS grid_index,lower+(upper-lower)*r.range/99.0 AS education_grid
  FROM bounds CROSS JOIN range(100) r
), weights AS (
  SELECT grid_index,education_grid,lnhwage,
    CASE WHEN abs(educatn-education_grid)<3
      THEN 0.75*(1-pow((educatn-education_grid)/3,2))
      ELSE 0.0 END AS weight
  FROM grid CROSS JOIN active
)
SELECT grid_index,education_grid,COUNT(*) FILTER (WHERE weight>0) AS neighbors,
  SUM(weight) AS weight_sum,SUM(weight*lnhwage)/NULLIF(SUM(weight),0) AS local_mean
FROM weights GROUP BY grid_index,education_grid ORDER BY grid_index
""" into kernel_regression
export psid_kernel_regression.csv
label variable education_grid "Years of schooling"
label variable local_mean "Epanechnikov local mean"
scatter local_mean education_grid, lines(local_mean) title("Kernel Regression of PSID Log Wages") saving("psid_kernel_regression.svg") noopen

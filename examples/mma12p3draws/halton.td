# Figure 12.1. Normal quantiles of two Halton coordinates and three seeded samples.
use halton_design.csv
sql """
SELECT CASE WHEN count(*)=1 AND count(*) FILTER (WHERE
       regexp_full_match(first_index::VARCHAR,'[1-9][0-9]*')
       AND try_cast(first_index AS BIGINT) BETWEEN 1 AND 1000000
       AND regexp_full_match(seed::VARCHAR,'[1-9][0-9]*')
       AND try_cast(seed AS BIGINT) BETWEEN 1 AND 2147483646)=1
  THEN min(try_cast(first_index AS BIGINT))
  ELSE error('expected one integer first_index in 1..1000000 and seed in 1..2147483646')
  END AS first_index, min(try_cast(seed AS BIGINT)) AS seed
FROM active
""" into design

# Reverse the base-2 and base-3 digits as integers before dividing once.
# Pair consecutive Park-Miller states for each pseudorandom point.
sql """
WITH RECURSIVE digits(i,base,remaining,numerator,denominator) AS (
  SELECT i,base,first_index+i-1,0::BIGINT,1::BIGINT
  FROM active CROSS JOIN range(1,101) AS r(i)
  CROSS JOIN (VALUES (2),(3)) AS bases(base)
  UNION ALL
  SELECT i,base,remaining//base,numerator*base+remaining%base,denominator*base
  FROM digits WHERE remaining>0
), halton AS (
  SELECT i,max(numerator/denominator) FILTER (WHERE base=2) AS u1,
         max(numerator/denominator) FILTER (WHERE base=3) AS u2
  FROM digits WHERE remaining=0 GROUP BY i
), states(k,state) AS (
  SELECT 0,seed FROM active
  UNION ALL
  SELECT k+1,(16807*state)%2147483647 FROM states WHERE k<600
), pairs AS (
  SELECT (k-1)//2 AS j,state/2147483647.0 AS u,k%2=1 AS first_coordinate
  FROM states WHERE k>0
), pseudorandom AS (
  SELECT CASE WHEN j<100 THEN 1 WHEN j<200 THEN 3 ELSE 4 END AS panel,
       j+1 AS stream_pair,j%100+1 AS i,
       max(u) FILTER (WHERE first_coordinate) AS u1,
       max(u) FILTER (WHERE NOT first_coordinate) AS u2
  FROM pairs GROUP BY j
), draws AS (
  SELECT panel,'pseudo' AS method,stream_pair AS draw_index,i,u1,u2,seed FROM pseudorandom CROSS JOIN active
  UNION ALL
  SELECT 2,'halton',first_index+i-1,i,u1,u2,NULL FROM halton CROSS JOIN active
)
SELECT panel,method,draw_index,i,seed,u1,u2,
       tabdat_gauss_quantile(u1) AS z1,tabdat_gauss_quantile(u2) AS z2
FROM draws ORDER BY panel,i
""" into normal_draws
isid panel i
export normal_draws.csv

# Centered discrepancy in the unit square. Include all ordered pairs and diagonal terms.
sql """
WITH counts AS (
  SELECT panel,floor(10*u1),floor(10*u2),count(*) AS occupants
  FROM active GROUP BY 1,2,3
), occupancy AS (
  SELECT panel,100-count(*) AS empty_cells,max(occupants) AS max_occupancy
  FROM counts GROUP BY panel
), points AS (
  SELECT *,abs(u1-0.5) AS a,abs(u2-0.5) AS b FROM active
), summaries AS (
  SELECT panel,method,count(*) AS n,avg(z1 ORDER BY i) AS mean_z1,avg(z2 ORDER BY i) AS mean_z2,
         stddev_samp(z1 ORDER BY i) AS sd_z1,stddev_samp(z2 ORDER BY i) AS sd_z2,
         corr(z1,z2 ORDER BY i) AS correlation,
         avg((1+(a-a*a)/2)*(1+(b-b*b)/2) ORDER BY i) AS one_term
  FROM points GROUP BY panel,method
), product AS (
  SELECT p.panel,avg((1+(p.a+q.a-abs(p.u1-q.u1))/2)*(1+(p.b+q.b-abs(p.u2-q.u2))/2)
                     ORDER BY p.i,q.i) AS pair_term
  FROM points p JOIN points q USING(panel) GROUP BY p.panel
)
SELECT panel,method,n,mean_z1,mean_z2,sd_z1,sd_z2,correlation,empty_cells,max_occupancy,
       (13.0/12)^2-2*one_term+pair_term AS centered_discrepancy
FROM summaries JOIN occupancy USING(panel) JOIN product USING(panel) ORDER BY panel
""" into coverage
head 4
export coverage.csv

# Four rows per panel extend the reference lines to a common scale.
use normal_draws
sql """
WITH span AS (
  SELECT greatest(4,ceil(max(greatest(abs(z1),abs(z2))))) AS r FROM active
), guides AS (
  SELECT panel,100+j AS i,CASE j WHEN 1 THEN -r WHEN 4 THEN r ELSE 0 END AS z2,
         NULL AS z1,0 AS horizontal,CASE j WHEN 2 THEN -r WHEN 3 THEN r END AS vertical
  FROM span CROSS JOIN range(1,5) AS panels(panel) CROSS JOIN range(1,5) AS ends(j)
)
SELECT panel,i,z2,z1,0 AS horizontal,NULL AS vertical FROM active
UNION ALL SELECT * FROM guides ORDER BY panel,i
""" into plot_data

use plot_data
sql """SELECT * FROM active WHERE panel=1 ORDER BY i""" into panel1
label variable z1 "First normal coordinate"
label variable z2 "Second normal coordinate"
label variable horizontal "First coordinate = 0"
label variable vertical "Second coordinate = 0"
scatter z1 z2, lines(horizontal vertical) title("Panel 1   Pseudorandom normal draws") saving("figure_12_1_panel1.svg") noopen

use plot_data
sql """SELECT * FROM active WHERE panel=2 ORDER BY i""" into panel2
label variable z1 "First normal coordinate"
label variable z2 "Second normal coordinate"
label variable horizontal "First coordinate = 0"
label variable vertical "Second coordinate = 0"
scatter z1 z2, lines(horizontal vertical) title("Panel 2   Halton draws in bases 2 and 3") saving("figure_12_1_panel2.svg") noopen

use plot_data
sql """SELECT * FROM active WHERE panel=3 ORDER BY i""" into panel3
label variable z1 "First normal coordinate"
label variable z2 "Second normal coordinate"
label variable horizontal "First coordinate = 0"
label variable vertical "Second coordinate = 0"
scatter z1 z2, lines(horizontal vertical) title("Panel 3   Pseudorandom normal draws") saving("figure_12_1_panel3.svg") noopen

use plot_data
sql """SELECT * FROM active WHERE panel=4 ORDER BY i""" into panel4
label variable z1 "First normal coordinate"
label variable z2 "Second normal coordinate"
label variable horizontal "First coordinate = 0"
label variable vertical "Second coordinate = 0"
scatter z1 z2, lines(horizontal vertical) title("Panel 4   Pseudorandom normal draws") saving("figure_12_1_panel4.svg") noopen

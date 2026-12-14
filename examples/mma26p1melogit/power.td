# Table 26.2. The headings and text give different grids. Keep both.
use power_design.csv
sql """
SELECT CASE WHEN count(*)=1 AND count(*) FILTER (WHERE
       regexp_full_match(seed::VARCHAR,'[1-9][0-9]*')
       AND try_cast(seed AS BIGINT) BETWEEN 1 AND 2147483646
       AND regexp_full_match(observations::VARCHAR,'[1-9][0-9]*')
       AND try_cast(observations AS BIGINT) BETWEEN 10 AND 1000
       AND regexp_full_match(replications::VARCHAR,'[1-9][0-9]*')
       AND try_cast(replications AS BIGINT) BETWEEN 2 AND 100)=1
  THEN min(try_cast(seed AS BIGINT))
  ELSE error('expected one integer seed in 1..2147483646, observations in 10..1000 and replications in 2..100')
  END AS seed,min(try_cast(observations AS BIGINT)) AS n,min(try_cast(replications AS BIGINT)) AS m
FROM active
""" into design

# Each row takes four consecutive Park-Miller states. Jump directly to
# its first state by modular exponentiation, keeping all products in BIGINT.
sql """
WITH RECURSIVE jump(id,power_left,factor,state) AS (
  SELECT id,4*id+1,16807::BIGINT,seed FROM active,range(n*m) q(id)
  UNION ALL
  SELECT id,power_left//2,(factor*factor)%2147483647,
         CASE WHEN power_left%2=1 THEN (state*factor)%2147483647 ELSE state END
  FROM jump WHERE power_left>0
), states AS (
  SELECT id,state AS s1,(state*16807)%2147483647 AS s2 FROM jump WHERE power_left=0
), last_pair AS (
  SELECT *,(s2*16807)%2147483647 AS s3,(s2*282475249)%2147483647 AS s4 FROM states
)
SELECT seed,id//n+1 AS replicate,id%n+1 AS row_id,s1/2147483647.0 AS uniform_x,
       10+0.01*tabdat_gauss_quantile(s2/2147483647.0) AS multiplier,
       tabdat_gauss_quantile(s3/2147483647.0) AS noise_x,
       tabdat_gauss_quantile(s4/2147483647.0) AS noise_y
FROM last_pair CROSS JOIN active ORDER BY replicate,row_id
""" into shocks
isid replicate row_id

# Main design keeps x* uniform on (100,101). The alternative changes its
# variance at constant mean and fixed predictor measurement variance 1/12.
sql """
WITH grids(grid,ratio) AS (VALUES
  ('baseline',0),('heading',0.00025),('heading',0.0025),('heading',0.025),
  ('heading',0.25),('heading',2.5),('heading',25),
  ('text',0.001),('text',0.01),('text',0.1),('text',1),('text',5),
  ('text',10),('text',50),('text',100),('text',1000),('text',5000)
), scenarios AS (
  SELECT grid,ratio::DOUBLE AS r,'fixed' AS signal,1.0::DOUBLE AS width_x,sqrt(ratio/12) AS sd_x FROM grids
  UNION ALL
  SELECT grid,ratio::DOUBLE,'varying',1/sqrt(ratio),sqrt(1.0/12) FROM grids WHERE grid='text'
), latent AS (
  SELECT *,100.5+(uniform_x-0.5)*width_x AS true_x FROM active CROSS JOIN scenarios
), measured AS (
  SELECT *,true_x+sd_x*noise_x AS x,4*true_x^0.4*multiplier AS true_y FROM latent
), logged AS (
  SELECT seed,replicate,row_id,grid,signal,r,sd_y,ln(true_x/100) AS lx0,
         CASE WHEN x>0 THEN ln(x/100) ELSE error('nonpositive measured predictor') END AS lx,
         CASE WHEN true_y+sd_y*noise_y>0 THEN ln((true_y+sd_y*noise_y)/250)
              ELSE error('nonpositive measured response') END AS ly
  FROM measured CROSS JOIN (VALUES (0.0),(0.25)) sy(sd_y)
), fits AS (
  SELECT seed,replicate,grid,signal,r,sd_y,count(*) AS observations,
         regr_slope(ly,lx ORDER BY row_id) AS slope,
         regr_slope(ly,lx0 ORDER BY row_id) AS latent_slope,
         ln(100)+avg(lx ORDER BY row_id) AS mean_lnx,
         ln(250)+avg(ly ORDER BY row_id) AS mean_lny
  FROM logged GROUP BY seed,replicate,grid,signal,r,sd_y
)
SELECT seed,replicate,grid,signal,r AS ratio,sd_y,observations,mean_lny-slope*mean_lnx AS intercept,
       slope,latent_slope,slope-latent_slope AS paired_change
FROM fits ORDER BY replicate,signal,r,sd_y
""" into power_fits
isid replicate signal ratio sd_y
sql """
SELECT CASE WHEN count(*) FILTER (WHERE isfinite(intercept) AND isfinite(slope)
            AND isfinite(latent_slope) AND isfinite(paired_change))=count(*)
       THEN count(*) ELSE error('unresolved power model fit') END AS fits FROM active
"""
export power_fits.csv

sql """
SELECT seed,grid,signal,ratio,sd_y,observations,count(*) AS replications,
       avg(intercept ORDER BY replicate) AS mean_intercept,
       avg(slope ORDER BY replicate) AS mean_slope,
       stddev_samp(slope ORDER BY replicate)/sqrt(count(*)) AS slope_mcse,
       avg(latent_slope ORDER BY replicate) AS mean_latent_slope,
       avg(paired_change ORDER BY replicate) AS mean_change,
       stddev_samp(paired_change ORDER BY replicate)/sqrt(count(*)) AS change_mcse,
       0.4/(1+ratio) AS linear_reference
FROM active GROUP BY seed,grid,signal,ratio,sd_y,observations ORDER BY signal,ratio,sd_y
""" into power_summary
export power_summary.csv

use shocks
export power_shocks.csv

# MMA Chapter 27. Replay the two seeds in the posted Stata programs.
use replay_seeds.csv
isid seed
sql """
SELECT CASE WHEN count(*)=2 AND count(*) FILTER (WHERE seed IN (123,1234))=2
  THEN count(*) ELSE error('expected the two published seeds 123 and 1234') END AS streams
FROM active
"""
# The historical 32-bit generator advances 100 times before a nondefault seed's first draw.
sql """
WITH RECURSIVE states(seed,i,x,y,z,w) AS (
  SELECT seed::BIGINT,0,seed::BIGINT,521288629::BIGINT,362436069::BIGINT,2262615::BIGINT
  FROM active
  UNION ALL
  SELECT seed,i+1,(69069*x+1234567) & 4294967295,
         xor(y2,(y2<<5) & 4294967295),
         65184*(z & 65535)+(z>>16),63663*(w & 65535)+(w>>16)
  FROM (
    SELECT *,xor(y1,y1>>17) AS y2 FROM (
      SELECT *,xor(y,(y<<13) & 4294967295) AS y1 FROM states
      WHERE i<CASE WHEN seed=123 THEN 6100 ELSE 4100 END
    )
  )
)
SELECT seed,i-100 AS draw_index,((x+y+z+(w<<16)) & 4294967295)/4294967296.0 AS u
FROM states WHERE i>100 ORDER BY seed,draw_index
""" into uniforms
isid seed draw_index
sql """
SELECT CASE WHEN count(*)=10000 AND min(u)>0 AND max(u)<1 THEN count(*)
  ELSE error('invalid simulation stream') END AS draws FROM active
"""
# Each block is 1,000 draws. Keep the two masks in separate blocks per outcome.
sql """
WITH blocks AS (
  SELECT seed,(draw_index-1)//1000+1 AS chunk,(draw_index-1)%1000+1 AS source_row,u FROM active
), inputs AS (
  SELECT source_row,
    max(u) FILTER (WHERE seed=123 AND chunk=1) AS a,
    max(u) FILTER (WHERE seed=123 AND chunk=2) AS b,
    max(u) FILTER (WHERE seed=123 AND chunk=3) AS v,
    max(u) FILTER (WHERE seed=123 AND chunk=4) AS logit_1,
    max(u) FILTER (WHERE seed=123 AND chunk=6) AS logit_2,
    max(u) FILTER (WHERE seed=1234 AND chunk=1) AS e,
    max(u) FILTER (WHERE seed=1234 AND chunk=2) AS linear_1,
    max(u) FILTER (WHERE seed=1234 AND chunk=4) AS linear_2
  FROM blocks GROUP BY source_row
), draws AS (
  SELECT source_row,tabdat_gauss_quantile(a)::FLOAT::DOUBLE AS x1,
         tabdat_gauss_quantile(b)::FLOAT::DOUBLE AS z,
         (sqrt(10)*tabdat_gauss_quantile(e)::FLOAT::DOUBLE)::FLOAT::DOUBLE AS u_linear,
         (sqrt(pi()^2/3)*ln(v/(1-v)))::FLOAT::DOUBLE AS u_logit,
         row_number() OVER (ORDER BY linear_1,source_row) AS l1,
         row_number() OVER (ORDER BY linear_2,source_row) AS l2,
         row_number() OVER (ORDER BY logit_1,source_row) AS b1,
         row_number() OVER (ORDER BY logit_2,source_row) AS b2
  FROM inputs
), paired AS (
  SELECT *, (rho*x1+sqrt(1-rho*rho)*z)::FLOAT::DOUBLE AS x2
  FROM draws CROSS JOIN (VALUES (1,0.64,900),(2,0.64,750),(3,0.36,900),(4,0.36,750))
    AS cases(case_id,rho,observed)
), masked AS (
  SELECT case_id,source_row,rho,observed,x1,x2,u_linear,u_logit,
         (1+x1+x2+u_linear)::FLOAT::DOUBLE AS y,
         ((1+x1+x2+u_logit)::FLOAT<=0)::INTEGER AS event,
         CASE WHEN l1<=observed THEN x1 END AS linear_x1,
         CASE WHEN l2<=observed THEN x2 END AS linear_x2,
         CASE WHEN b1<=observed THEN x1 END AS logit_x1,
         CASE WHEN b2<=observed THEN x2 END AS logit_x2
  FROM paired
)
SELECT *,
       coalesce(linear_x1,(avg(linear_x1) OVER w)::FLOAT::DOUBLE) AS linear_fill1,
       coalesce(linear_x2,(avg(linear_x2) OVER w)::FLOAT::DOUBLE) AS linear_fill2,
       coalesce(logit_x1,(avg(logit_x1) OVER w)::FLOAT::DOUBLE) AS logit_fill1,
       coalesce(logit_x2,(avg(logit_x2) OVER w)::FLOAT::DOUBLE) AS logit_fill2
FROM masked WINDOW w AS (PARTITION BY case_id ORDER BY source_row
  ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING)
ORDER BY case_id,source_row
""" into complete_designs
isid case_id source_row
sql """
SELECT case_id,rho,1000-observed AS missing_each,
       count(*) FILTER (WHERE linear_x1 IS NOT NULL AND linear_x2 IS NOT NULL) AS linear_complete,
       count(*) FILTER (WHERE logit_x1 IS NOT NULL AND logit_x2 IS NOT NULL) AS logit_complete,
       sum(event) AS events
FROM active GROUP BY case_id,rho,observed ORDER BY case_id
"""
export replay_designs.csv

use complete_designs
sql """SELECT * FROM active WHERE case_id=1 ORDER BY source_row""" into case_1
run replay_models.td
export replay_case1.csv
use complete_designs
sql """SELECT * FROM active WHERE case_id=2 ORDER BY source_row""" into case_2
run replay_models.td
export replay_case2.csv
use complete_designs
sql """SELECT * FROM active WHERE case_id=3 ORDER BY source_row""" into case_3
run replay_models.td
export replay_case3.csv
use complete_designs
sql """SELECT * FROM active WHERE case_id=4 ORDER BY source_row""" into case_4
run replay_models.td
export replay_case4.csv

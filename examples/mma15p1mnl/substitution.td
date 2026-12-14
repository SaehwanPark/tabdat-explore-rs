# Table 15.3. Put price in hundreds of dollars before fitting.
use Nldata.csv
isid source_row
sql """
SELECT source_row AS id,mode,alternative,chosen,price_dollars/100 AS price100,
       catch_rate::DOUBLE AS catch_rate
FROM active CROSS JOIN LATERAL (VALUES
  (1,dbeach,pbeach,qbeach),(2,dpier,ppier,qpier),
  (3,dprivate,pprivate,qprivate),(4,dcharter,pcharter,qcharter)
) AS options(alternative,chosen,price_dollars,catch_rate)
ORDER BY id,alternative
""" into alternatives
isid id alternative
sql """
SELECT CASE WHEN count(*)>5000 OR min(id)<>1 OR max(id)<>count(*)/4
  OR count(*) FILTER (WHERE NOT coalesce(
  id>0 AND id=floor(id) AND mode IN (1,2,3,4)
  AND chosen=CASE WHEN alternative=mode THEN 1 ELSE 0 END
  AND isfinite(price100) AND isfinite(catch_rate),FALSE))>0
  THEN error('check 1 to 1250 consecutive person IDs, mode, choice indicators, prices and catch rates')
  ELSE count(*) END AS alternatives FROM active
"""
clogit chosen price100 catch_rate, group(id) alternative(alternative)
estat margins
predict baseline, pr
export fishing_base.csv

# Keep each person's four alternatives together in every scenario.
# A small step reproduces the program. A full step moves one whole scaled unit.
sql """
SELECT id AS source_row,((id::BIGINT-1)*8+4*(step_id-1)+changed) AS id,
       alternative,changed,attribute,step,baseline,price100 AS old_price,catch_rate AS old_catch,
       price100+CASE WHEN attribute='price100' AND alternative=changed THEN step ELSE 0 END AS price100,
       catch_rate+CASE WHEN attribute='catch_rate' AND alternative=changed THEN step ELSE 0 END AS catch_rate
FROM active CROSS JOIN (VALUES (1),(2),(3),(4)) AS options(changed)
CROSS JOIN (VALUES (1,'price100',0.01),(2,'catch_rate',0.001)) AS changes(step_id,attribute,step)
ORDER BY source_row,step_id,changed,alternative
""" into scenarios
isid id alternative
predict small_step, pr
sql """
SELECT * REPLACE(
  old_price+CASE WHEN attribute='price100' AND alternative=changed THEN 1 ELSE 0 END AS price100,
  old_catch+CASE WHEN attribute='catch_rate' AND alternative=changed THEN 1 ELSE 0 END AS catch_rate)
FROM active ORDER BY id,alternative
""" into full_steps
predict full_step, pr
export fishing_changes.csv

sql """
SELECT attribute,alternative AS outcome,changed,
       avg(baseline ORDER BY source_row) AS baseline,
       avg((small_step-baseline)/step ORDER BY source_row) AS forward_rate,
       avg(full_step-baseline ORDER BY source_row) AS full_change
FROM active GROUP BY attribute,alternative,changed
ORDER BY attribute DESC,alternative,changed
""" into substitutions
head 32
export fishing_substitution.csv

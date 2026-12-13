# MMA §15.2.2, LIMDEP companion. Record a person exactly once.
use Nldata.csv
isid source_row
sql """
SELECT CASE WHEN count(*)=1182 AND min(source_row)=1
  AND max(source_row)=count(*) AND count(DISTINCT mode)=4
  AND count(*) FILTER (WHERE source_row=floor(source_row)
    AND mode IN (1,2,3,4) AND isfinite(income)
    AND isfinite(pbeach) AND isfinite(ppier) AND isfinite(pprivate) AND isfinite(pcharter)
    AND isfinite(qbeach) AND isfinite(qpier) AND isfinite(qprivate) AND isfinite(qcharter)
    AND price=CASE mode WHEN 1 THEN pbeach WHEN 2 THEN ppier
      WHEN 3 THEN pprivate WHEN 4 THEN pcharter END
    AND crate=CASE mode WHEN 1 THEN qbeach WHEN 2 THEN qpier
      WHEN 3 THEN qprivate WHEN 4 THEN qcharter END
    AND dbeach=(mode=1)::INTEGER AND dpier=(mode=2)::INTEGER
    AND dprivate=(mode=3)::INTEGER AND dcharter=(mode=4)::INTEGER)=count(*)
  THEN count(*) ELSE error('invalid fishing cohort') END AS n FROM active
"""
summarize mode price crate dbeach dpier dprivate dcharter pbeach ppier pprivate pcharter qbeach qpier qprivate qcharter income
generate ydiv1000 = income/1000
generate modenew = mode-1
mlogit modenew ydiv1000, baseoutcome(0)
estat margins, atmeans
predict p0, pr outcome(0)
predict p1, pr outcome(1)
predict p2, pr outcome(2)
predict p3, pr outcome(3)
# The historical constant derivative treats the intercept as a covariate.
# Only the first fit tests income against the unrestricted share model.
generate one = 1
mlogit modenew one ydiv1000, baseoutcome(0) noconstant
estat margins, atmeans
sql """
SELECT *, CASE greatest(p0,p1,p2,p3)
  WHEN p0 THEN 0 WHEN p1 THEN 1 WHEN p2 THEN 2 ELSE 3 END AS predicted
FROM active ORDER BY source_row
""" into classified
export limdep_predictions.csv
sql """
SELECT coalesce(modenew::INTEGER,4) AS actual_or_total,
  count(*) FILTER (WHERE predicted=0) AS beach,
  count(*) FILTER (WHERE predicted=1) AS pier,
  count(*) FILTER (WHERE predicted=2) AS private_boat,
  count(*) FILTER (WHERE predicted=3) AS charter,
  count(*) AS total
FROM active GROUP BY GROUPING SETS ((modenew),()) ORDER BY actual_or_total
""" into confusion
head 5
export limdep_classification.csv

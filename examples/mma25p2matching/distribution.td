# MMA Table 25.5. Change the score design and year coding, holding the initial grid fixed.
run matching_design.td
sql """
SELECT CASE WHEN count(*) FILTER (WHERE u74_source IS DISTINCT FROM u75
  OR u75_source IS DISTINCT FROM u74)>0
  THEN error('expected the original reversed NSW unemployment indicators')
  ELSE count(*) END AS observations FROM active
"""
sql """
SELECT *, u74_source*hisp AS u74hisp_source, u74_source*black AS u74black_source,
  re74_s*re75_s AS re74_re75
FROM active ORDER BY source_row
""" into score_inputs

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp
estimates store dw02
predict p02, pr
psbalance treat p02 age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp, blocks(5) alpha(0.005) comsup

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74_source u75_source u74hisp_source
estimates store dw02raw
predict p02raw, pr
psbalance treat p02raw age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74_source u75_source u74hisp_source, blocks(5) alpha(0.005) comsup

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp re75_s2
estimates store dw02extra
predict p02extra, pr
psbalance treat p02extra age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74 u75 u74hisp re75_s2, blocks(5) alpha(0.005) comsup

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74_source u75_source u74hisp_source re75_s2
estimates store dw02extraraw
predict p02extraraw, pr
psbalance treat p02extraraw age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 u74_source u75_source u74hisp_source re75_s2, blocks(5) alpha(0.005) comsup

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black
estimates store dw99
predict p99, pr
psbalance treat p99 age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black, blocks(5) alpha(0.005) comsup

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black_source
estimates store dw99raw
predict p99raw, pr
psbalance treat p99raw age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black_source, blocks(5) alpha(0.005) comsup

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black re74_re75
estimates store dw99cross
predict p99cross, pr
psbalance treat p99cross age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black re74_re75, blocks(5) alpha(0.005) comsup

logit treat age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black_source re74_re75
estimates store dw99crossraw
predict p99crossraw, pr
psbalance treat p99crossraw age_s age_s2 educ_s educ_s2 marr nodegree black hisp re74_s re75_s re74_s2 re75_s2 u74black_source re74_re75, blocks(5) alpha(0.005) comsup
estimates table dw02 dw02raw dw02extra dw02extraraw dw99 dw99raw dw99cross dw99crossraw

# Keep every row. Distinguish the treated range from the two-arm intersection.
sql """
WITH scores AS (
  SELECT source_row, treat,
    unnest(['dw02', 'dw02raw', 'dw02extra', 'dw02extraraw', 'dw99', 'dw99raw', 'dw99cross', 'dw99crossraw']) AS model,
    unnest([p02, p02raw, p02extra, p02extraraw, p99, p99raw, p99cross, p99crossraw]) AS score
  FROM active
), bounds AS (
  SELECT *,
    min(score) FILTER (WHERE treat=1) OVER w AS lo1,
    max(score) FILTER (WHERE treat=1) OVER w AS hi1,
    min(score) FILTER (WHERE treat=0) OVER w AS lo0,
    max(score) FILTER (WHERE treat=0) OVER w AS hi0
  FROM scores WINDOW w AS (PARTITION BY model)
)
SELECT model, source_row, treat, score, score BETWEEN lo1 AND hi1 AS in_range,
  score BETWEEN greatest(lo0,lo1) AND least(hi0,hi1) AS in_both,
  CASE WHEN score BETWEEN lo1 AND hi1 THEN
    CASE WHEN score<0.1 THEN 1 WHEN score<0.2 THEN 2 WHEN score<0.4 THEN 3
      WHEN score<0.6 THEN 4 WHEN score<0.8 THEN 5 ELSE 6 END
  END AS printed_block
FROM bounds ORDER BY model, source_row
""" into score_locations
isid model source_row
export nsw_distribution.csv

sql """
SELECT model, min(score) FILTER (WHERE treat=1) AS min_treated,
  max(score) FILTER (WHERE treat=1) AS max_treated,
  min(score) FILTER (WHERE treat=0) AS min_control,
  max(score) FILTER (WHERE treat=0) AS max_control,
  count(*) FILTER (WHERE in_range AND treat=1) AS treated,
  count(*) FILTER (WHERE in_range AND treat=0) AS controls,
  count(*) FILTER (WHERE in_both AND treat=1) AS intersection_treated,
  count(*) FILTER (WHERE in_both AND treat=0) AS intersection_controls
FROM active GROUP BY model ORDER BY model
"""

# Compare the same six printed intervals even if an adaptive split is different.
sql """
WITH grid AS (
  SELECT DISTINCT model, unnest(generate_series(1,6)) AS printed_block FROM active
)
SELECT model, printed_block, count(*) FILTER (WHERE treat=1) AS treated,
  count(*) FILTER (WHERE treat=0) AS controls, count(source_row) AS total
FROM grid LEFT JOIN active USING (model,printed_block)
GROUP BY model, printed_block ORDER BY model, printed_block
"""

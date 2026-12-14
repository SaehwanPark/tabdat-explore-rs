# MMA Table 24.5. Keep the entire source alongside the two sides of its blank row.
run individual_source.td
sql """
SELECT source_row, segment, pharvis,
  CASE WHEN pharvis IS NOT NULL THEN least(pharvis,10) END AS visit_group
FROM active ORDER BY source_row
""" into visit_positions
export visit_positions.csv
sql """
SELECT segment, count(*) AS records, count(pharvis) AS observed,
  count(*) FILTER (WHERE pharvis>0) AS visitors,
  avg((pharvis>0)::DOUBLE) AS visitor_share, avg((pharvis<=3)::DOUBLE) AS at_most_three
FROM active GROUP BY segment ORDER BY min(source_row)
"""
sql """
WITH bins AS (SELECT unnest(generate_series(0,10)) AS visit_group),
counts AS (
  SELECT visit_group, count(*) FILTER (WHERE segment='before') AS before_n,
    count(*) FILTER (WHERE segment='after') AS after_n, count(pharvis) AS full_n
  FROM bins LEFT JOIN active USING(visit_group)
  GROUP BY visit_group
)
SELECT visit_group, before_n, after_n, full_n,
  before_n/sum(before_n) OVER () AS before_share, after_n/sum(after_n) OVER () AS after_share,
  full_n/sum(full_n) OVER () AS full_share,
  sum(before_n) OVER (ORDER BY visit_group)/sum(before_n) OVER () AS before_cumulative,
  sum(full_n) OVER (ORDER BY visit_group)/sum(full_n) OVER () AS full_cumulative
FROM counts ORDER BY visit_group
""" into visit_groups
head 11
export visit_groups.csv
use individuals

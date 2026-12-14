# Reconstruct both year codings from the unmodified input.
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

# MMA §16.2.1, Figure 16.1. Preserve the two sequential blocks of 200 draws.
use mma16_seed.csv
sql """
SELECT CASE WHEN count(*)=1 AND count(*) FILTER (WHERE seed=10101)=1
  THEN min(seed) ELSE error('expected one seed of 10101') END AS verified_seed
FROM active
"""
# KISS32 with non-default seed. Warm up for 100 transitions and take the
# next 400 uniforms. Mask each left shift before mixing the next state.
sql """
WITH RECURSIVE states(i,x,y,z,w) AS (
  SELECT 0,seed::BIGINT,521288629::BIGINT,362436069::BIGINT,2262615::BIGINT
  FROM active
  UNION ALL
  SELECT i+1,(69069*x+1234567) & 4294967295,
    xor(y2, (y2<<5) & 4294967295),
    65184*(z & 65535)+(z>>16), 63663*(w & 65535)+(w>>16)
  FROM (
    SELECT *, xor(y1,y1>>17) AS y2 FROM (
      SELECT *, xor(y,(y<<13) & 4294967295) AS y1 FROM states WHERE i<500
    )
  )
)
SELECT i-100 AS draw_index,
  ((x+y+z+(w<<16)) & 4294967295)/4294967296.0 AS u
FROM states WHERE i>100 ORDER BY i
""" into mma16_uniforms
sql """
SELECT CASE WHEN count(*)=400 AND min(u)>0 AND max(u)<1
  THEN count(*) ELSE error('invalid simulation stream') END AS verified_draws
FROM active
"""
# Use the original binary32 storage boundaries after each generated variable.
sql """
WITH normals AS (
  SELECT draw_index, tabdat_gauss_quantile(u) AS z FROM active
), design AS (
  SELECT a.draw_index AS source_row, (1000*a.z)::FLOAT::DOUBLE AS e,
    (2.75 + 0.6*b.z)::FLOAT::DOUBLE AS lnwage
  FROM normals a JOIN normals b ON b.draw_index=a.draw_index+200
), latent AS (
  SELECT *, (-2500.0 + 1000.0*lnwage + e)::FLOAT::DOUBLE AS ystar FROM design
)
SELECT *, CASE WHEN ystar>=0 THEN ystar END AS ytrunc,
  greatest(ystar,0.0::DOUBLE) AS ycens, (ystar>0)::INTEGER AS dy
FROM latent ORDER BY source_row
""" into mma16_simulated
isid source_row
sql """
SELECT CASE WHEN count(*)=200 AND count(*) FILTER (WHERE dy=0)=70
  AND count(ytrunc)=130 AND count(e)=200 AND count(lnwage)=200
  THEN count(*) ELSE error('unexpected simulation cohort') END AS simulated_rows
FROM active
"""

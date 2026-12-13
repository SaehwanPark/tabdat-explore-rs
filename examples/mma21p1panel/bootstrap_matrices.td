# MMA §21.3, Table 21.2, lines 333–339. All six fits share ordered person draws.
run fe_level_bootstrap.td
run random_effects_gls_refit_bootstrap.td
run random_effects_ml_bootstrap.td

# Keep the key of each distinct copy. Check the three streams before use.
use regls_refit_bootstrap_draws
sql """
SELECT replicate, copy_id, step, person_id, people_per_draw,
  slope AS gls_b, intercept AS gls_a
FROM active
""" into gls_copies
use reml_bootstrap_draws
sql """
SELECT replicate, copy_id, step, person_id, people_per_draw,
  slope AS ml_b, intercept AS ml_a
FROM active
""" into ml_copies
use fe_level_bootstrap_draws
sql """
SELECT replicate, copy_id, step, person_id, people_per_draw,
  slope AS fe_b, intercept AS fe_a
FROM active
""" into aligned_copies
join gls_copies on replicate copy_id step person_id people_per_draw
join ml_copies on replicate copy_id step person_id people_per_draw

# Person means and centered cross-products are sufficient for the three
# two-column OLS designs. Annual differences never cross a person boundary.
use MOM.csv
sql """
WITH pairs AS (
  SELECT id AS person_id, year, lnwg, lnhr,
    lnwg-lag(lnwg) OVER w AS dx, lnhr-lag(lnhr) OVER w AS dy
  FROM active WINDOW w AS (PARTITION BY id ORDER BY year)
)
SELECT person_id,
  avg(lnwg ORDER BY year) AS x, avg(lnhr ORDER BY year) AS y,
  regr_sxx(lnhr,lnwg ORDER BY year) AS wxx, regr_sxy(lnhr,lnwg ORDER BY year) AS wxy,
  avg(dx ORDER BY year) AS x_fd, avg(dy ORDER BY year) AS y_fd,
  regr_sxx(dy,dx ORDER BY year) AS dxx, regr_sxy(dy,dx ORDER BY year) AS dxy
FROM pairs GROUP BY person_id
""" into person_moments
use aligned_copies
join person_moments on person_id
sql """
WITH moments AS (
  SELECT replicate, people_per_draw AS g, count(*) AS copies, count(DISTINCT copy_id) AS positions,
    min(copy_id) AS first_copy, max(copy_id) AS last_copy,
    avg(x ORDER BY copy_id) AS mx, avg(y ORDER BY copy_id) AS my,
    regr_sxx(y,x ORDER BY copy_id) AS bxx, regr_sxy(y,x ORDER BY copy_id) AS bxy,
    fsum(wxx ORDER BY copy_id) AS wxx, fsum(wxy ORDER BY copy_id) AS wxy,
    avg(x_fd ORDER BY copy_id) AS mdx, avg(y_fd ORDER BY copy_id) AS mdy,
    fsum(dxx ORDER BY copy_id)+9*regr_sxx(y_fd,x_fd ORDER BY copy_id) AS fxx,
    fsum(dxy ORDER BY copy_id)+9*regr_sxy(y_fd,x_fd ORDER BY copy_id) AS fxy,
    fe_b, fe_a, gls_b, gls_a, ml_b, ml_a
  FROM active GROUP BY replicate,people_per_draw,fe_b,fe_a,gls_b,gls_a,ml_b,ml_a
), coefficients AS (
  SELECT *, (wxy+10*bxy)/(wxx+10*bxx) AS pooled_b, bxy/bxx AS between_b, fxy/fxx AS fd_b
  FROM moments
), checked AS (
  SELECT *, CASE WHEN copies=g AND positions=g AND first_copy=1 AND last_copy=g
    AND bxx>1e-12 AND fxx>1e-12 AND wxx>1e-12
    THEN g ELSE error('incomplete paired draw or unidentified panel bootstrap slope') END AS people
  FROM coefficients
)
SELECT replicate, people, list.seq, list.matrix_name, list.slope, list.intercept
FROM checked CROSS JOIN LATERAL (VALUES
  (1,'polsbootse',pooled_b,my-pooled_b*mx),
  (2,'bebootse',between_b,my-between_b*mx),
  (3,'febootse',fe_b,fe_a),
  (4,'fdiffbootse',fd_b,mdy-fd_b*mdx),
  (5,'reglsbootse',gls_b,gls_a),
  (6,'remlebootse',ml_b,ml_a)
) AS list(seq,matrix_name,slope,intercept)
ORDER BY replicate,seq
""" into comparison_refits
sql """
SELECT CASE WHEN count(*)=3000 AND count(DISTINCT seq)=6 AND min(people)=max(people)
  AND count(DISTINCT (replicate,seq))=3000 AND min(replicate)=1 AND max(replicate)=500
  AND count(*) FILTER (WHERE isfinite(slope) AND isfinite(intercept))=3000
  THEN count(*) ELSE error('six complete finite B500 panel refits required') END AS fits
FROM active
"""
export panel_bootstrap_refits.csv
sql """
SELECT matrix_name, stddev_samp(slope ORDER BY replicate) AS slope_se,
  stddev_samp(intercept ORDER BY replicate) AS intercept_se,
  CASE WHEN seq=4 THEN 'dlnwg' ELSE 'lnwg' END AS slope_name,
  min(people) AS people_per_draw, count(*) AS replications
FROM active GROUP BY seq,matrix_name ORDER BY seq
""" into panel_bootstrap_matrices
sql """SELECT * FROM active"""
export panel_bootstrap_matrices.csv

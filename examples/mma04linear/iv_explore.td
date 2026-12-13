# Every unique pair in the source scatter matrix, with unjittered original values.
use iv.csv
isid id
sql """
SELECT CASE WHEN count(*) BETWEEN 2 AND 10000 AND count(*) FILTER (
  WHERE isfinite(y) AND isfinite(x) AND isfinite(z) AND isfinite(u) AND isfinite(v)
) = count(*) THEN count(*) ELSE error('expected 2 to 10000 complete finite IV rows') END AS n
FROM active
"""
sql """
WITH stacked AS (
  SELECT id, d.k, d.varname, d.val
  FROM active CROSS JOIN LATERAL (
    VALUES (1,'y',y),(2,'x',x),(3,'z',z),(4,'u',u),(5,'v',v)
  ) d(k,varname,val)
)
SELECT a.varname AS row_var, b.varname AS column_var,
  count(*) AS n, covar_samp(a.val,b.val) AS covariance, corr(a.val,b.val) AS correlation
FROM stacked a JOIN stacked b ON a.id=b.id AND a.k<=b.k
GROUP BY a.k,b.k,a.varname,b.varname
ORDER BY a.k,b.k
"""
scatter y x, title("Outcome and regressor") saving("iv_y_x.svg") noopen
scatter y z, title("Reduced form") saving("iv_y_z.svg") noopen
scatter y u, title("Outcome and structural error") saving("iv_y_u.svg") noopen
scatter y v, title("Outcome and first-stage error") saving("iv_y_v.svg") noopen
scatter x z, title("First stage") saving("iv_x_z.svg") noopen
scatter x u, title("Regressor and structural error") saving("iv_x_u.svg") noopen
scatter x v, title("Regressor and first-stage error") saving("iv_x_v.svg") noopen
scatter z u, title("Instrument and structural error") saving("iv_z_u.svg") noopen
scatter z v, title("Instrument and first-stage error") saving("iv_z_v.svg") noopen
scatter u v, title("Structural and first-stage errors") saving("iv_u_v.svg") noopen

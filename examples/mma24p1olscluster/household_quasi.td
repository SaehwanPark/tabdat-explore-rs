# Equations (24.38)-(24.39), treating the reported correlation as fixed.
sql """
WITH groups AS (
  SELECT *, count(*) OVER w AS group_n,
    avg(lnexp12m) OVER w AS my, avg(lnhhexp) OVER w AS mx,
    avg(age) OVER w AS ma, avg(sex) OVER w AS ms, avg(hhsize) OVER w AS mh,
    avg(farm) OVER w AS mf, avg(educ) OVER w AS me
  FROM active WINDOW w AS (PARTITION BY commune ORDER BY source_row
    ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING)
), weights AS (
  SELECT *, 1-sqrt((1-0.12)/(1+0.12*(group_n-1))) AS theta FROM groups
)
SELECT source_row, commune, group_n, theta,
  lnexp12m-theta*my AS q_y, 1-theta AS q_constant, lnhhexp-theta*mx AS q_x,
  age-theta*ma AS q_age, sex-theta*ms AS q_sex, hhsize-theta*mh AS q_size,
  farm-theta*mf AS q_farm, educ-theta*me AS q_educ
FROM weights ORDER BY source_row
""" into quasi
regress q_y q_constant q_x q_age q_sex q_size q_farm q_educ, noconstant
predict q_fit, xb
predict q_residual, residuals

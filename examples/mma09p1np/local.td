# Chapter 9 additional regression (6) on the common age-36 PSID cohort.
run prepare.td
lpoly lnhwage educatn, bwidth(3) kernel(epan2) degree(1) generate(linear) se(linear_se) slope(slope) slopese(slope_se) neighbors(neighbors)
export local_observed.csv

# Append a grid, with missing x and y there. Only the original rows train.
sql """
WITH limits AS (
  SELECT min(educatn) AS lo,max(educatn) AS hi FROM active
)
SELECT source_row,educatn,lnhwage,NULL AS grade FROM active
UNION ALL
SELECT NULL,NULL,NULL,lo+(hi-lo)*i/99.0 AS grade FROM limits CROSS JOIN range(100) t(i)
ORDER BY source_row NULLS LAST, grade
""" into local_sample
lpoly lnhwage educatn, bwidth(3) kernel(epan2) degree(0) at(grade) generate(constant) se(constant_se) neighbors(n0)
lpoly lnhwage educatn, bwidth(3) kernel(epan2) degree(1) at(grade) generate(linear) se(linear_se) slope(slope) slopese(slope_se) neighbors(neighbors)

# Conditional HC1 uncertainty at fixed bandwidth, with a normal reference.
sql """
SELECT grade,n0,constant,constant_se,neighbors,linear,slope,linear_se,slope_se,
  linear-1.959963984540054*linear_se AS lower,
  linear+1.959963984540054*linear_se AS upper
FROM active WHERE grade IS NOT NULL ORDER BY grade
""" into local_grid
export local_grid.csv
label variable grade "Years of schooling"
label variable constant "Local constant"
label variable linear "Local linear"
label variable lower "Lower 95%"
label variable upper "Upper 95%"
label variable neighbors "Local observations"
label variable slope "Log wage slope"
line linear constant grade, title("Local regressions of log hourly wage on schooling") saving("local_compare.svg") noopen
line linear lower upper grade, title("Local linear log hourly wage with pointwise 95% HC1 limits") saving("local_limits.svg") noopen
line slope grade, title("Local change in log hourly wage per school year") saving("local_slope.svg") noopen
line neighbors grade, title("Observations with positive kernel weight") saving("local_n.svg") noopen

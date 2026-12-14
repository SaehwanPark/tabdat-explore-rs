# Method extension of the age-36 PSID illustration. Current schooling values are fixed.
run prepare.td
sql """
SELECT CASE WHEN count(*) FILTER (WHERE married NOT BETWEEN 1 AND 5 OR married IS NULL)>0
  THEN error('Schooling comparison requires observed marital codes 1..5')
  ELSE count(*) END AS selected, count(DISTINCT intnum) AS interview_groups
FROM active
"""
sql """
SELECT *, CASE WHEN married=1 THEN 1 ELSE 0 END AS partner FROM active ORDER BY source_row
""" into wages
regress lnhwage educatn
predict classic, xb interval
predict classic_se, stdp
regress lnhwage educatn, robust
predict robust, xb interval
predict robust_se, xb se
regress lnhwage educatn, cluster(intnum)
predict cluster, xb interval
predict cluster_se, stdp
regress lnhwage i.partner##c.educatn, robust
test partner_1__interaction__educatn
replace partner = 0
predict partner0, xb interval level(90)
predict partner0_se, stdp
replace partner = 1
predict partner1, xb interval level(90)
predict partner1_se, xb se
replace partner = 0 if married != 1
export wages_linear.csv
sql """
SELECT DISTINCT educatn, robust, robust_lower, robust_upper, classic_se, robust_se, cluster_se,
  partner0, partner0_lower, partner0_upper, partner1, partner1_lower, partner1_upper
FROM active ORDER BY educatn
""" into schooling
head 20
export wages_schooling.csv
label variable educatn "Years of schooling"
label variable robust "Fitted mean log wage"
label variable robust_lower "Lower 95% limit"
label variable robust_upper "Upper 95% limit"
line robust robust_lower robust_upper educatn, title("Mean log hourly wage with pointwise HC1 limits") saving("wages_mean.svg") noopen
label variable classic_se "Classical SE"
label variable robust_se "HC1 SE"
label variable cluster_se "Interview cluster SE"
line classic_se robust_se cluster_se educatn, title("Standard error of the fitted mean by covariance choice") saving("wages_se.svg") noopen

# Flexible reference for the same age-36 PSID cohort as Figure 9.3.
run prepare.td
sql """
SELECT CASE WHEN count(*) FILTER (WHERE married NOT BETWEEN 1 AND 5 OR married IS NULL)>0
  THEN error('Schooling comparison requires observed marital codes 1..5')
  ELSE count(*) END AS selected
FROM active
"""
sql """
SELECT *, CASE WHEN married=1 THEN 1 ELSE 0 END AS partner
FROM active ORDER BY source_row
""" into flexible_wages
mkspline grade = educatn, cubic knots(8 10 12 14 16)
regress lnhwage grade1 grade2 grade3 grade4, robust
test grade2 grade3 grade4
predict curve, xb interval
predict curve_se, stdp

# A common nonlinear schooling profile and a fixed shift for marital status.
regress lnhwage grade1 grade2 grade3 grade4 partner, robust
test grade2 grade3 grade4
lincom partner
replace partner = 0
predict at0, xb interval
predict at0_se, stdp
replace partner = 1
predict at1, xb interval
predict at1_se, stdp
replace partner = 0 if married != 1
export spline_wages.csv

# Score at 141 points without refitting. Regenerate the same basis at new x.
sql """
SELECT 3.0 + i / 10.0 AS educatn, 0 AS partner FROM range(141) r(i)
ORDER BY i
""" into spline_grid
mkspline grade = educatn, cubic knots(8 10 12 14 16)
predict other, xb interval
replace partner = 1
predict married, xb interval
drop partner
export spline_grid.csv
label variable educatn "Years of schooling"
label variable other "Other marital status"
label variable married "Married"
label variable married_lower "Married, lower 95%"
label variable married_upper "Married, upper 95%"
label variable other_lower "Other, lower 95%"
label variable other_upper "Other, upper 95%"
line married other educatn, title("Adjusted log hourly wage by schooling and marital status") saving("spline_profiles.svg") noopen
line married married_lower married_upper educatn, title("Married group mean log wage with pointwise 95% limits") saving("spline_married.svg") noopen
line other other_lower other_upper educatn, title("Mean log wage for other marital statuses with pointwise 95% limits") saving("spline_other.svg") noopen

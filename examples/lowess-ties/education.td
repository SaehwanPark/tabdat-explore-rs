# Figure 9.3. Preserve education ties in source order, then vary that order.
run ../mma09p1np/prepare.td
lowess lnhwage educatn, gen(fit08) bandwidth=0.8 tiebounds(lo08 hi08)
lowess lnhwage educatn, gen(fit04) bandwidth=0.4 tiebounds(lo04 hi04)
lowess lnhwage educatn, gen(fit01) bandwidth=0.1 tiebounds(lo01 hi01)
sql """
SELECT educatn, COUNT(*) AS observations,
  MAX(hi08-lo08) AS width08, MAX(hi04-lo04) AS width04, MAX(hi01-lo01) AS width01
FROM active GROUP BY educatn ORDER BY educatn
"""
export education_ties.csv
label variable educatn "Years of schooling"
label variable lnhwage "Log hourly wage"
label variable fit01 "Source order"
label variable lo01 "Lowest fit"
label variable hi01 "Highest fit"
scatter lnhwage educatn, lines(fit01 lo01 hi01) title("Schooling and pay at LOWESS span 0.1") saving("education_ties.svg") noopen

use Nldata.csv
isid source_row
sql """SELECT *,CASE WHEN mode IN (1,2,3,4) AND dbeach=CASE WHEN mode=1 THEN 1 ELSE 0 END AND dpier=CASE WHEN mode=2 THEN 1 ELSE 0 END AND dprivate=CASE WHEN mode=3 THEN 1 ELSE 0 END AND dcharter=CASE WHEN mode=4 THEN 1 ELSE 0 END THEN 1 ELSE 0 END AS source_choice_valid FROM active ORDER BY source_row""" into guarded_source
assert source_choice_valid == 1
generate ydiv1000 = income/1000
mlogit mode ydiv1000, baseoutcome(1)
predict mnl1, pr outcome(1) interval level(90)
predict ps1, pr se outcome(1)
predict xb1, xb outcome(1) interval
predict xs1, stdp outcome(1)
predict mnl2, pr outcome(2) interval level(90)
predict ps2, pr se outcome(2)
predict xb2, xb outcome(2) interval
predict xs2, stdp outcome(2)
predict mnl3, pr outcome(3) interval level(90)
predict ps3, pr se outcome(3)
predict xb3, xb outcome(3) interval
predict xs3, stdp outcome(3)
predict mnl4, pr outcome(4) interval level(90)
predict ps4, pr se outcome(4)
predict xb4, xb outcome(4) interval
predict xs4, stdp outcome(4)
export person_limits.csv

sql """SELECT source_row AS id,1 AS alternative,dbeach AS chosen,pbeach AS p,qbeach AS q,ydiv1000 FROM active UNION ALL SELECT source_row,2,dpier,ppier,qpier,ydiv1000 FROM active UNION ALL SELECT source_row,3,dprivate,pprivate,qprivate,ydiv1000 FROM active UNION ALL SELECT source_row,4,dcharter,pcharter,qcharter,ydiv1000 FROM active ORDER BY id,alternative""" into combined_choices
isid id alternative
sql """SELECT *,CASE WHEN alternative=2 THEN 1 ELSE 0 END AS dummy2,CASE WHEN alternative=3 THEN 1 ELSE 0 END AS dummy3,CASE WHEN alternative=4 THEN 1 ELSE 0 END AS dummy4,CASE WHEN alternative=2 THEN ydiv1000 ELSE 0 END AS d2y,CASE WHEN alternative=3 THEN ydiv1000 ELSE 0 END AS d3y,CASE WHEN alternative=4 THEN ydiv1000 ELSE 0 END AS d4y,ydiv1000 AS ybase,p AS pbase,q AS qbase FROM active ORDER BY id,alternative""" into explicit_design
clogit chosen dummy2 dummy3 dummy4 d2y d3y d4y, group(id) alternative(alternative)
predict encoded, pr interval level(90)
predict encoded_se, pr se
clogit chosen p q, group(id) alternative(alternative)
predict attributes, pr interval level(90)
predict attributes_se, pr se
clogit chosen p q dummy2 dummy3 dummy4 d2y d3y d4y, group(id) alternative(alternative)
predict combined, pr interval level(90)
predict combined_se, pr se
export choice_limits.csv
# Charge one extra dollar for charter. Keep the fitted parameters fixed.
sql """SELECT id,alternative,p+CASE WHEN alternative=4 THEN 1 ELSE 0 END AS p,q,dummy2,dummy3,dummy4,d2y,d3y,d4y,combined FROM active ORDER BY id,alternative""" into dearer
predict revised, pr interval level(90)
predict revised_se, pr se
keep id alternative combined revised revised_se revised_lower revised_upper
export charter_limits.csv
sql """SELECT alternative,avg(combined) AS baseline,avg(revised) AS changed,100*avg(revised-combined) AS point_change FROM active GROUP BY alternative ORDER BY alternative""" into average_shifts
head 4

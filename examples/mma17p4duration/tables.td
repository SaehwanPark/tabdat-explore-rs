# Cameron and Trivedi (2005), section 17.11, Tables 17.6 and 17.7.
use duration.csv
isid source_row
sql """
SELECT CASE WHEN count(*)=0 OR sum(censor1)<=0 OR count(*) FILTER (WHERE NOT coalesce(
  isfinite(source_row) AND source_row>0 AND source_row=floor(source_row)
  AND isfinite(spell) AND spell>0 AND spell=floor(spell)
  AND censor1 IN (0,1) AND censor2 IN (0,1) AND censor3 IN (0,1) AND censor4 IN (0,1)
  AND censor1+censor2+censor3+censor4<=1 AND ui IN (0,1)
  AND isfinite(reprate) AND isfinite(disrate) AND isfinite(logwage) AND isfinite(tenure),
  false))>0 THEN error('Expected complete spells, exclusive binary causes, UI and valid keys')
  ELSE count(*) END AS spells FROM active
"""
stset spell, fail(censor1=1)
summarize spell censor1 censor2 censor3 censor4 ui reprate disrate tenure logwage
sts list
sts list, na
sts list, by(ui)
sts list, na by(ui)
sts gen surv = s
sts gen lbsurv = lb(s)
sts gen ubsurv = ub(s)
sts gen cumhaz = na
sts gen lbcumhaz = lb(na)
sts gen ubcumhaz = ub(na)
sts gen surv_ui = s, by(ui)
sts gen cumhaz_ui = na, by(ui)
export duration_tables.csv

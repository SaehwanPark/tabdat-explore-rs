# Chapter 21. Keep the same 532 people in every fit.
use MOM.csv
isid id year
isid source_row
sql """
SELECT CASE WHEN count(*)=5320 AND bool_and(coalesce(
  id BETWEEN 1 AND 532 AND id=floor(id) AND year BETWEEN 1979 AND 1988
  AND year=floor(year) AND isfinite(lnhr) AND isfinite(lnwg), false))
  THEN count(*) ELSE error('expected 532 complete ten-year MOM panels') END AS rows_used
FROM active
"""

# Compare log hours at log wage 2.5 to 7.6 and jointly test slope 0.1.
# AR(1) and pooled pivots use the adjusted person sandwich when selected.
xtgee lnhr lnwg, family(gaussian) link(identity) corr(independent) id(id) covariance(working)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict ind_w, mu interval level(90)
predict ind_w_se, stdp
estimates store ind_w, covariance(working)
xtgee lnhr lnwg, family(gaussian) link(identity) corr(independent) id(id) covariance(sandwich)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict ind_s, mu interval level(90)
predict ind_s_se, stdp
estimates store ind_s, covariance(sandwich)

xtgee lnhr lnwg, family(gaussian) link(identity) corr(exchangeable) id(id) covariance(working)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict exch_w, mu interval level(90)
predict exch_w_se, stdp
estimates store exch_w, covariance(working)
xtgee lnhr lnwg, family(gaussian) link(identity) corr(exchangeable) id(id) covariance(sandwich)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict exch_s, mu interval level(90)
predict exch_s_se, stdp
estimates store exch_s, covariance(sandwich)

xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year) sandwich(adjusted) covariance(working)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict ar1_w, mu interval level(90)
predict ar1_w_se, stdp
estimates store ar1_w, covariance(working)
xtgee lnhr lnwg, family(gaussian) link(identity) corr(ar1) id(id) time(year) sandwich(adjusted) covariance(sandwich)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict ar1_s, mu interval level(90)
predict ar1_s_se, stdp
estimates store ar1_s, covariance(sandwich)

xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year) covariance(working)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict unstr_w, mu interval level(90)
predict unstr_w_se, stdp
estimates store unstr_w, covariance(working)
xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year) covariance(sandwich)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict unstr_s, mu interval level(90)
predict unstr_s_se, stdp
estimates store unstr_s, covariance(sandwich)

xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year) moments(pooledpivot) sandwich(adjusted) covariance(working)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict pivot_w, mu interval level(90)
predict pivot_w_se, stdp
estimates store pivot_w, covariance(working)
xtgee lnhr lnwg, family(gaussian) link(identity) corr(unstructured) id(id) time(year) moments(pooledpivot) sandwich(adjusted) covariance(sandwich)
lincom _cons + 2.5 * lnwg - 7.6
test (_cons + 2.5 * lnwg = 7.6) (lnwg = 0.1)
predict pivot_s, mu interval level(90)
predict pivot_s_se, stdp
estimates store pivot_s, covariance(sandwich)

# Named reports select their covariance separately.
estimates table ind_w ind_s exch_w exch_s ar1_w ar1_s
estimates table unstr_w unstr_s pivot_w pivot_s
export hours_intervals.csv

# AER cigarette demand. Include log income in both X and Z.
use CigarettesSW.csv
isid state year
sql """
SELECT state, year, (year=1995)::INTEGER AS later, ln(packs) AS lpacks,
  ln(price/cpi) AS lrprice, ln(income/population/cpi) AS lrincome,
  (taxs-tax)/cpi AS tdiff, tax/cpi AS rtax
FROM active ORDER BY state,year
""" into panel
sql SELECT * FROM active WHERE year=1995 ORDER BY state into cross_section
ivregress 2sls lpacks lrincome, endog(lrprice) iv(tdiff rtax) robust
estimates store cross_iv
estat firststage
estat overid
ivregress gmm lpacks lrincome, endog(lrprice) iv(tdiff rtax) robust
estimates store cross_gmm
estimates table cross_iv cross_gmm
estat overid
lincom lrprice + 1
test (lrprice = -1) (lrincome = 0)
predict gmm_fit, xb interval level(90)
predict gmm_se, stdp
predict gmm_residual, residuals
export demand_gmm.csv

# Include a year indicator, allowing dependence between observations of one state.
use panel
ivregress 2sls lpacks lrincome later, endog(lrprice) iv(tdiff rtax) cluster(state)
estimates store pooled_iv
estat firststage
estat overid
ivregress gmm lpacks lrincome later, endog(lrprice) iv(tdiff rtax) cluster(state)
estimates store pooled_gmm
estimates table pooled_iv pooled_gmm
estat overid
lincom lrprice + 1
test (lrprice = -1) (lrincome = 0)
predict gmm_fit, xb interval level(90)
predict gmm_se, xb se
predict gmm_residual, residuals
export demand_cluster_gmm.csv

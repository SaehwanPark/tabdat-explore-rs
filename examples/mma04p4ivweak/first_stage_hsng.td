# Examples 3 and 4 in the ivregress postestimation manual.
use hsng.dta
sql """
SELECT *, (region=2)::INTEGER AS r2, (region=3)::INTEGER AS r3,
  (region=4)::INTEGER AS r4
FROM active
""" into hsng_design
ivregress 2sls rent pcturban, endog(hsngval) iv(faminc r2 r3 r4)
estat firststage
ivregress 2sls rent pcturban, endog(hsngval faminc) iv(r2 r3 r4 popden)
estat firststage

# Extra covariance checks, independent of the manual's examples.
ivregress 2sls rent pcturban, endog(hsngval faminc) iv(r2 r3 r4 popden) robust
estat firststage
ivregress 2sls rent pcturban, endog(hsngval faminc) iv(r2 r3 r4 popden) cluster(division)
estat firststage

# MMA §16.2.1 author program, §§2A–2B. Keep all simulated rows for prediction.
run simulation.td
sort lnwage source_row
regress ystar lnwage, robust
estimates store ols
predict ystarols, xb
regress ycens lnwage, robust
estimates store censols
predict ycensols, xb
regress ytrunc lnwage, robust
estimates store truncols
predict ytrunols, xb
tobit ycens lnwage, ll(0)
estimates store censtobit
predict ycenstob, xb
probit dy lnwage
estimates store probit
predict yprobit, pr

# Match the author's binary32 storage of probity and the generated Mills ratio.
probit dy lnwage
predict probit_index, xb
sql """
WITH stored AS (
  SELECT *, probit_index::FLOAT::DOUBLE AS probity FROM active
)
SELECT *, (exp(-0.5*probity*probity)/sqrt(2*pi())/tabdat_gauss_phi(probity))::FLOAT::DOUBLE AS invmills
FROM stored ORDER BY lnwage, source_row
""" into manual_mills
summarize dy probity invmills
regress ytrunc lnwage invmills
estimates store heck2step
sql """SELECT count(invmills) AS observations, corr(lnwage,invmills) AS log_wage_correlation FROM active"""
regress ytrunc lnwage invmills, robust
estimates store heck2srobust

# Corrected two-step inference, estimated on the original double precision indices.
heckman ytrunc lnwage, selectdep(dy) select(lnwage) twostep
estimates store heckman
predict ystarhec, xb
predict ytrunhec, ycond
predict ycenshec, yexpected
predict yinvmill, mills
predict yprobsel, pr
sql """SELECT count(yinvmill) AS observations, corr(lnwage,yinvmill) AS log_wage_correlation FROM active"""

estimates table ols censols truncols
estimates table censtobit probit
estimates table heck2step heck2srobust
estimates table heckman
export mma16_comparison_predictions.csv

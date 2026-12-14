# The same observations used by the Chapter 13 Gibbs sampler.
use observations.csv
sureg (y1 x1) (y2 x2), corr
lincom y1__x1 - y2__x2
test y1__x1 y2__x2
predict res1, residuals
predict res2, residuals equation(y2)
drop y1 y2
predict fit1, xb interval
predict se1, stdp
predict fit2, xb interval equation(y2)
predict se2, xb se equation(y2)
export paired_native.csv

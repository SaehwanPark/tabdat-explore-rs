# Use several chains to assess agreement before interpreting the joint fit.
use observations.csv
bayes, draws(2000) burnin(1000) chains(4) seed(10101): sureg (y1 x1) (y2 x2)
estat bayes
lincom y1__x1 - y2__x2
bayesplot trace, saving("trace.svg") noopen
drop y1 y2
predict fit1, xb interval
predict fit2, xb interval equation(y2)
export joint_means.csv

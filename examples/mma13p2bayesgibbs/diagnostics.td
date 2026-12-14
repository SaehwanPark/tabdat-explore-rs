use observations.csv
bayes, draws(2000) burnin(500) chains(4) seed(10101) prior(Intercept, normal(0,3.1622776601683795)) prior(x1, normal(0,3.1622776601683795)): regress y1 x1
estat bayes
bayesplot trace, saving("trace.svg") noopen
bayesplot density, saving("density.svg") noopen
bayesplot autocorrelation, saving("autocorrelation.svg") noopen

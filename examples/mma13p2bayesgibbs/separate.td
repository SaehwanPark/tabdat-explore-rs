use observations.csv
bayes, draws(2000) burnin(500) chains(4) seed(10101) prior(Intercept, normal(0,3.1622776601683795)) prior(x1, normal(0,3.1622776601683795)): regress y1 x1
estat bayes
predict response1, posterior_predictive std interval
bayes, draws(2000) burnin(500) chains(4) seed(20202) prior(Intercept, normal(0,3.1622776601683795)) prior(x2, normal(0,3.1622776601683795)): regress y2 x2
estat bayes
predict response2, posterior_predictive std interval
head 1
summarize response1 response2 response1_std response2_std

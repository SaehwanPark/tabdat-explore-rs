# Table 13.3 first design with one chain for direct replay.
use observations.csv
bayes, draws(50000) burnin(5000) chains(1) seed(10101): sureg (y1 x1) (y2 x2)
estat bayes
lincom y1__x1 - y2__x2
bayesplot density, saving("joint_density.svg") noopen
bayesplot autocorrelation, saving("joint_acf.svg") noopen
keep if row <= 10
drop y1 y2
predict mean1, xb interval level(90)
predict mean2, xb interval equation(y2) level(90)
predict response1, posterior_predictive std interval level(90)
predict response2, posterior_predictive std interval level(90) equation(y2)
predict unused, posterior_predictive saving("first.parquet")
predict unused, posterior_predictive saving("second.parquet") equation(y2)
export joint_predictions.csv

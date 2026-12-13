use ../binary-factor-design/binary_factor_data.csv
generate treated = 0
replace treated = 1 if x > 0
generate period = 0
replace period = 1 if id > 120
regress y ib(West).region##c.x i.region##c.treated i.region##i.period
lincom x + region_East__interaction__x
predict linear, xb
logit y ib(West).region##c.x i.region##c.treated i.region##i.period, robust
estat margins
estat margins, discrete(treated)
estat margins, factor(region)
estat margins, factor(period)
predict probability, pr interval
estimates store interacted
estimates table interacted
probit y ib(West).region##c.x i.region##c.treated i.region##i.period, cluster(cluster)
estat margins, factor(region)
predict probit_se, pr se
head 3

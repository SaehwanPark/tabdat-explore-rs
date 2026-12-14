# MMA 4.6.4 extension on comparable Chapter 24 household data.
use vietnam_ex1.dta
sql """
SELECT row_number() OVER () AS source_row, commune,
       lhhexp1::DOUBLE AS lntotal, lhhex12m::DOUBLE AS lnmed
FROM active
""" into households
isid source_row

# Use the author's full grid first. Compare sampling units on the same seven quantiles.
qregplot lnmed lntotal, coefficient(lntotal) quantiles(.05 .1 .15 .2 .25 .3 .35 .4 .45 .5 .55 .6 .65 .7 .75 .8 .85 .9 .95) seed(10101) reps(200) simultaneous saving("iid.svg") noopen title("Household spending slope by medical expenditure quantile")
qregplot lnmed lntotal, coefficient(lntotal) quantiles(.05 .1 .25 .5 .75 .9 .95) seed(10101) reps(200) simultaneous saving("matched.svg") noopen title("Household resampling on seven quantiles")
qregplot lnmed lntotal, coefficient(lntotal) quantiles(.05 .1 .25 .5 .75 .9 .95) seed(10101) reps(200) cluster(commune) simultaneous saving("cluster.svg") noopen title("Commune resampling on seven quantiles")

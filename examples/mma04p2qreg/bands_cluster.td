# Compare resampling units and pointwise versus joint limits.
use inputs.csv
isid row
qregplot y x z, coefficient(z) quantiles(.25 .5 .75) seed(918273) reps(80) simultaneous saving("iid.svg") noopen
qregplot y x z, coefficient(z) quantiles(.25 .5 .75) seed(918273) reps(80) cluster(group) simultaneous saving("cluster.svg") noopen
qregplot y x z, coefficient(z) quantiles(.25 .5 .75) seed(918273) reps(80) cluster(group) saving("pointwise.svg") noopen

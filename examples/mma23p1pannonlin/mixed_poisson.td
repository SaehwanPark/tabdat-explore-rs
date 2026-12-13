# MMA §23.3, named mixed comparison in companion order.
# Each run prepares and exports its own predictions. GEE is fitted once.
run native_conditional_fe.td
estimates store poisfe
run native_gamma_re.td
estimates store poisre
run native_normal_re.td
estimates store poisrenormal
run native_poisson_gee.td
estimates store poispa, covariance(working)
estimates store poispapan, covariance(sandwich)
estimates table poisfe poisre poisrenormal poispa poispapan

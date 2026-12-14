# Compare the three pooled variances and both panel likelihoods in book order.
poisson pharvis lnhhexp insurance sex age married illdays actdays injury illness educ
estimates store iid
poisson pharvis lnhhexp insurance sex age married illdays actdays injury illness educ, robust
estimates store robust
poisson pharvis lnhhexp insurance sex age married illdays actdays injury illness educ, cluster(commune)
estimates store cluster
predict pooled_mean, n
xtpoisson pharvis lnhhexp insurance sex age married illdays actdays injury illness educ, fe id(commune)
estimates store conditional
predict fe_mean, n
xtpoisson pharvis lnhhexp insurance sex age married illdays actdays injury illness educ, re id(commune)
estimates store gamma
predict re_mean, n
estimates table iid robust cluster conditional gamma

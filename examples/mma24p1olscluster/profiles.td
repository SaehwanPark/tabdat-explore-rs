# Eight ways to estimate uncertainty for a common household profile.
use vietnam.csv
isid source_row
panel commune source_row

xtreg lnexp12m lnhhexp age sex hhsize farm educ, be
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict between, xb interval level(90)
predict between_se, stdp

xtreg lnexp12m lnhhexp age sex hhsize farm educ, be robust
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict hc1, xb interval level(90)
predict hc1_se, stdp

xtreg lnexp12m lnhhexp age sex hhsize farm educ, fe
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict withinfit, xb interval level(90)
predict withinfit_se, stdp

xtreg lnexp12m lnhhexp age sex hhsize farm educ, re
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict swar, xb interval level(90)
predict swar_se, stdp

xtreg lnexp12m lnhhexp age sex hhsize farm educ, re cluster(commune)
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict swarunit, xb interval level(90)
predict swarunit_se, stdp

xtreg lnexp12m lnhhexp age sex hhsize farm educ, re vcmethod(equal_group_between)
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict equal, xb interval level(90)
predict equal_se, stdp

xtreg lnexp12m lnhhexp age sex hhsize farm educ, mle
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict ml, xb interval level(90)
predict ml_se, stdp

xtreg lnexp12m lnhhexp age sex hhsize farm educ, mle cluster(commune)
lincom _cons + 9.3 * lnhhexp + 45 * age + sex + 5 * hhsize + farm + 4 * educ
lincom farm + hhsize
test farm hhsize
test lnhhexp = 1
predict mlunit, xb interval level(90)
predict mlunit_se, stdp

export panel_profiles.csv

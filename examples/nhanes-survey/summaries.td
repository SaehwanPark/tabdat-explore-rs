# Public Stata survey manual example. Declare the design explicitly in this session.
use nhanes2d.dta
svyset psu [pweight=finalwgt], strata(strata)
svyset
svy: mean age height weight female
svy: total female rural
svy, subpop(female): mean age height weight
svy, subpop(female): mean heartatk
svy, subpop(female): total heartatk

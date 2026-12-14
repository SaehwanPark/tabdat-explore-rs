use censored.csv
isid source_row
stset duration, fail(failed=1)
sts list
sts list, na
sts gen surv = s
sts gen lbsurv = lb(s)
sts gen ubsurv = ub(s)
sts gen sesurv = se(s)
sts gen cumhaz = na
sts gen haz = h
sts gen lbhaz = lb(na)
sts gen ubhaz = ub(na)
sts gen sehaz = se(na)
sts gen failed_by = f
export censored_sts.csv

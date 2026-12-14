use strikes.csv
isid source_row
stset dur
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
export strikes_sts.csv

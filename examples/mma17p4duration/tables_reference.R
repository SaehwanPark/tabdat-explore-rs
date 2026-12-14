# Developer reference from the original DTA without reading generated columns.
library(foreign)
library(survival)
stopifnot(unname(tools::md5sum("ema1996.dta")) == "cc37709732a1d5b65f73536563ebbf3e")
d <- read.dta("ema1996.dta",convert.factors=FALSE)
stopifnot(nrow(d)==3343, sum(d$censor1)==1073, sum(d$spell)==20887,
          sum(rowSums(d[paste0("censor",1:4)])==0)==102)
cols <- c("spell",paste0("censor",1:4),"ui","reprate","disrate","tenure","logwage")
summary_row <- function(name) {
  v <- d[[name]]
  data.frame(variable=name, count=length(v), mean=mean(v), std_dev=sd(v),
             minimum=min(v), maximum=max(v))
}
out <- function(x,g) {
  m <- survfit(Surv(spell,censor1)~1, x, stype=1, ctype=1, conf.type="log-log")
  f <- summary(m,censored=TRUE)
  y <- vapply(f$time, function(t) sum(x$spell>=t), integer(1))
  n <- vapply(f$time, function(t) sum(x$spell==t & x$censor1==1), integer(1))
  stopifnot(all(y==f$n.risk),all(n==f$n.event))
  h <- f$cumhaz
  z <- qnorm(.975)
  se <- f$std.chaz
  data.frame(group=g, time=f$time, at_risk=y, failures=n, censored=f$n.censor,
    surv=f$surv, sesurv=f$std.err, lbsurv=f$lower, ubsurv=f$upper,
    cumhaz=h, secumhaz=se, lbcumhaz=h*exp(-z*se/h), ubcumhaz=h*exp(z*se/h))
}
tab <- rbind(out(d,"all"),out(subset(d,ui==0),"0"),out(subset(d,ui==1),"1"))
write.table(do.call(rbind,lapply(cols,summary_row)), "summary_ref.csv",
            sep=",",quote=FALSE,row.names=FALSE)
write.table(tab,"tables_ref.csv",sep=",",quote=FALSE,row.names=FALSE)
print(with(d, table(ui,censor1)))
print(tail(subset(tab,group=="all"),1))
print(table(tab$group))

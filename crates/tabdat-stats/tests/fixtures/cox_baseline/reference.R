# Development only. From this directory, run Rscript reference.R with survival 3.8-12.
library(survival)
options(digits=17)
getsteps <- function(t, d, level) {
  df <- data.frame(t,d)
  a <- survfit(Surv(t,d)~1, df, ctype=1,stype=1,conf.type="log-log",conf.int=level)
  b <- survfit(Surv(t,d)~1, df, ctype=1,stype=2,conf.type="log-log",conf.int=level)
  c <- coxph(Surv(t,d)~1, df, ties="breslow")
  cc <- survfit(c, conf.type="log-log",conf.int=level)
  stopifnot(isTRUE(all.equal(b$cumhaz, cc$cumhaz)),max(abs(b$surv-cc$surv))<1e-13)
  z <- qnorm((1+level)/2)
  ha <- b$cumhaz
  se <- b$std.chaz
  tab <- data.frame(t=a$time,risk=a$n.risk,d=a$n.event,jump=c(ha[1],diff(ha)),
    h=ha,hse=se,hl=ha*exp(-z*se/ha),hu=ha*exp(z*se/ha),
    s=b$surv,sse=b$surv*se,sl=b$lower,su=b$upper,
    k=a$surv,kse=summary(a,censored=TRUE)$std.err,kl=a$lower,ku=a$upper)
  attr(tab,"ll") <- c$loglik
  tab
}
t <- c(2,5,3,1,2,1,3,5,4,1,7,7)
d <- c(1,1,0,1,1,1,0,0,1,0,1,1)
g <- getsteps(t,d,.9)
stopifnot(nrow(g)==6)
write.table(g,"baseline.csv",quote=FALSE,sep=",",row.names=FALSE)

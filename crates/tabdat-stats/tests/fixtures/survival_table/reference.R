# Independent pointwise estimates for a shuffled, staggered-entry design.
# Run in an empty directory and compare both CSV files with this fixture.
library(survival)
d <- data.frame(
  a=c(2,0,0,1,0,2,0,3,0,4,4,0,0,1,0,2,0,0,3,0),
  t=c(5,2,4,3,5,6,1,5,4,6,7,2,5,3,1,4,3,5,6,5),
  d=c(1,1,0,1,0,1,0,0,1,1,0,0,1,0,0,0,1,1,0,0),
  g=rep(c("B","A"),10))
out <- function(x, label) {
  level <- .9
  fit <- survfit(Surv(a,t,d)~1, x, stype=1, ctype=1, conf.type="log-log",
                 conf.int=level, robust=FALSE)
  s <- summary(fit, censored=TRUE)
  y <- vapply(s$time,function(t)sum(x$a<t & t<=x$t),integer(1))
  e <- vapply(s$time,function(t)sum(x$t==t & x$d==1),integer(1))
  stopifnot(all(y==s$n.risk), all(e==s$n.event))
  H <- s$cumhaz
  se <- s$std.chaz
  z <- qnorm((1+level)/2)
  a <- s$std.err
  a[s$surv==0] <- NA_real_
  data.frame(group=label, time=s$time, risk=y, failures=e, censored=s$n.censor,
    jump=e/y, km=s$surv, kse=a, kl=ifelse(s$surv==1,1,s$lower),
    ku=ifelse(s$surv==1,1,s$upper), h=H, hse=se,
    hl=ifelse(H==0,0,H*exp(-z*se/H)), hu=ifelse(H==0,0,H*exp(z*se/H)))
}
tab <- rbind(out(d,"all"),out(subset(d,g=="A"),"A"),out(subset(d,g=="B"),"B"))
write.table(d,"input.csv",row.names=FALSE,quote=FALSE,sep=",")
write.table(tab,"reference.csv",row.names=FALSE,quote=FALSE,sep=",",na="")

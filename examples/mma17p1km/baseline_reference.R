# Development only. Rebuild all point and interval references on the original spells.
library(survival)
options(digits=17)
x <- read.csv("strikes.csv")
stopifnot(nrow(x)==566L, all(x$source_row==seq_len(nrow(x))), sum(x$dur)==24691)
x$d <- 1L
a <- survfit(Surv(dur,d) ~ 1, x, stype=1, ctype=1, conf.type="log-log")
b <- survfit(Surv(dur,d) ~ 1, x, stype=2, ctype=1, conf.type="log-log")
m <- coxph(Surv(dur,d) ~ 1, x, ties="breslow")
cc <- survfit(m, conf.type="log-log")
stopifnot(length(a$time)==141L, max(abs(b$cumhaz-cc$cumhaz))<1e-13,
  max(abs(b$surv-cc$surv))<1e-13, max(abs(b$std.chaz-cc$std.chaz))<1e-13)
h <- b$cumhaz
se <- b$std.chaz
z <- qnorm(.975)
tab <- data.frame(t=a$time, risk=a$n.risk, d=a$n.event, jump=c(h[1], diff(h)),
  h=h, hse=se, hl=h*exp(-z*se/h), hu=h*exp(z*se/h),
  s=b$surv, sse=summary(b)$std.err, sl=b$lower, su=b$upper,
  k=a$surv, kse=summary(a)$std.err, kl=a$lower, ku=a$upper)
write.table(tab, "strikes_ref.csv", quote=FALSE, sep=",", row.names=FALSE)
writeLines(sprintf("%.17g", m$loglik), "strikes_loglik.txt")
print(sapply(tab[match(x$dur,tab$t),c("k","h","jump","s")],
  function(v) c(length(v),mean(v),sd(v),min(v),max(v))))

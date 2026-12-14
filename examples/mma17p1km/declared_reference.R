# Developer reference for the all-failures streg path. Convert AFT parameters
# and the complete covariance, including log scale, to PH and log shape.
library(survival)
x <- read.csv("strikes.csv")
stopifnot(nrow(x) == 566L, sum(x$dur) == 24691, !anyNA(x))
fit <- survreg(Surv(dur, rep(1L, nrow(x))) ~ gdp, x, dist="weibull",
  control=survreg.control(rel.tolerance=1e-13, maxiter=50))
b <- -coef(fit) / fit$scale
J <- rbind(cbind(-diag(2) / fit$scale, -b), c(0, 0, -1))
V <- J %*% vcov(fit) %*% t(J)
writeLines(sprintf("%.17g", c(logLik(fit), b, -log(fit$scale), t(V))),
  "strikes_weibull.txt")

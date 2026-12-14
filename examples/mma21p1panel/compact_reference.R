#!/usr/bin/env Rscript
# Independent full-sample designs. The bootstrap references fit separate person copies.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2, !file.exists(args[2]))
here <- dirname(normalizePath(sub("^--file=", "", grep("^--file=", commandArgs(), value=TRUE))))
options(digits=17)
d <- read.table(args[1], col.names=c("y","x","kids","age","agesq","disab","id","year"))
stopifnot(nrow(d)==5320, all(d$id==rep(1:532,each=10)), all(d$year==rep(1979:1988,532)))
g <- d$id
mx <- ave(d$x,g)
my <- ave(d$y,g)
means <- aggregate(cbind(y,x)~id,d,mean)
pooled <- lm(y~x,d)
be <- lm(y~x,means)
within <- lm(I(y-my)~I(x-mx),d)
fe <- lm(y~x+factor(id), d, contrasts=list("factor(id)"="contr.sum"))
delta <- transform(d, dy=ave(y,id,FUN=function(v) c(NA,diff(v))),
  dx=ave(x,id,FUN=function(v) c(NA,diff(v))))
fd <- lm(dy~dx,subset(delta,year>1979))
gls <- plm::plm(y~x, data=d, index=c("id","year"), model="random", random.method="swar")
v <- unname(gls$ercomp$sigma2)
wg <- as.numeric(gls$ercomp$theta)
# The marginal likelihood reference also checks nlme and inverts the joint information.
ml <- new.env()
ml$commandArgs <- function(...) c(args[1],"float64")
invisible(capture.output(sys.source(file.path(here,"random_effects_ml_probe.R"), envir=ml)))
wm <- 1-exp(-ml$eta/2)
quasi <- function(w) lm(I(y-w*my)~I(x-w*mx),d)
designs <- list(pols=pooled, bextreg=be, within=within, fd=fd, gls=quasi(wg), ml=quasi(wm))
stopifnot(max(abs(resid(fe)-resid(within)))<1e-10,
  abs(coef(designs$gls)[2]-coef(gls)[2])<1e-10,
  abs(coef(designs$ml)[2]-ml$r$beta[2])<1e-10)
# Default uncertainty comes from the estimator. The table's robust uncertainty
# uses the two-column auxiliary regressions with the transformation held fixed.
cluster <- function(fit, group) sandwich::vcovCL(fit, cluster=group,type="HC1",cadjust=TRUE)
robust <- list(cluster(pooled,g),sandwich::vcovHC(be,type="HC1"),cluster(within,g),
  cluster(fd,g[d$year>1979]),cluster(designs$gls,g),cluster(designs$ml,g))
fits <- list(pooled,be,fe,fd,gls)
coefs <- rbind(do.call(rbind,lapply(fits,function(f) unname(coef(f)[1:2]))),ml$r$beta)
model_se <- sqrt(c(vapply(fits,function(f) vcov(f)[2,2],numeric(1)),ml$V[2,2]))
rss <- vapply(designs,deviance,numeric(1))
tss <- vapply(designs,function(f) sum((fitted(f)-mean(fitted(f)))^2)+deviance(f),numeric(1))
df <- vapply(designs,df.residual,integer(1))
df[3] <- df.residual(fe)
fixed <- means$y-coefs[3,1]-coefs[3,2]*means$x
out <- data.frame(model=names(designs), alpha=coefs[,1], beta=coefs[,2],
  robust_se=sqrt(vapply(robust,function(z) z[2,2],numeric(1))),
  default_se=model_se, r2=vapply(designs,function(f) summary(f)$r.squared,numeric(1)),
  rmse=sqrt(rss/df),rss=rss,tss=tss,
  sigma_u=c(0,NA,sd(fixed),NA,sqrt(v[2]),ml$su),
  sigma_e=c(sigma(pooled),NA,sigma(fe),NA,sqrt(v[1]),ml$se),
  theta=c(0,NA,1,NA,wg,wm), fit_n=vapply(designs,nobs,numeric(1)),
  residual_df=df,robust_df=c(531,530,531,531,531,531))
stopifnot(all(is.finite(as.matrix(out[!names(out) %in% c("model","sigma_e","sigma_u","theta")]))))
write.csv(out,args[2],row.names=FALSE,na="")

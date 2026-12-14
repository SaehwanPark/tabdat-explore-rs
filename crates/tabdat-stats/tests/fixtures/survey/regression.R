# Run in the survey fixture directory after reference.R.
suppressPackageStartupMessages(library(survey))
d <- read.csv("sample.csv")
design <- svydesign(ids=~unit,strata=~h,weights=~w,nest=TRUE,data=d)
df <- degf(design)
reference <- list()
for (member in 0:1) {
  z <- if (member == 0) design else subset(design,domain==1)
  fit <- svyglm(a ~ b+x,z)
  # Use the design degrees of freedom for both the sample and the domain.
  b <- coef(fit)
  V <- vcov(fit)
  t <- qt(.975,df)
  w <- c(1,2,-.25)
  lc <- svycontrast(fit,w)
  m <- coef(lc)+.75
  se <- unname(SE(lc))
  W <- drop(crossprod(b[-1],solve(V[-1,-1],b[-1])))
  y <- z$variables$a
  r2 <- 1-deviance(fit)/fit$null.deviance
  stopifnot(isTRUE(all.equal(r2,1-sum(weights(z)*residuals(fit,type="response")^2)/
      sum(weights(z)*(y-weighted.mean(y,weights(z)))^2))))
  values <- c(summary(fit,df.resid=df)$coefficients,confint(fit,ddf=df),
              V,r2,m,se,2*pt(-abs(m/se),df),m-t*se,m+t*se,W,W*(df-1)/(2*df))
  reference[[member+1]] <- sprintf("%.17g",values)
}
write.table(do.call(rbind,reference),"regression.csv",sep=",",quote=FALSE,
  col.names=FALSE,row.names=FALSE)

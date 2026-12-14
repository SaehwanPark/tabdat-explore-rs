# Run with the unmodified public Stata NHANES II extract.
suppressPackageStartupMessages(library(survey))
d <- readstata13::read.dta13("nhanes2f.dta",convert.factors=FALSE)
stopifnot(nrow(d)==10337, sum(is.na(d$zinc))==1148, all(d$age2==d$age^2),
          !anyNA(d[c("age","weight","female","black","orace","rural")]))
write_data <- function(name,x) {
  for (j in seq_along(x)) if (is.numeric(x[[j]])) x[[j]] <- sprintf("%.17g",x[[j]])
  write.table(x,paste0(name,"_ref.csv"),sep=",",quote=FALSE,row.names=FALSE)
}
write_data("sample",data.frame(sampl=d$sampl,female=d$female,w=d$finalwgt,
  missing=as.integer(is.na(d$zinc))))
predictions <- data.frame(sampl=d$sampl)
for (key in c("full","sub")) {
  sub <- key=="sub"
  included <- !is.na(d$zinc) | (sub & d$female==0)
  original <- svydesign(ids=~psuid,strata=~stratid,weights=~finalwgt,nest=TRUE,data=d[included,])
  target <- if (sub) subset(original,female==1) else original
  f <- if (sub) zinc~age+I(age^2)+weight+black+orace+rural else
    zinc~age+I(age^2)+weight+female+black+orace+rural
  fit <- svyglm(f,target)
  df <- degf(original)
  stopifnot(df==31,nobs(fit)==if(sub) 4820 else 9189)
  V <- vcov(fit)
  co <- summary(fit,df.resid=df)$coefficients
  ci <- confint(fit,ddf=df)
  names <- c("intercept","age","age2",rownames(co)[-(1:3)])
  fit_table <- data.frame(name=names,value=co[,1],se=co[,2],t=co[,3],p=co[,4],
    lower=ci[,1],upper=ci[,2],unname(V))
  write_data(key,fit_table)
  # Age derivative at 40, and the survey-adjusted F for two restrictions.
  m <- svycontrast(fit,c(age=1,"I(age^2)"=80))
  slope <- coef(m)
  se <- unname(SE(m))
  critical <- qt(.975,df)
  delta <- coef(fit)[2:3]
  W <- drop(crossprod(delta,solve(V[2:3,2:3],delta)))
  Fstat <- W*(df-1)/(2*df)
  tests <- data.frame(n=nrow(original),pop=sum(weights(original)),members=nrow(target),
    size=sum(weights(target)),df,r2=1-deviance(fit)/fit$null.deviance,estimate=slope,
    standard_error=se,statistic=slope/se,p_value=2*pt(-abs(slope/se),df),
    ci_lower=slope-critical*se,ci_upper=slope+critical*se,Fstat,pf=pf(Fstat,2,df-1,lower.tail=FALSE))
  write_data(paste0(key,"_tests"),tests)
  # Evaluate the fitted curve on every predictor row, including nonrespondents.
  X <- model.matrix(delete.response(terms(fit)),d)
  eta <- drop(X%*%coef(fit))
  std <- sqrt(rowSums((X%*%V)*X))
  predictions[[paste0(key,"_mean")]] <- eta
  predictions[[paste0(key,"_se")]] <- std
  predictions[[paste0(key,"_mean_lower")]] <- eta-critical*std
  predictions[[paste0(key,"_mean_upper")]] <- eta+critical*std
  print(tests,digits=10)
}
write_data("predictions",predictions)

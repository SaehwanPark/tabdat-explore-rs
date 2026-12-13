#!/usr/bin/env Rscript
# Development only. Unit means, all covariance elements, tests and correlations.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2, !file.exists(args[2]))
here <- dirname(normalizePath(sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))))
d <- read.table(args[1],col.names=c("lnhr","lnwg","kids","ageh","agesq","disab","id","year"))
stopifnot(nrow(d)==5320, all(d$id==rep(1:532,each=10)),all(d$year==rep(1979:1988,532)))
ragged <- read.csv(file.path(here,"../../tests/fixtures/mma21_between/unbalanced.csv"))
stopifnot(dir.create(args[2]))
reference <- function(data,y,x,w,tag) {
  keep <- apply(data[c(y,x)],1,function(row) all(is.finite(row)))
  src <- data[keep,]
  b <- aggregate(src[c(y,x)],list(id=src$id),mean)
  b <- b[match(unique(src$id),b$id),]
  b$size <- tabulate(match(src$id,b$id),nbins=nrow(b))
  fit <- lm(reformulate(x,y),data=b)
  beta <- unname(coef(fit))
  df <- df.residual(fit)
  p <- length(x)
  tval <- qt(.975,df)
  b$xb <- fitted(fit)
  b$residual <- resid(fit)
  xb <- predict(fit,newdata=src)
  center <- function(values) values-ave(values,src$id)
  summary <- summary(fit)
  stopifnot(df==nrow(b)-p-1)
  write.csv(b,file.path(args[2],paste0(tag,"_means.csv")),row.names=FALSE)
  records <- list()
  put <- function(field,value) {
    stopifnot(length(value)==1,is.finite(value))
    records[[length(records)+1]] <<- data.frame(field,value=unname(value))
  }
  for(i in 1:2) {
    V <- if(i==1) vcov(fit) else sandwich::vcovHC(fit,type="HC1")
    se <- sqrt(diag(V))
    z <- beta/se
    Fstat <- drop(crossprod(beta[-1],solve(V[-1,-1,drop=FALSE],beta[-1])))/p
    put("slope_test_p_value",pf(Fstat,p,df,lower.tail=FALSE))
    put("within_correlation_squared",cor(center(src[[y]]),center(xb))^2)
    put("overall_correlation_squared",cor(src[[y]],xb)^2)
    put("covariance_correction",if(i==1) 1 else nrow(b)/df)
    vals <- c(observation_count=nrow(b),parameter_count=p+1,degrees_of_freedom=df,
      r_squared=summary$r.squared,adjusted_r_squared=summary$adj.r.squared,
      root_mse=sigma(fit),residual_sum_of_squares=deviance(fit),
      total_sum_of_squares=sum((b[[y]]-mean(b[[y]]))^2),f_statistic=Fstat,
      log_likelihood=as.numeric(logLik(fit)))
    for(k in names(vals)) put(paste0("mean_fit/",k),vals[k])
    for(j in seq_along(beta)) {
      values <- c(value=beta[j],standard_error=unname(se[j]),statistic=unname(z[j]),
        p_value=2*pt(-abs(unname(z[j])),df))
      for(k in names(values)) put(paste("coefficients",j-1,k,sep="/"),values[k])
      for(k in seq_along(beta)) put(paste("covariance_matrix",j-1,k-1,sep="/"),V[j,k])
      for(k in 1:2) put(paste("confidence_intervals_95",j-1,k-1,sep="/"),
                        beta[j]+c(-1,1)[k]*tval*se[j])
    }
    point <- sum(w*beta)
    error <- sqrt(drop(crossprod(w,V%*%w)))
    test <- point/error
    l <- c(estimate=point,standard_error=error,statistic=test,p_value=2*pt(-abs(test),df),
           ci_lower=point-tval*error,ci_upper=point+tval*error,df_residual=df)
    for(k in names(l)) put(paste0("lincom/",k),l[k])
    write.csv(do.call(rbind,records),file.path(args[2],paste0(tag,i,".csv")),row.names=FALSE)
    records <- list()
  }
}
reference(d,"lnhr","lnwg",c(1,2.5),"mom")
reference(ragged,"y",c("x","z"),c(1,2,-1),"ragged")

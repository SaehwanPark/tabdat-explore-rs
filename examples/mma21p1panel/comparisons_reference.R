#!/usr/bin/env Rscript
# Development only. Read the original whitespace file independently of the converter.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2, !file.exists(args[2]))
here <- dirname(normalizePath(sub("^--file=", "", grep("^--file=", commandArgs(), value=TRUE))))
options(digits=17)
d <- read.table(args[1], col.names=c("lnhr","lnwg","kids","ageh","agesq","disab","id","year"))
stopifnot(nrow(d)==5320, all(d$id==rep(1:532,each=10)), all(d$year==rep(1979:1988,532)))
n <- nrow(d)
d$source_row <- seq_len(n)
b <- aggregate(cbind(lnhr,lnwg)~id, d, mean)
fd <- transform(d, dlnhr=ave(lnhr,id,FUN=function(x) c(NA,diff(x))),
  dlnwg=ave(lnwg,id,FUN=function(x) c(NA,diff(x))))
f <- subset(fd,year>1979)
pooled <- lm(lnhr~lnwg,d)
between <- lm(lnhr~lnwg,b)
dif <- lm(dlnhr~dlnwg,f)
# Equal person lengths make sum contrasts the normalized level intercept.
fe <- lm(lnhr~lnwg+factor(id), d, contrasts=list("factor(id)"="contr.sum"))
gls <- plm::plm(lnhr~lnwg, data=d, index=c("id","year"), model="random", random.method="swar")
pa <- gee::gee(lnhr~lnwg, id=id, data=d, family=gaussian(), corstr="exchangeable",
  b=unname(coef(pooled)), v4.4compat=TRUE, tol=1e-13, maxiter=100, silent=TRUE)
stopifnot(pa$error==0, pa$iterations<100)

# Reuse the independent profiled-ML root, full observed Hessian and nlme check.
probe <- function(storage) {
  env <- new.env()
  env$commandArgs <- function(...) c(args[1], storage)
  invisible(capture.output(sys.source(file.path(here,"random_effects_ml_probe.R"), envir=env)))
  env
}
ml <- probe("float64")
single <- probe("float32")
entries <- list()
put <- function(model,field,value) {
  stopifnot(all(is.finite(value)),length(value)==1)
  entries[[length(entries)+1]] <<- data.frame(model,field,value=unname(value))
}
fit <- function(name,beta,V,df=Inf) {
  se <- sqrt(diag(V))
  z <- beta/se
  for(i in 1:2) {
    for(j in 1:2) put(name,paste("covariance_matrix",i-1,j-1,sep="/"),V[i,j])
    values <- c(value=unname(beta[i]),standard_error=unname(se[i]),
      statistic=unname(z[i]),p_value=2*pt(-abs(unname(z[i])),df))
    for(k in names(values)) put(name,paste("coefficients",i-1,k,sep="/"),values[k])
  }
}
ols <- function(name,model,groups=NULL) {
  fit(paste0(name,"iid"),coef(model),vcov(model),df.residual(model))
  if(!is.null(groups)) {
    fit(paste0(name,"het"),coef(model),sandwich::vcovHC(model,type="HC1"),df.residual(model))
    fit(paste0(name,"panel"),coef(model),sandwich::vcovCL(model,cluster=groups,type="HC1"),
      length(unique(groups))-1)
  }
}
ols("pols",pooled,d$id)
ols("be",between)
ols("fdiff",dif,f$id)
fit("feiid",coef(fe)[1:2],vcov(fe)[1:2,1:2],df.residual(fe))
fit("reglsiid",coef(gls),vcov(gls))
fit("remleiid",ml$r$beta,ml$V[1:2,1:2])
fit("paiid",coef(pa),pa$naive.variance)
put("remleiid","log_likelihood",ml$r$ll)
put("diagnostic","binary32_ml_ll",single$r$ll)
for(key in c("sigma_u","sigma_e")) {
  sd <- if(key=="sigma_u") ml$su else sqrt(ml$r$a)
  grad <- if(key=="sigma_u") ml$gu else ml$ge
  se <- sqrt(drop(t(grad)%*%ml$V%*%grad))
  for_field <- c(estimate=sd,standard_error=se,estimate_se_ratio=sd/se)
  for(k in names(for_field)) put("remleiid",paste("linear_panel_statistics",key,k,sep="/"),for_field[k])
}
stats <- function(basis,model,y,source_n) {
  r <- deviance(model)
  total <- sum((y-mean(y))^2)
  vals <- c(source_n=source_n,fit_n=nobs(model),gaussian_profile_ll=as.numeric(logLik(model)),
    r_squared=1-r/total,basis_ss=total,rss=r,model_ss=total-r,
    rmse=sigma(model),rmse_df=df.residual(model))
  for(k in names(vals)) put(basis,k,vals[k])
}
stats("pooled",pooled,d$lnhr,n)
stats("between",between,b$lnhr,n)
stats("within",fe,d$lnhr-b$lnhr[d$id],n)
stats("differences",dif,f$dlnhr,nrow(f))
put("within","printed_tss",sum((d$lnhr-mean(d$lnhr))^2))
for(name in c("pooled","differences")) put(name,"cluster_df",nrow(b)-1)
X <- model.matrix(pooled)
pred <- data.frame(d[c("source_row","id","year","lnhr","lnwg")],
  pooled_xb=fitted(pooled),pooled_e=resid(pooled),fe_xbu=fitted(fe),fe_e=resid(fe),
  gls_xb=drop(X%*%coef(gls)),ml_xb=drop(X%*%ml$r$beta),pa_xb=fitted(pa),
  mean_lnhr=b$lnhr[d$id],between_xb=fitted(between)[d$id],between_e=resid(between)[d$id],
  fd[c("dlnhr","dlnwg")],fd_xb=predict(dif,newdata=fd))
pred$fd_e <- pred$dlnhr-pred$fd_xb
stopifnot(dir.create(args[2]))
write.csv(do.call(rbind,entries),file.path(args[2],"reference.csv"),row.names=FALSE)
write.csv(pred,file.path(args[2],"predictions.csv"),row.names=FALSE,na="")

#!/usr/bin/env Rscript
# Independent OLS and HC1 reference for the NSW experimental benchmark.
args <- commandArgs(TRUE)
if (length(args)!=2) stop("usage: Rscript experiment_reference.R source-directory reference")
file <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE)[1])
source(file.path(dirname(normalizePath(file)),"source.R"))
d0 <- read_arm_data(file.path(args[1],"nswre74_control.dta"),260)
d1 <- read_arm_data(file.path(args[1],"nswre74_treated.dta"),185)
stopifnot(all(d0$treat==0),all(d1$treat==1))
d <- rbind(d0,d1)
check_ascii(d,file.path(args[1],"nswre74_all.asc"))
out <- args[2]
stopifnot(!file.exists(out),dir.create(out))
save_table <- function(x,name) write.csv(x,file.path(out,paste0(name,".csv")),row.names=FALSE)
write_summaries(d,out)

m <- lm(re78~treat,d)
summary_m <- summary(m)
X <- model.matrix(m)
df <- df.residual(m)
n <- nrow(X)
stopifnot(df==443,m$rank==2,all.equal(unname(coef(m)[2]),mean(d1$re78)-mean(d0$re78)))
B <- solve(crossprod(X))
hc1 <- n/df*B%*%crossprod(X*residuals(m))%*%B
V <- list(nonrobust=vcov(m),robust=hc1)
rss <- deviance(m)
tss <- sum((d$re78-mean(d$re78))^2)
save_table(data.frame(n=n,model_ss=tss-rss,residual_ss=rss,total_ss=tss,
  residual_ms=rss/df,total_ms=tss/(n-1),r_squared=summary_m$r.squared,
  adjusted_r_squared=summary_m$adj.r.squared,root_mse=summary_m$sigma,
  log_likelihood=as.numeric(logLik(m)),statistic=unname(summary_m$fstatistic[1]),
  p_value=pf(summary_m$fstatistic[1],1,df,lower.tail=FALSE)),"fit")
coefficients <- lapply(names(V),function(method) {
  v <- V[[method]]
  b <- coef(m)
  se <- sqrt(diag(v))
  data.frame(covariance=method,name=c("intercept","treat"),value=b,
    standard_error=se,statistic=b/se,p_value=2*pt(-abs(b/se),df),
    ci_lower=b-qt(.975,df)*se,ci_upper=b+qt(.975,df)*se,
    v_intercept=v[,1],v_treat=v[,2])
})
save_table(do.call(rbind,coefficients),"coefficients")
save_table(data.frame(file_row=c(seq_len(nrow(d0)),seq_len(nrow(d1))),d,fitted=fitted(m)),"rows")
print(do.call(rbind,coefficients)[,1:6])

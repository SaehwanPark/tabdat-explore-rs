# Independent R reference for the three Table 15.2 designs and the
# income-only conditional encoding. Compute derivatives by complex steps.
args <- commandArgs(TRUE)
stopifnot(length(args)==2)
out <- args[2]
options(digits=17)
library(survival)
w <- read.csv(args[1])
stopifnot(nrow(w)==1182L, identical(w$source_row,seq_len(1182L)))
d <- do.call(rbind,lapply(1:4,function(j) {
  label <- c("beach","pier","private","charter")[j]
  data.frame(id=w$source_row,alt=j,chosen=as.integer(w$mode==j),
    p=w[[paste0("p",label)]],q=w[[paste0("q",label)]],income=w$income/1000)
}))
d <- d[order(d$id,d$alt),]
for (k in 2:4) {
  d[[paste0("dummy",k)]] <- as.integer(d$alt==k)
  d[[paste0("d",k,"y")]] <- as.integer(d$alt==k)*d$income
}
control <- coxph.control(eps=1e-12,toler.chol=1e-14,iter.max=100)
# Each decision contributes one event, so exact conditional risk-set
# likelihood estimates the utility parameters on the same units.
encoded <- clogit(chosen~dummy2+dummy3+dummy4+d2y+d3y+d4y+strata(id),d,
                  method="exact",control=control)
attributes <- clogit(chosen~p+q+strata(id),d,method="exact",control=control)
combined <- clogit(chosen~p+q+dummy2+dummy3+dummy4+d2y+d3y+d4y+strata(id),d,
                   method="exact",control=control)
save_csv <- function(data,file) {
  write.csv(data,file.path(out,file),quote=FALSE,row.names=FALSE)
}
controls <- list()
fit_controls <- function(model,b,V,LL) {
  for (key in c("coefficients","covariance_matrix","log_likelihood")) {
    value <- switch(key,coefficients=b,covariance_matrix=as.vector(t(V)),log_likelihood=LL)
    controls[[length(controls)+1L]] <<- data.frame(model=model,key=key,i=seq_along(value),value=value)
  }
}
limits <- function(fit,frame) {
  b <- coef(fit)
  V <- vcov(fit)
  X <- as.matrix(frame[names(b)])
  probability <- function(beta) {
    z <- matrix(exp(X%*%beta),nrow=4)
    as.vector(sweep(z,2,colSums(z),"/"))
  }
  p <- probability(b)
  # No analytic softmax gradient or optimizer from the application is used.
  G <- vapply(seq_along(b),function(j) {
    beta <- as.complex(b)
    beta[j] <- beta[j] + 1i*1e-20
    Im(probability(beta))/1e-20
  },numeric(length(p)))
  se <- sqrt(rowSums((G%*%V)*G))
  width <- qnorm(.95)*se/(p*(1-p))
  index <- drop(X%*%b)
  sd <- sqrt(rowSums((X%*%V)*X))
  data.frame(id=frame$id,alternative=frame$alt,probability=p,se=se,
    lower=plogis(qlogis(p)-width),upper=plogis(qlogis(p)+width),
    xb=index,xs=sd,xlo=index-qnorm(.975)*sd,xhi=index+qnorm(.975)*sd)
}
for (model in c("encoded","attributes","combined")) {
  fit <- get(model)
  stopifnot(!anyNA(coef(fit)),all(is.finite(vcov(fit))))
  pred <- limits(fit,d)
  stopifnot(max(abs(pred$probability-predict(fit,type="expected")))<1e-12)
  save_csv(pred,paste0(model,".csv"))
  fit_controls(model,coef(fit),vcov(fit),as.numeric(logLik(fit)))
}
# The six dummy/interaction coefficients reordered into three MNL blocks.
j <- c(1,4,2,5,3,6)
fit_controls("mnl",coef(encoded)[j],vcov(encoded)[j,j],as.numeric(logLik(encoded)))
d$p <- d$p + (d$alt==4)
save_csv(limits(combined,d),"revised.csv")
save_csv(do.call(rbind,controls),"fits.csv")

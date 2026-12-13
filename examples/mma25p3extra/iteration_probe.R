# A diagnostic for the printed iteration trace. Never used in the main fit.
# Compute the ninth coefficient vector from iteration eight's information.
# Tiny modeled failure probabilities contribute zero only for this probe.
replay <- function(d,vars,label,out) {
  X <- cbind(intercept=1,as.matrix(d[vars]))
  t <- d$treat
  ll <- function(b) {
    z <- drop(X%*%b)*(1-2*t)
    -sum(pmax(z,0)+log1p(exp(-abs(z))))
  }
  b <- c(qlogis(mean(t)),rep(0,length(vars)))
  history <- numeric()
  for (i in 0:8) {
    p <- plogis(drop(X%*%b))
    small <- p<sqrt(.Machine$double.eps) & t==0
    p[small] <- 0
    history <- c(history,ll(b))
    V <- solve(crossprod(X,X*(p*(1-p))))
    step <- drop(V%*%crossprod(X,t-p))
    h <- 1
    while (ll(b+h*step)<ll(b)-1e-10 && h>1e-10) h <- h/2
    stopifnot(h>1e-10)
    b <- b+h*step
  }
  se <- sqrt(diag(V))
  z <- b/se
  s <- data.frame(name=colnames(X),value=b,standard_error=se,statistic=z,
    p_value=2*pnorm(-abs(z)),confidence_lower=b-qnorm(.975)*se,confidence_upper=b+qnorm(.975)*se)
  save_probe <- function(x,suffix) write.csv(x,file.path(out,paste0(label,"_probe_",suffix,".csv")),
    row.names=FALSE,na="")
  save_probe(s,"coefficients")
  save_probe(data.frame(step=0:8,log_likelihood=history,small=sum(small)),"iterations")
  # Evaluate all fitted probabilities, including the tiny ones. Compare
  # memberships before using the diagnostic distribution for any display.
  p <- plogis(drop(X%*%b))
  for (restricted in c(TRUE,FALSE)) {
    suffix <- if (restricted) "support" else "full"
    grid <- stratify(p,t,5,restricted)
    stopifnot(identical(unname(grid$id),unname(d[[paste0(label,"_",suffix,"_block")]])))
  }
  save_probe(data.frame(probability=p),"scores")
}

# Developer reference for (start, stop] risk sets and clustered Cox inference.
library(survival)

save_rows <- function(data, file) {
  out <- as.data.frame(data)
  for (j in seq_along(out)) if (is.numeric(out[[j]])) {
    out[[j]] <- ifelse(is.na(out[[j]]), "", sprintf("%.17g", out[[j]]))
  }
  write.table(out,file,sep=",",quote=FALSE,row.names=FALSE,na="")
}

reference <- function(d, xvars) {
  save_rows(d, "observations.csv")
  d <- read.csv("observations.csv")
  n <- nrow(d)
  groups <- length(unique(d$id))
  stopifnot(!anyNA(d),all(0 <= d$start & d$start < d$stop),all(d$event %in% 0:1))
  X <- as.matrix(d[xvars])
  formula <- reformulate(xvars, response="Surv(start,stop,event)")
  fit <- coxph(formula, data=d, ties="breslow", cluster=id, nocenter=NULL,
    control=coxph.control(eps=1e-12,toler.chol=1e-14,iter.max=100))
  b <- coef(fit)
  centered <- sweep(X,2,colMeans(X))
  xb <- drop(X %*% b)
  eta <- drop(centered %*% b)
  weights <- exp(eta)
  times <- sort(unique(d$stop[d$event==1]))
  # Rebuild risk membership directly at each failure time. This also checks
  # Breslow increments, KP roots and the full compensator in the row scores.
  at <- outer(d$start,times,"<") & outer(d$stop,times,">=")
  dead <- outer(d$stop,times,"==") & (d$event==1)
  Y <- colSums(at)
  D <- colSums(dead)
  denom <- colSums(at * weights)
  jump <- D / denom
  B <- matrix(0,n,ncol(X))
  kp <- numeric(length(times))
  for (k in seq_along(times)) {
    risk <- at[,k]
    fail <- dead[,k]
    weighted <- weights * risk
    diff <- sweep(X,2,colSums(X * weighted)/denom[k])
    B <- B + diff * (as.numeric(fail) - weighted*jump[k])
    w <- weights[fail]
    nonfail <- sum(weights[risk & !fail])
    if (nonfail == 0) kp[k] <- Inf else {
      f <- function(lambda) sum(w/expm1(w*lambda))-nonfail
      kp[k] <- uniroot(f,c(1e-15,length(w)/nonfail+1),tol=1e-14)$root
    }
  }
  check <- function(x,y) stopifnot(max(abs(x-y)/(1+abs(y))) < 1e-9)
  V <- fit$naive.var
  cluster <- fit$var * groups/(groups-1)
  check(cluster, crossprod(rowsum(B,d$id)%*%V) * groups/(groups-1))
  robust <- crossprod(B%*%V) * n/(n-1)
  H <- drop(at%*%jump)*weights
  kp_s <- vapply(seq_len(n),function(i) exp(-weights[i]*sum(kp[at[i,]])),numeric(1))
  check(d$event-H,resid(fit,type="martingale"))
  check(H,predict(fit,type="expected"))
  check(sum(H),sum(D))
  check(fit$loglik[2],sum(eta[d$event==1])-sum(D*log(denom)))
  check(fit$loglik[1],-sum(D*log(Y)))
  check(summary(survfit(fit,newdata=as.data.frame(as.list(colMeans(X))),se.fit=FALSE),
    times=times)$cumhaz,cumsum(jump))
  baseline <- data.frame(time=times,Y,D,jump,H=cumsum(jump),S=exp(-cumsum(jump)),
                         kp=exp(-cumsum(kp)))
  save_rows(baseline,"baseline.csv")
  jumps <- weights*c(0,jump)[match(d$stop,times,nomatch=0)+1]
  pred <- data.frame(row=seq_len(n),xb,H,S=exp(-H),kp=kp_s,jump=jumps,
                     martingale=d$event-H)
  save_rows(pred,"predictions.csv")
  for (kind in c("model","robust","cluster")) {
    covar <- switch(kind,model=V,robust=robust,cluster=cluster)
    se <- sqrt(diag(covar))
    z <- b/se
    half <- qnorm(.975)*se
    save_rows(data.frame(term=xvars,center=colMeans(X),b,se,z,p=2*pnorm(-abs(z)),
      lower=b-half,upper=b+half,unname(covar)),paste0(kind,".csv"))
    wald <- drop(crossprod(b,solve(covar,b)))
    lr <- 2*diff(fit$loglik)
    info <- data.frame(n,groups,events=sum(D),knots=length(times),null=fit$loglik[1],
      ll=fit$loglik[2],lr,lrp=pchisq(lr,length(b),lower.tail=FALSE),
      wald,wp=pchisq(wald,length(b),lower.tail=FALSE))
    save_rows(info,paste0(kind,"_summary.csv"))
    if(kind=="cluster") {
      print(info,digits=10)
      print(data.frame(b,se,z,p=2*pnorm(-abs(z))),digits=10)
    }
  }
}

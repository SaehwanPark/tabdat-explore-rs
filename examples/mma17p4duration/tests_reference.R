# Independent development audit. The risk sets use a direct scan at each
# observed event time. The covariance is that of a sample without replacement
# from the finite population of group indicators in each set.
library(survival)
library(foreign)
stopifnot(unname(tools::md5sum("ema1996.dta"))=="cc37709732a1d5b65f73536563ebbf3e")
x <- read.dta("ema1996.dta",convert.factors=FALSE)
stopifnot(nrow(x)==3343L, sum(x$censor1)==1073, sum(x$spell)==20887,
          all(x$ui %in% 0:1), all(x$female %in% 0:1))
one <- function(stratify,method) {
  groups <- if (stratify) split(x,x$female) else list(x)
  obs <- expct <- u <- numeric(2)
  v <- matrix(0,2,2)
  times <- informative <- 0
  for (g in groups) {
    weight <- 1
    for (t in sort(unique(g$spell[g$censor1==1]))) {
      risk <- subset(g,spell>=t)
      events <- subset(g,spell==t & censor1==1)
      n <- nrow(risk)
      d <- nrow(events)
      z <- cbind(1-risk$ui,risk$ui)
      observed <- c(sum(events$ui==0),sum(events$ui==1))
      expected <- d*colMeans(z)
      weight <- switch(method, logrank=1, wilcoxon=n, tware=sqrt(n), peto=weight*(1-d/(n+1)))
      obs <- obs+observed
      expct <- expct+expected
      u <- u+weight*(observed-expected)
      times <- times+1
      if (n>d && length(unique(risk$ui))==2) {
        informative <- informative+1
        v <- v+weight^2*d*(1-d/n)*cov(z)
      }
    }
  }
  chi <- u[1]^2/v[1,1]
  p <- pchisq(chi,1,lower.tail=FALSE)
  if (method=="logrank") {
    fit <- if(stratify) survdiff(Surv(spell,censor1)~ui+strata(female),x) else survdiff(Surv(spell,censor1)~ui,x)
    stopifnot(max(abs(rowSums(as.matrix(fit$obs))-obs))==0,
              max(abs(rowSums(as.matrix(fit$exp))-expct))<1e-10,
              max(abs(fit$var-v))<1e-10,abs(fit$chisq-chi)<1e-10)
  }
  data.frame(strata=length(groups),method,group=0:1,n=as.integer(table(x$ui)),times,
             informative,observed=obs,expected=expct,score=u,v,chi,p)
}
results <- do.call(rbind,lapply(c(FALSE,TRUE),function(stratify)
  do.call(rbind,lapply(c("logrank","wilcoxon","tware","peto"),function(m) one(stratify,m)))))
write.table(results, "tests_ref.csv", sep=",", quote=FALSE, row.names=FALSE)
print(results[results$group==0,])

# Independent conditional logit reference. Run in a fresh results directory.
# Pass the source MOM.dat or use --fixture to regenerate the synthetic case.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==1L)
options(digits=17)
suppressPackageStartupMessages(library(survival))
if (args[1]=="--fixture") {
  set.seed(437)
  id <- rep(1:54,1+(1:54)%%8)
  t <- ave(id,id,FUN=seq_along)
  n <- length(id)
  x <- rnorm(n)
  w <- runif(n,-2,2)
  y <- rbinom(n,1,plogis(0.65*x-0.45*w+rnorm(54)[id]))
  data <- data.frame(id,t,y,x,w)
  write.csv(data[order(t,id),],"inputs.csv",row.names=FALSE,quote=FALSE)
  d <- read.csv("inputs.csv")
  predictors <- c("x","w")
} else {
  d <- read.table(args[1],col.names=c("lnhr","lnwg","kids","ageh","agesq","disab","id","year"))
  stopifnot(nrow(d)==5320L,all(table(d$id)==10L),all(complete.cases(d)),
            !anyDuplicated(d[c("id","year")]),all(d$disab %in% 0:1))
  predictors <- c("lnhr","lnwg","kids","ageh")
  d$y <- d$disab
}
groups <- split(seq_len(nrow(d)),d$id)
varies <- vapply(groups,function(i) length(unique(d$y[i]))==2L,logical(1))
informative <- groups[varies]
g <- length(informative)
used <- sort(unlist(informative,use.names=FALSE))
f <- reformulate(c(predictors,"strata(id)"),response="y")
model <- clogit(f,data=d[used,],method="exact",control=coxph.control(
  eps=1e-13,toler.chol=1e-14,iter.max=100))
X <- as.matrix(d[predictors])
b <- coef(model)
eta <- drop(X %*% b)
p <- length(b)
info <- matrix(0,p,p)
scores <- matrix(0,g,p)
prob <- d$y
ll <- 0
null <- 0
for (j in seq_along(informative)) {
  i <- informative[[j]]
  cases <- sum(d$y[i])
  # Enumerate all subsets of the observed size, including ties with
  # multiple successes. No recursive routine is used in this calculation.
  sets <- t(combn(length(i),cases,FUN=function(which) as.numeric(seq_along(i) %in% which)))
  features <- sets %*% X[i,,drop=FALSE]
  logw <- drop(features %*% b)
  logden <- max(logw)+log(sum(exp(logw-max(logw))))
  weights <- exp(logw-logden)
  prob[i] <- drop(weights %*% sets)
  mean_feature <- drop(weights %*% features)
  centered <- sweep(features,2,mean_feature)
  info <- info + crossprod(centered*sqrt(weights))
  scores[j,] <- drop(d$y[i] %*% X[i,,drop=FALSE])-mean_feature
  ll <- ll + sum(eta[i]*d$y[i])-logden
  null <- null-log(nrow(sets))
}
V <- solve(info)
stopifnot(max(abs(colSums(scores))) < 1e-7,
  max(abs(V-vcov(model)))<1e-9,abs(ll-model$loglik[2])<1e-9,
  abs(null-model$loglik[1])<1e-9)
robust <- V %*% crossprod(scores) %*% t(V)*g/(g-1)
report <- function(covariance) {
  se <- sqrt(diag(covariance))
  z <- b/se
  c(nrow(d),length(used),length(groups),g,sum(d$y[used]),ll,null,
    rbind(b,se,z,2*pnorm(-abs(z)),b-qnorm(.975)*se,b+qnorm(.975)*se),
    t(covariance))
}
output <- data.frame(model=report(V),cluster=report(robust))
write.csv(output,"reference.csv",row.names=FALSE,quote=FALSE)
write.csv(data.frame(xb=eta,pr=prob,residuals=d$y-prob),"predictions.csv",row.names=FALSE,quote=FALSE)
print(c(n=nrow(d),used=length(used),groups=length(groups),informative=g,
        ones=sum(d$y[used]),ll=ll,null=null))
print(cbind(b,se=sqrt(diag(V)),robust=sqrt(diag(robust))))

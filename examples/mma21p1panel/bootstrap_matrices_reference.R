#!/usr/bin/env Rscript
# Development-only independent fits and sensitivity to reused panel labels.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2)
out <- args[2]
d <- read.table(args[1],col.names=c("y","x","kids","ageh","agesq","disab","id","year"))
d <- d[order(d$id,d$year),]
G <- length(unique(d$id))
stopifnot(G>=3, G<=532, nrow(d)==10*G, all(d$id==rep(1:G,each=10)), all(d$year==rep(1979:1988,G)))
X <- matrix(d$x,ncol=10,byrow=TRUE)
Y <- matrix(d$y,ncol=10,byrow=TRUE)
mx <- rowMeans(X)
my <- rowMeans(Y)
dx <- X-mx
dy <- Y-my
draws <- read.csv(file.path(out,"gls","draws.csv"))
stopifnot(identical(draws$replicate,rep(1:500,each=G)),
  identical(draws$position,rep(1:G,500)), all(draws$index0 %in% 0:(G-1)))
ref <- lapply(c("fe","gls","ml"), function(method) {
  file <- function(name) file.path(out,method,paste0(name,".csv"))
  stopifnot(identical(draws,read.csv(file("draws"))))
  tab <- read.csv(file("refits"))
  stopifnot(identical(tab$replicate,0:500))
  as.matrix(tab[c("slope","intercept")])
})
index <- rbind(1:G,matrix(draws$index0+1L,ncol=G,byrow=TRUE))
pair <- function(x,y) {
  model <- lm.fit(cbind(1,as.vector(x)),as.vector(y))
  stopifnot(model$rank==2)
  unname(rev(model$coefficients))
}
fit <- function(i) {
  id <- index[i,]
  x <- X[id,]
  y <- Y[id,]
  rbind(pair(x,y),pair(rowMeans(x),rowMeans(y)),ref[[1]][i,],
        pair(x[,-1]-x[,-10],y[,-1]-y[,-10]),ref[[2]][i,],ref[[3]][i,])
}
names6 <- c("polsbootse","bebootse","febootse","fdiffbootse","reglsbootse","remlebootse")
fits <- data.frame(replicate=rep(0:500,each=6),matrix_name=names6,
                   do.call(rbind,lapply(1:501,fit)))
names(fits)[3:4] <- c("slope","intercept")
stopifnot(all(is.finite(fits$slope)),all(is.finite(fits$intercept)))

# Diagnostic only. Collapse equal IDs into longer groups (10*m_i years).
# Use one mean per surviving label for Between, the harmonic-length correction
# for the RE moment estimator and the full unequal-length likelihood for ML.
merged <- function(id) {
  freq <- tabulate(id,nbins=G)
  seen <- which(freq>0)
  sizes <- 10*freq[seen]
  h <- length(seen)
  n <- sum(sizes)
  Z <- cbind(1,mx[seen])
  y <- my[seen]
  W <- cbind(0,as.vector(dx[id,]))
  v <- as.vector(dy[id,])
  within <- lm.fit(W[,2,drop=FALSE],v)
  between <- lm.fit(Z,y)
  e <- sum(within$residuals^2)/(n-h-1)
  u <- max(0,sum(between$residuals^2)/(h-2)-e*mean(1/sizes))
  stopifnot(between$rank==2,within$rank==1,e>0)
  # Weight the group means by the inverse of their marginal variance.
  ww <- crossprod(W)
  wv <- crossprod(W,v)
  solve_for <- function(ratio, objective=FALSE) {
    weight <- sizes/(1+ratio*sizes)
    beta <- drop(solve(ww+crossprod(Z,weight*Z),wv+crossprod(Z,weight*y)))
    if(!objective) return(rev(unname(beta)))
    ss <- sum((v-W%*%beta)^2)+sum(weight*(y-drop(Z%*%beta))^2)
    n*log(ss/n)+sum(log1p(sizes*ratio))
  }
  best <- optimize(function(t) solve_for(expm1(t),TRUE),c(0,10),tol=1e-10)
  stopifnot(best$minimum<9.999, best$objective<solve_for(0,TRUE))
  c(h,rev(unname(between$coefficients)),solve_for(u/e),solve_for(expm1(best$minimum)))
}
write.csv(fits,file.path(out,"paired.csv"),row.names=FALSE)
print(aggregate(cbind(slope,intercept)~matrix_name,subset(fits,replicate>0),sd),digits=16)
if(G!=532) quit(status=0)
probe <- t(apply(index,1,merged))
colnames(probe) <- c("people","be_b","be_a","gls_b","gls_a","ml_b","ml_a")
original <- as.vector(t(fits[c(2,5,6),c("slope","intercept")]))
stopifnot(max(abs(probe[1,-1]-original))<1e-7)
write.csv(probe,file.path(out,"merged_diagnostic.csv"),row.names=FALSE)
cat("Label-merge diagnostic, distinct people range",range(probe[-1,1]),"\n")
print(rbind(merged_se=apply(probe[-1,-1],2,sd),merged_bias=colMeans(probe[-1,-1])-original))

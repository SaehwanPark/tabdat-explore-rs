#!/usr/bin/env Rscript
# Study how a hypothetical maximum length of 40 and copy identity affect SEs.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2)
d <- read.table(args[1],col.names=c("y","x","kids","ageh","agesq","disab","id","year"))
stopifnot(nrow(d)==5320,all(d$id==rep(1:532,each=10)),all(d$year==rep(1979:1988,532)))
draws <- read.csv(args[2])
stopifnot(nrow(draws)==1000,identical(draws$replicate,rep(1:500,2)),
          identical(draws$uniform_blocks,rep(1:2,each=500)))
float <- function(x) readBin(writeBin(x,raw(),size=4),"numeric",n=length(x),size=4)
x <- float(d$x)
y <- float(d$y)
G <- 532L
T <- 10L
N <- G*T
X <- cbind(1,x)
sums <- rowsum(cbind(1,x,y,x*x,x*y,y*y),d$id)
sx <- sums[,1:2]
sy <- sums[,3]

refit <- function(m,merged=FALSE) {
  # m counts sampled copies of each person. Copies have the same sufficient
  # statistics, but their identity changes both pair counts and GLS weights.
  k <- if (merged) m else as.numeric(m>0)
  totals <- drop(crossprod(m,sums))
  A <- matrix(totals[c(1,2,2,4)],2,2)
  h <- totals[c(3,5)]
  beta <- start <- drop(solve(A,h))
  for (iter in 1:100) {
    phi <- sum(m*drop(sums[,6]-2*beta[1]*sy-2*beta[2]*sums[,5]+
      beta[1]^2*T+2*prod(beta)*sx[,2]+beta[2]^2*sums[,4]))/N
    squares <- sum(m*k*drop(sy-sx%*%beta)^2)
    pairs <- sum(m*T*(k*T-1))
    rho <- (squares-phi*N)/(pairs*phi)
    stopifnot(is.finite(rho),rho<1,rho> -1/(max(k)*T-1))
    weight <- m*k*rho/(1+(k*T-1)*rho)
    b <- drop(solve(A-crossprod(sx,weight*sx),h-drop(crossprod(sx,weight*sy))))
    if (max(abs(b-beta)/(1+abs(beta)))<=1e-12) break
    beta <- b
  }
  stopifnot(iter<100)
  c(start[2],start[1],b[2],b[1])
}

point <- refit(rep(1L,G))
stopifnot(all(abs(point-c(.0827436,7.441516,.1195474,7.345479))<c(5e-8,5e-7,5e-8,5e-7)))
for (blocks in 1:2) {
  r <- subset(draws,uniform_blocks==blocks)
  counts <- lapply(r$indices,function(s) {
    z <- as.integer(strsplit(s,":",fixed=TRUE)[[1]])
    stopifnot(length(z)==G,all(z>=0 & z<G))
    tabulate(z+1,G)
  })
  stopifnot(all(vapply(counts,max,0L)==r$max_copies))
  keep <- r$max_copies*T<=40
  stopifnot(sum(keep)==c(65,72)[blocks])
  all_fits <- t(vapply(counts,refit,numeric(4)))
  merged <- t(vapply(counts[keep],refit,numeric(4),merged=TRUE))
  stopifnot(max(abs(merged[,1:2]-all_fits[keep,1:2]))<1e-11)
  for (method in c("distinct","limited","merged")) {
    fit <- switch(method,distinct=all_fits,limited=all_fits[keep,],merged=merged)
    se <- apply(fit,2,sd)
    cat(blocks,method,nrow(fit),sprintf("%.9f",se),"\n")
    if (nrow(fit)==72) stopifnot(all(abs(se-c(.03178369,.0861859,.05989501,.15855561))>5e-8))
  }
}

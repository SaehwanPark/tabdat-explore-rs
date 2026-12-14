#!/usr/bin/env Rscript
# Development reference. Evaluate every sample as fresh copies and solve
# the normal equations by dense period blocks, including failed attempts.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==3L, !file.exists(args[3L]))
options(digits=17)
d <- read.table(args[1],col.names=c("lnhr","lnwg","kids","ageh","agesq","disab","id","year"))
stopifnot(nrow(d)==5320L, all(d$id==rep(1:532,each=10)), all(d$year==rep(1979:1988,532)))
draw <- read.csv(args[2])
stopifnot(identical(draw$replication,seq_len(nrow(draw))))
indices <- lapply(strsplit(draw$indices,":",fixed=TRUE),function(s) as.integer(s)+1L)
stopifnot(all(lengths(indices)==532L), all(unlist(indices) %in% 1:532))
times <- 1979:1988
X <- matrix(d$lnwg,10)
Y <- matrix(d$lnhr,10)
pivots <- function(C) {
  keep <- integer()
  for (i in seq_len(nrow(C))) {
    v <- diag(C)
    if (length(keep)) {
      A <- C[,keep,drop=FALSE]
      v <- v-diag(A %*% solve(C[keep,keep,drop=FALSE],t(A)))
      v[keep] <- -Inf
    }
    if (max(v)<=1e-12) break
    keep <- c(keep,which.max(v))
  }
  stopifnot(length(keep)>=2L)
  sort(keep)
}

refit <- function(index) {
  x <- X[,index]
  y <- Y[,index]
  update <- function(beta) {
    e <- y-beta[1]-beta[2]*x
    scale <- mean(e^2)
    C <- tcrossprod(e)/(length(index)*scale)
    diag(C) <- 1
    j <- pivots(C)
    W <- matrix(0,10,10)
    W[j,j] <- solve(C[j,j])
    u <- W%*%x
    D <- matrix(c(sum(W)*length(index),sum(u),sum(u),sum(x*u)),2,2)
    score <- c(sum(W%*%e),sum(e*u))
    step <- drop(solve(D,score))
    list(step=step, change=max(abs(step)/(1+abs(beta))), phi=scale, j=j)
  }
  beta <- unname(lm.fit(cbind(1,c(x)),c(y))$coefficients)
  for (iter in 1:100) {
    r <- update(beta)
    beta <- beta+r$step
    if (r$change<=1e-6) break
  }
  if (r$change>1e-6)
    return(data.frame(iterations=100,intercept=NA,slope=NA,phi=NA,guard=NA,periods=""))
  f <- update(beta)
  stopifnot(identical(f$j,r$j),f$change<=1e-6)
  data.frame(iterations=iter, intercept=beta[1], slope=beta[2], phi=f$phi,
    guard=f$change, periods=paste(times[f$j],collapse=":"))
}

rows <- do.call(rbind,lapply(c(list(1:532),indices),refit))
write.csv(data.frame(replicate=0:nrow(draw),rows),args[3],row.names=FALSE,na="")
print(table(rows$periods))

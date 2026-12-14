# Base R verification only. Use --fixture in the synthetic fixture directory
# or pass the folder containing the original mma04p3iv.asc to check the book data.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==1L)
options(digits=17)
fixture <- args[1]=="--fixture"
if (fixture) {
  set.seed(1730)
  n <- 120L
  id <- rep(1:24, times=5)
  a <- rnorm(24)[id]
  w <- rnorm(n)
  z <- rnorm(n)
  q <- 0.2*z + runif(n,-1,1)
  v <- a/2 + rnorm(n)*(1+abs(w)/4)
  x <- 0.2 + 0.4*w + 0.65*z - 1.1*q + v
  y <- -0.3 + 0.45*w + 0.6*x + 0.55*v + a/4 + rnorm(n)
  d <- data.frame(y,w,x,z,q,id)
  write.csv(d,"inputs.csv",row.names=FALSE,quote=FALSE)
  d <- read.csv("inputs.csv")
} else {
  d <- read.table(file.path(args[1],"mma04p3iv.asc"),col.names=c("y","x","z","u","v"))
  stopifnot(nrow(d)==10000L,all(complete.cases(d)))
  d$zcube <- d$z*d$z*d$z
}

verify <- function(key,included,excluded,constant=TRUE) {
  n <- nrow(d)
  C <- as.matrix(d[,included,drop=FALSE])
  if (constant) C <- cbind(intercept=rep(1,n),C)
  Z <- cbind(C,as.matrix(d[,excluded,drop=FALSE]))
  S <- cbind(C,x=d$x)
  p <- ncol(Z)
  f <- lm.fit(Z,d$x)
  W <- cbind(S,cf_residual=f$residuals)
  m <- lm.fit(W,d$y)
  b <- c(f$coefficients,m$coefficients)
  # Structural coefficients must agree with a direct two-stage least squares fit.
  iv <- lm.fit(cbind(C,f$fitted.values),d$y)$coefficients
  stopifnot(max(abs(iv-head(m$coefficients,-1)))<1e-11)
  scores <- function(theta) {
    v <- d$x - drop(Z %*% head(theta,p))
    w <- cbind(S,v)
    e <- d$y - drop(w %*% theta[-seq_len(p)])
    cbind(Z*v,w*e)
  }
  # Each score is at most quadratic in an individual coordinate. Symmetric
  # differences are exact in real arithmetic. Compare two step sizes.
  bread <- function(h) {
    A <- sapply(seq_along(b),function(j) {
      step <- rep(0,length(b))
      step[j] <- h/max(1,sqrt(mean(cbind(Z,W)[,j]^2)))
      colSums(scores(b-step)-scores(b+step))/(2*step[j])
    })
    solve(A)
  }
  A <- bread(0.01)
  stopifnot(max(abs(A-bread(0.001)))<1e-10)
  g <- scores(b)
  B <- crossprod(g)
  # System-homoskedastic moments have zero off-diagonal blocks because
  # the second-stage residual is orthogonal to the fitted control.
  omega <- crossprod(cbind(f$residuals,m$residuals))/n
  index <- rep(1:2,c(p,ncol(W)))
  M <- crossprod(cbind(Z,W))*omega[index,index]
  modes <- list(homo=M,robust=B*n/(n-1))
  if (fixture) {
    G <- rowsum(g,d$id)
    modes$cluster <- crossprod(G)*nrow(G)/(nrow(G)-1)
  }
  r2 <- function(y,e) 1-sum(e^2)/sum((y-if(constant) mean(y) else 0)^2)
  predictions <- data.frame(xb=m$fitted.values,residuals=m$residuals)
  write.csv(predictions,paste0(key,"_pred.csv"),row.names=FALSE,quote=FALSE)
  out <- lapply(modes,function(meat) {
    V <- A %*% meat %*% t(A)
    se <- sqrt(diag(V))
    z <- b/se
    values <- rbind(b,se,z,2*pnorm(-abs(z)),b-qnorm(.975)*se,b+qnorm(.975)*se)
    c(r2(d$x,f$residuals),r2(d$y,m$residuals),values,t(V))
  })
  write.csv(as.data.frame(out),paste0(key,"_ref.csv"),row.names=FALSE,quote=FALSE)
}
if (fixture) {
  verify("included","w",c("z","q"))
  verify("origin","w",c("z","q"),FALSE)
} else {
  verify("single",character(),"z")
  verify("cubic",character(),"zcube")
  verify("both",character(),c("z","zcube"))
}

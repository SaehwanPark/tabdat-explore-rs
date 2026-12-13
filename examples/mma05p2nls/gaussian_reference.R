# Independent scalar profiling and unscaled analytical derivatives.
options(digits = 17, warn = 2)
source_file <- commandArgs(trailingOnly=TRUE)[1]
d <- read.table(source_file, col.names=c("y","x"))
stopifnot(nrow(d)==10000, ncol(d)==2, all(is.finite(as.matrix(d))), all(d$y>0))
x <- d$x
y <- d$y
n <- nrow(d)
X <- cbind(1,x)
score <- function(b) {
  z <- exp(-b*x)
  sum(y*z*x)/sum(y*z) - sum(x*z^2)/sum(z^2)
}
b <- uniroot(score, c(-2,0), tol=1e-14)$root
z <- exp(-b*x)
a <- -log(sum(y*z)/sum(z^2))
mu <- exp(-a-b*x)
r <- y - mu
sigma <- sqrt(mean(r^2))
theta <- c(a,b,sigma)
ll <- sum(dnorm(y,mu,sigma,log=TRUE))
H <- matrix(0,3,3)
H[1:2,1:2] <- crossprod(X,X*(mu^2-r*mu))/sigma^2
H[1:2,3] <- H[3,1:2] <- colSums(-2*X*mu*r/sigma^3)
H[3,3] <- sum(3*r^2/sigma^4-1/sigma^2)
S <- cbind(-X*(mu*r/sigma^2),(r^2/sigma^2-1)/sigma)
stopifnot(max(abs(colSums(S)))<1e-8, min(eigen(H,symmetric=TRUE)$values)>0)
V <- solve(H)
W <- V%*%crossprod(S)%*%V*n/(n-1)
report <- function(name,covariance) {
  se <- sqrt(diag(covariance))
  z <- theta/se
  data.frame(name,parameter=c("a","b","sigma"),value=theta,se=se,
             ratio=z,p=c(2*pnorm(-abs(z[1:2])),NA),
             lower=theta+se*qnorm(.025),upper=theta+se*qnorm(.975),
             cov_a=covariance[,1],cov_b=covariance[,2],cov_sigma=covariance[,3],
             log_likelihood=ll,rmse=sqrt(sum(r^2)/(n-2)),row.names=NULL)
}
write.csv(rbind(report("bnlsbymle",V),report("bnlsbymlerobust",W)),
          "gaussian_reference.csv",row.names=FALSE)
write.csv(data.frame(source_row=seq_len(n), y,x,mu,residual=r),
          "gaussian_predictions_ref.csv",row.names=FALSE)

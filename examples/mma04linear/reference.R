# Run from a clean results directory, passing the folder of original ASCII data.
options(digits = 17)
source_dir <- commandArgs(trailingOnly = TRUE)[1]
weighted <- read.table(file.path(source_dir, "mma04p1wls.asc"), col.names = c("y","x","e","u"))
iv <- read.table(file.path(source_dir, "mma04p3iv.asc"), col.names = c("y","x","z","u","v"))
stopifnot(nrow(weighted)==100, nrow(iv)==10000, all(complete.cases(weighted)),
          all(complete.cases(iv)), all(weighted$x!=0))
# The ASCII y values agree with the stated signed-x mean, despite abs(x)
# in the companion generation command.
stopifnot(max(abs(with(weighted, y-1-x-u))) < 1.1e-5,
          max(abs(with(weighted, y-1-abs(x)-u))) > 22)
summarize_fit <- function(name, b, V, r2, rmse, n) {
  se <- sqrt(diag(V))
  t <- b/se
  p <- 2*pt(-abs(t), df=n-2)
  data.frame(name, n, b1=b[1], b2=b[2], se1=se[1], se2=se[2],
             t1=t[1], t2=t[2], p1=p[1], p2=p[2],
             v11=V[1,1], v12=V[1,2], v22=V[2,2], r2, rmse, row.names=NULL)
}
linear <- function(name, y, x, w=rep(1,length(y)), robust=FALSE, constant=TRUE) {
  fit <- if (constant) lm(y ~ x, weights=w) else lm(y ~ 0 + x, weights=w)
  X <- model.matrix(fit)
  n <- nrow(X)
  V <- vcov(fit)
  if (robust) {
    bread <- solve(crossprod(X, X*w))
    V <- bread %*% crossprod(X*(w*resid(fit))) %*% bread * n/(n-2)
  }
  summarize_fit(name,coef(fit),V,summary(fit)$r.squared,sigma(fit),n)
}
instrumented <- function(name, y, x, z, robust=FALSE) {
  # Exactly identified IV via direct moment inversion. The covariance
  # uses structural residuals at observed x, never second-stage OLS residuals.
  X <- cbind(1,x)
  Z <- cbind(1,z)
  n <- nrow(X)
  A <- solve(crossprod(Z,X))
  b <- drop(A %*% crossprod(Z,y))
  e <- drop(y-X%*%b)
  s2 <- sum(e^2)/(n-2)
  meat <- if (robust) crossprod(Z*e)*n/(n-2) else crossprod(Z)*s2
  V <- A %*% meat %*% t(A)
  summarize_fit(name,b,V,1-sum(e^2)/sum((y-mean(y))^2),sqrt(s2),n)
}
weights <- with(weighted, rbind(
  linear("olsusual",y,x), linear("olsrobust",y,x,robust=TRUE),
  linear("wlsusual",y,x,1/abs(x)), linear("wlsrobust",y,x,1/abs(x),TRUE),
  linear("glsusual",y,x,1/x^2), linear("glsrobust",y,x,1/x^2,TRUE),
  linear("transformed",y/x,cbind(x/x,1/x),constant=FALSE)))
xhat <- fitted(lm(x ~ z, iv))
instruments <- with(iv, rbind(
  linear("ols",y,x), linear("olswrong",y,x,robust=TRUE),
  instrumented("ivusual",y,x,z), instrumented("iv",y,x,z,TRUE),
  linear("reduced",y,z), linear("first",x,z),
  linear("manual",y,xhat), linear("twosls",y,xhat,robust=TRUE),
  instrumented("cube",y,x,z^3), instrumented("ivineff",y,x,z^3,TRUE)))
write.csv(weights, "weighted_reference.csv", row.names=FALSE)
write.csv(instruments, "iv_reference.csv", row.names=FALSE)
V <- cov(iv)
C <- cor(iv)
pairs <- do.call(rbind, lapply(names(iv), function(a) {
  b <- names(iv)[match(a,names(iv)):ncol(iv)]
  data.frame(a, b, covariance=V[a,b], correlation=C[a,b], row.names=NULL)
}))
write.csv(pairs, "iv_pairs.csv", row.names=FALSE)

# Additional covariance stress tests, outside both author illustrations.
# Assign 20 contiguous synthetic clusters and sum the estimating equations.
clustered <- function(name, y, x, z=x, w=rep(1,length(y))) {
  X <- cbind(1,x)
  Z <- cbind(1,z)*w
  n <- length(y)
  g <- rep(seq_len(20), each=n/20)
  A <- solve(crossprod(Z,X))
  b <- drop(A %*% crossprod(Z,y))
  e <- drop(y - X%*%b)
  sums <- rowsum(Z*e,g)
  V <- A %*% crossprod(sums) %*% t(A) * (20/19) * ((n-1)/(n-2))
  t <- b/sqrt(diag(V))
  data.frame(name, b1=b[1], b2=b[2], v11=V[1,1], v12=V[1,2], v22=V[2,2],
             p1=2*pt(-abs(t[1]),19), p2=2*pt(-abs(t[2]),19), row.names=NULL)
}
write.csv(rbind(with(weighted,clustered("wls",y,x,w=1/abs(x))),
                with(weighted,clustered("gls",y,x,w=1/x^2)),
                with(iv,clustered("2sls",y,x,z))),"clusters.csv",row.names=FALSE)

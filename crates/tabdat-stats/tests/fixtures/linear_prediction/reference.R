# R 4.6.2. Run from this directory. No application dependency.
options(digits=17)
set.seed(65001)
n <- 48
d <- data.frame(id=1:n, g=rep(1:9,length.out=n), w=rnorm(n), z=rnorm(n),
                site=rep(c("A","B","C"),n/3), precision=sample(1:5,n,TRUE))
d$variance <- 1/d$precision
d$x <- 0.4*d$w-1.7*d$z+rnorm(n)
d$y <- 3+1.1*d$x-d$w+rnorm(n,sd=sqrt(d$variance))
write.csv(d,"design.csv",row.names=FALSE,quote=FALSE)
d <- read.csv("design.csv")
# The last four rows are predicted outside the selected OLS cohort.
out <- data.frame(id=d$id)
for (mode in c("ols","wls","gls","cluster","factor","iv","ivrobust","ivcluster")) {
  index <- if (mode=="ols") 1:44 else 1:48
  a <- d[index,]
  n <- nrow(a)
  if (startsWith(mode,"iv")) {
    X <- model.matrix(~w+x,a)
    Z <- model.matrix(~w+z,a)
    projected <- qr.fitted(qr(Z),X)
    B <- solve(crossprod(projected))
    beta <- solve(crossprod(Z,X),crossprod(Z,a$y))
    u <- drop(a$y-X %*% beta)
    V <- B*sum(u*u)/(n-ncol(X))
    scores <- projected*u
    A <- model.matrix(~w+x,d)
  } else {
    weights <- switch(mode,wls=a$precision,gls=1/a$variance,rep(1,n))
    formula <- switch(mode, factor=y~site*x, cluster=y~w+x-1, y~w+x)
    fit <- lm(formula,a,weights=weights)
    X <- model.matrix(fit)
    B <- solve(crossprod(X, X * weights))
    beta <- coef(fit)
    V <- vcov(fit)
    scores <- X*(weights*resid(fit))
    A <- model.matrix(delete.response(terms(fit)),d)
  }
  df <- n-ncol(X)
  if (mode %in% c("gls","factor","ivrobust")) {
    V <- n/df * B %*% crossprod(scores) %*% B
  }
  if (endsWith(mode,"cluster")) {
    group <- rowsum(scores,a$g)
    g <- nrow(group)
    V <- (n-1)/df * g/(g-1) * B %*% crossprod(group) %*% B
    df <- g-1
  }
  point <- drop(A %*% beta)
  se <- sqrt(diag(A %*% V %*% t(A)))
  h <- qt(.95, df)*se
  out[paste0(mode,c("","_se","_lower","_upper"))] <- data.frame(point,se,lo=point-h,hi=point+h)
}
write.csv(out,"expected.csv",quote=FALSE,row.names=FALSE)

# Independent QR reference, printed in column-major report order.
# Use --fixture in a fresh directory or pass the original nswpsid.da1.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==1)
options(digits=17)
fixture <- args[1]=="--fixture"
if (fixture) {
  set.seed(159)
  d <- expand.grid(id=1:46,time=1:4)
  d$post <- as.integer(d$time>=3)
  d$treat <- as.integer(d$id%%3==0)
  d$x <- rnorm(nrow(d))+d$id/4
  d$w <- runif(nrow(d))
  d$y <- -0.28*d$x+1.3*d$w+0.1*d$time^2+1.9*d$post*d$treat+
    rnorm(46)[d$id]+rnorm(nrow(d),sd=d$w+0.2)
  d <- d[!(d$time==1 & d$id%%5==0) & !(d$time==4 & d$id%%7==0),]
  d <- d[sample(nrow(d)),]
  write.csv(d,"input.csv",row.names=FALSE,quote=FALSE)
  d <- read.csv("input.csv")
  d$effect <- d$treat*d$post
  # Independent least-squares dummy-variable model with explicit id and
  # time coefficients. Use the full design to form both sandwich matrices.
  m <- lm(y~x+w+effect+factor(time)+factor(id),data=d)
  full <- model.matrix(m)
  target <- 2:4
  b <- coef(m)[target]
  n <- nrow(d)
  g <- length(unique(d$id))
  p <- ncol(full)-g
  df <- df.residual(m)
  V <- vcov(m)[target,target]
  A <- solve(crossprod(full),t(full))[target,]
  scores <- t(A)*residuals(m)
  H <- crossprod(scores)*n/df
  C <- crossprod(rowsum(scores,d$id))*g/(g-1)*(n-1)/(n-p)
  index <- drop(full[,target] %*% b)
} else {
  raw <- read.table(args[1],col.names=c("treat","age","educ","black","hisp",
    "marr","re74","re75","re78","u74","u75"))
  g <- nrow(raw)
  stopifnot(g==2675,sum(raw$treat)==185,all(raw$treat %in% 0:1),
            all(is.finite(raw$re75)),all(is.finite(raw$re78)))
  # Two dates. Regress one independent change per person on an intercept
  # and group status. The slope and classical and HC1 covariance are
  # identical to the two-way FE results with absorbed degrees of freedom.
  m <- lm(I(re78-re75)~treat,data=raw)
  b <- coef(m)[2]
  df <- df.residual(m)
  n <- 2*g
  p <- 2
  V <- vcov(m)[2,2,drop=FALSE]
  centered <- raw$treat-mean(raw$treat)
  influence <- centered*residuals(m)/sum(centered^2)
  H <- crossprod(influence)*g/df
  C <- crossprod(influence)*g/(g-1)*(n-1)/(n-p)
  d <- data.frame(id=rep(seq_len(g),each=2),time=rep(c(1975,1978),g),
      y=as.vector(t(cbind(raw$re75,raw$re78))),
      treat=rep(raw$treat,each=2),post=rep(0:1,g))
  index <- b*d$treat*d$post
}
cells <- split(d$y,factor(2*d$treat+d$post,levels=0:3))
counts <- lengths(cells)
means <- vapply(cells,mean,numeric(1))
raw_did <- means[4]-means[3]-means[2]+means[1]
stopifnot(n-g-p==df,all(counts>0))
report <- function(cov,reference) {
  se <- sqrt(diag(cov))
  z <- b/se
  half <- qt(.975,reference)*se
  c(n,g,df,reference,counts,means,raw_did,
    rbind(b,se,z,2*pt(-abs(z),reference),b-half,b+half),t(cov))
}
write.csv(data.frame(model=report(V,df),hc1=report(H,df),cluster=report(C,g-1)),
  "did_reference.csv",quote=FALSE,row.names=FALSE)
write.csv(data.frame(id=d$id,time=d$time,y=d$y,treat=d$treat,post=d$post,xb=index),
  "did_predictions.csv",quote=FALSE,row.names=FALSE)
print(c(n=n,g=g,df=df,raw=raw_did))
print(cbind(b,model=sqrt(diag(V)),hc1=sqrt(diag(H)),cluster=sqrt(diag(C))))

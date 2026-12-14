# R 4.6.2 with base stats. Run in this fixture directory.
options(digits=17)
i <- 1:54
x <- round(sin(i*0.71)*16)/4 + (i%%3)/8
y <- cos(1.4*i) + x/5 + x*x/9 + (1+x*x/6)*sin(i*.9)
grid <- c(-4.75,-4.25,-4,-3.25,-2,-1.5,-1,-.5,-.25,0,.1,.25,.5,1,1.5,2,3.25,3.5,4.25,4.75)
# Independent weighted QR in original units. WLS HC1 uses the number
# of strictly positive weights and squared weighted residuals in the meat.
local <- function(x,y,t,h,degree) {
  u <- (x-t)/h
  w <- pmax(0,.75*(1-u^2))
  keep <- w>0
  w <- w[keep]
  y <- y[keep]
  X <- matrix(1,nrow=length(w),ncol=1)
  if (degree==1) X <- cbind(X,x[keep]-t)
  n <- nrow(X)
  p <- ncol(X)
  fit <- lm.wfit(X,y,w)
  stopifnot(fit$rank==p,n>p)
  bread <- solve(crossprod(X*sqrt(w)))
  V <- n/(n-p)*bread%*%crossprod(X*(w*fit$residuals))%*%bread
  c(n,unname(fit$coefficients),sqrt(diag(V)))
}
score <- function(data,grid,h,degree) {
  values <- t(vapply(grid,function(t) local(data$educatn,data$lnhwage,t,h,degree),
    numeric(3+2*degree)))
  colnames(values) <- if (degree==1) c("neighbors","linear","slope","linear_se","slope_se") else
    c("n0","constant","constant_se")
  as.data.frame(values)
}
write_digits <- function(frame,path) {
  frame[] <- lapply(frame,function(v) sprintf("%.17g",v))
  write.table(frame,path,sep=",",row.names=FALSE,quote=FALSE)
}
df <- data.frame(educatn=x,lnhwage=y)
write_digits(data.frame(x,y),"sample.csv")
out <- do.call(rbind,lapply(c(1.75,3.5,8),function(h)
  data.frame(t=grid,h,score(df,grid,h,0),score(df,grid,h,1))))
write_digits(out,"estimates.csv")

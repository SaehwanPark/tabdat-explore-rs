# Development reference. Independently select the 1993 PSID fixed-width cohort.
options(digits=17)
x <- read.fwf("psidf3050.dat", widths=c(4,3,2,2,6,4,1,2,1),
  col.names=c("intnum","persnum","age","educatn","earnings","hours","sex","kids","married"))
stopifnot(nrow(x)==4856, all(x$sex==2))
x$source_row <- seq_len(nrow(x))
x <- subset(x, earnings>0 & age==36 & !is.na(educatn) & !educatn %in% c(0,98,99))
stopifnot(nrow(x)==177, all(x$hours>0), all(x$married %in% 1:5))
x$lnhwage <- log(pmin(100000,x$earnings)/x$hours)
g <- seq(3,17,length.out=100)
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
out <- data.frame(grade=g,score(x,g,3,0),score(x,g,3,1))
out$lower <- out$linear+qnorm(.025)*out$linear_se
out$upper <- out$linear+qnorm(.975)*out$linear_se
stopifnot(all(out$n0==out$neighbors))
print(out[c(1,15,50,65,79,100),])
print(range(out$neighbors))
print(max(abs(out$linear-out$constant)))
print(range(out$linear_se))
write_digits <- function(frame,path) {
  frame[] <- lapply(frame,function(v) sprintf("%.17g",v))
  write.table(frame,path,sep=",",row.names=FALSE,quote=FALSE)
}
write_digits(out,"local_grid_ref.csv")
obs <- data.frame(x[c("source_row","intnum","persnum","educatn","lnhwage")],
  score(x,x$educatn,3,1))
write_digits(obs,"local_obs_ref.csv")

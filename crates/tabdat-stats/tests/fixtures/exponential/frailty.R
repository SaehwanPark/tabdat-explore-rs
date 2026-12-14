x <- rep(c(0,1),each=12)
t <- rep(c(.05,.10,.17,.27,.33,.5,.8,1.2,2.3,3.1,6.1,13.5),2)*ifelse(x==0,1,.6)
y <- as.numeric(!(seq_along(x) %in% c(3,8,12,17,23)))
options(digits=14)
for (mode in c("full","null","no","zero")) {
  m <- switch(mode, full=cbind(1,x),null=matrix(1,24,1),no=matrix(x,24,1),zero=matrix(0,24,0))
  p <- ncol(m)+1
  ll <- function(b) {
    eta <- drop(m %*% b[-p])
    v <- exp(b[p])
    u <- v*t*exp(eta)
    y*(eta-.5*log1p(2*u))+(1-sqrt(1+2*u))/v
  }
  l <- function(b) -sum(ll(b))
  deriv <- function(b,h,fun) {
    st <- diag(h,p)
    do.call(cbind,lapply(seq_len(p),function(i) (fun(b+st[,i])-fun(b-st[,i]))/(2*h)))
  }
  jac <- function(b,fn) (4*deriv(b,1e-3,fn)-deriv(b,2e-3,fn))/3
  grad <- function(b) -colSums(jac(b,ll))
  hess <- function(b) jac(b,grad)
  b <- optim(rep(0,p),l,grad,method="BFGS",control=list(reltol=1e-14))$par
  for (k in 1:3) b <- b-drop(solve(hess(b),grad(b)))
  cat(mode,b,"loglik",-l(b),"normalized",-l(b)+sum(y*log(t)),"\n")
  V <- solve(hess(b))
  # Check curvature against a second, wider stencil. Roundoff gets
  # amplified quadratically when differentiating the likelihood twice.
  wide <- function(b,fn) (4*deriv(b,2e-3,fn)-deriv(b,4e-3,fn))/3
  check <- solve(wide(b,function(a) -colSums(wide(a,ll))))
  stopifnot(max(abs(check-V))<1e-8,max(abs(grad(b)))<1e-8)
  U <- jac(b,ll)%*%V
  print(V)
  print(24/23*crossprod(U))
  print(6/5*crossprod(rowsum(U,rep(1:6,4))))
}

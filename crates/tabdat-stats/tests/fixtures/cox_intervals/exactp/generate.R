# R survival 3.8-12. Run in this directory on the existing split-spell data.
# Independent likelihood and PH check by exhaustive subset enumeration.
library(survival)
d <- read.csv("../observations.csv")
d$g <- (d$id + d$start) %% 2
fit <- coxph(Surv(start,stop,event) ~ x+z+strata(g), data=d, ties="exact",
             control=coxph.control(eps=1e-13,iter.max=100,toler.chol=1e-15))
b <- fit$coefficients
V <- fit$var
X <- as.matrix(d[c("x","z")])
n <- nrow(X)
stopifnot(fit$n == n, fit$nevent == sum(d$event), n == 72, all(is.finite(b)))
check <- function(a,b) stopifnot(max(abs(a-b)/(1+abs(b)))<1e-9)
rows <- list()
I <- matrix(0,2,2)
ll <- null <- 0
H <- jump <- KP <- numeric(n)
knots <- list()
for (g in 0:1) {
  members <- d$g == g
  w <- exp(drop(sweep(X,2,colMeans(X[members,])) %*% b))
  base <- 0
  product <- 1
  for (t in sort(unique(d$stop[members & d$event==1]))) {
    risk <- members & d$start<t & t<=d$stop
    event <- members & d$stop==t & d$event==1
    Y <- sum(risk)
    D <- sum(event)
    sets <- combn(seq_len(Y),D)
    values <- t(apply(sets,2,function(j) colSums(X[which(risk)[j],,drop=FALSE])))
    total <- colSums(X[event,,drop=FALSE])
    wt <- exp(drop(values %*% b))
    null <- null-log(nrow(values))
    ll <- ll+sum(total*b)-log(sum(wt))
    p <- wt/sum(wt)
    mu <- drop(p %*% values)
    z <- sweep(values,2,mu)
    info <- crossprod(z,p*z)
    I <- I+info
    rows[[length(rows)+1]] <- list(t=t,u=total-mu,info=info)
    delta <- D/sum(w[risk])
    base <- base+delta
    H[risk] <- H[risk]+delta*w[risk]
    last <- risk & d$stop==t
    jump[last] <- delta*w[last]
    other <- sum(w[risk & !event])
    v <- w[event]
    step <- if (other==0) Inf else
      uniroot(function(z) sum(v/expm1(z*v))-other,c(1e-15,D/other+1),tol=1e-14)$root
    KP[risk] <- KP[risk]+w[risk]*step
    product <- product*exp(-step)
    knots[[length(knots)+1]] <- data.frame(g,t,Y,D,delta,base,S=exp(-base),kp=product)
  }
}
check(fit$loglik,c(null,ll))
check(solve(I),V)
check(Reduce("+",lapply(rows,"[[","u")),c(0,0))
# Pooled time transforms and Schur complement of the base slopes. An
# approximate tie test on an exact fit would use different moments.
times <- sort(unique(d$stop[d$event==1]))
D <- vapply(times,function(t) sum(d$stop==t & d$event==1),0)
Y <- vapply(times,function(t) sum(d$start<t & t<=d$stop),0)
scales <- list(identity=times,log=log(times),rank=rank(d$stop)[match(times,d$stop)],
               km=1-c(1,head(cumprod(1-D/Y),-1)))
ph <- do.call(rbind,lapply(names(scales),function(method) {
  h <- scales[[method]]
  h <- h-weighted.mean(h,D)
  A <- B <- matrix(0,2,2)
  U <- numeric(2)
  for (row in rows) {
    q <- h[match(row$t,times)]
    U <- U+q*row$u
    A <- A+q*row$info
    B <- B+q^2*row$info
  }
  W <- B-A%*%solve(I,A)
  chi <- c(U^2/diag(W),drop(crossprod(U,solve(W,U))))
  df <- c(1,1,2)
  data.frame(method,term=c(names(b),"GLOBAL"),chi,df,p=pchisq(chi,df,lower.tail=FALSE))
}))
save_rows <- function(name,data) {
  for (j in seq_along(data)) if (is.numeric(data[[j]]))
    data[[j]] <- sprintf("%.17g",data[[j]])
  write.table(data,paste0(name,".csv"),quote=FALSE,sep=",",row.names=FALSE)
}
se <- sqrt(diag(V))
z <- b/se
half <- qnorm(.975)*se
wald <- drop(crossprod(b,solve(V,b)))
lr <- 2*(ll-null)
save_rows("model",data.frame(term=names(b),b,se,z,p=2*pnorm(-abs(z)),lo=b-half,hi=b+half,unname(V)))
save_rows("model_summary",data.frame(n,G=length(unique(d$id)),events=sum(D),k=2,null,ll,lr,
  lrp=pchisq(lr,2,lower.tail=FALSE),wald,wp=pchisq(wald,2,lower.tail=FALSE)))
save_rows("ph",ph)
save_rows("points",data.frame(row=seq_len(n),g=d$g,xb=drop(X%*%b),H,S=exp(-H),
                              kp=exp(-KP),jump,martingale=d$event-H))
save_rows("knots",do.call(rbind,knots))
print(b)
print(ph[ph$term=="GLOBAL",])

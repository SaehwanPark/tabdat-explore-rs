# Independent R survival proportional hazards diagnostics, Breslow ties.
library(survival)
args <- commandArgs(TRUE)
stopifnot(length(args)==2,!file.exists(args[2]))
d <- read.csv(args[1])
interval <- "start" %in% names(d)
if (interval) {
  x <- if ("x" %in% names(d)) c("x","z") else c("age","year","surgery","transplant")
  f <- reformulate(x,response="Surv(start,stop,event)")
} else {
  d$rr_ui <- d$reprate*d$ui
  d$dr_ui <- d$disrate*d$ui
  x <- strsplit("reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific"," ")[[1]]
  f <- reformulate(x,response="Surv(spell,censor1)")
  d$stop <- d$spell
  d$start <- 0
  d$event <- d$censor1
}
fit <- coxph(f,d,x=TRUE,y=TRUE,ties="breslow",
             control=coxph.control(eps=1e-13,iter.max=100,toler.chol=1e-15))
stopifnot(fit$n==nrow(d),fit$nevent==sum(d$event),all(is.finite(coef(fit))))
# Direct conditional moments of the augmented design, checked against cox.zph.
X <- fit$x
k <- ncol(X)
w <- exp(drop(X%*%coef(fit)))
times <- sort(unique(d$stop[d$event==1]))
Y <- vapply(times,function(t)sum(d$start<t & d$stop>=t),numeric(1))
D <- vapply(times,function(t)sum(d$stop==t & d$event==1),numeric(1))
one <- function(method) {
  g <- switch(method, identity=times,log=log(times),rank=rank(d$stop)[match(times,d$stop)],
              km=1-c(1,head(cumprod(1-D/Y),-1)))
  g <- g-weighted.mean(g,D)
  u <- numeric(k)
  I <- matrix(0,2*k,2*k)
  for(j in seq_along(times)) {
    t <- times[j]
    risk <- d$start<t & d$stop>=t
    failures <- d$stop==t & d$event==1
    weight <- w*risk/sum(w[risk])
    centered <- sweep(X,2,colSums(weight*X))
    u <- u+g[j]*colSums(centered[failures,,drop=FALSE])
    Z <- cbind(centered,g[j]*centered)
    I <- I+D[j]*crossprod(Z,weight*Z)
  }
  a <- seq_len(k)
  b <- a+k
  V <- I[b,b]-I[b,a]%*%solve(I[a,a],I[a,b])
  stats <- c(u^2/diag(V),drop(crossprod(u,solve(V,u))))
  tab <- cox.zph(fit, transform=method,terms=FALSE)$table
  stopifnot(max(abs(tab[,"chisq"]-stats)/(1+abs(stats)))<1e-8)
  cat(method,nrow(d),sum(d$event),length(times),k,tail(stats,1),tail(tab[,"p"],1),"\n")
  data.frame(transform=method,name=rownames(tab),chi_square=sprintf("%.17g",tab[,"chisq"]),
             df=tab[,"df"],p_value=sprintf("%.17g",tab[,"p"]))
}
out <- do.call(rbind,lapply(c("identity","log","rank","km"),one))
write.table(out,args[2],quote=FALSE,sep=",",row.names=FALSE)

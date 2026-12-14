# Supply a source CSV and a new directory. An optional final 'efron' selects
# the alternative tie workflows, pooled UI and stratified transplant status.
library(survival)
a <- commandArgs(TRUE)
efron <- length(a)==3 && a[3]=="efron"
stopifnot(length(a)==2 || efron, !file.exists(a[2]))
d <- read.csv(a[1])
interval <- "start" %in% names(d)
if (interval) {
  if ("x" %in% names(d)) {
    x <- c("x","z")
    d$g <- as.integer((d$id+d$start)%%2)
  } else {
    x <- c("age","year","surgery")
    d$g <- d$transplant
  }
  response <- "Surv(start,stop,event)"
} else {
  x <- strsplit("reprate disrate rr_ui dr_ui logwage tenure slack abolpos explose stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa bluecoll mining constr transp trade fire services pubadmin year85 year87 year89 midatl encen wncen southatl escen wscen mountain pacific"," ")[[1]]
  d$rr_ui <- d$reprate*d$ui
  d$dr_ui <- d$disrate*d$ui
  d$start <- 0
  d$stop <- d$spell
  d$event <- d$censor1
  if (efron) x <- append(x,"ui",after=2)
  d$g <- if (efron) 0 else d$ui
  d$id <- d$source_row
  response <- "Surv(spell,censor1)"
}
n <- nrow(d)
k <- length(x)
stopifnot(!anyNA(d),all(d$g%in%0:1),all(d$event%in%0:1),all(d$stop>d$start))
f <- reformulate(if (efron && !interval) x else c(x,"strata(g)"),response=response)
fit <- coxph(f,data=d,ties=if(efron) "efron" else "breslow",cluster=id,x=TRUE,y=TRUE,
             control=coxph.control(eps=1e-13,iter.max=100,toler.chol=1e-15))
b <- coef(fit)
stopifnot(fit$n==n, fit$nevent==sum(d$event),identical(names(b),x), all(is.finite(b)))
X <- fit$x
V <- fit$naive.var
G <- length(unique(d$id))
check <- function(x,y) stopifnot(max(abs(x-y)/(1+abs(y)))<1e-8)
# Independently enumerate each risk set, including same-time exits and
# excluding entries at the event time. Form local means and full row scores.
score <- matrix(0,n,k)
info <- matrix(0,k,k)
ll <- null <- 0
H <- expected <- jump <- KP <- numeric(n)
knots <- means <- list()
for (g in sort(unique(d$g))) {
  member <- d$g==g
  center <- colMeans(X[member,,drop=FALSE])
  means[[g+1]] <- data.frame(g,term=x,mean=center)
  eta <- drop(sweep(X,2,center)%*%b)
  w <- exp(eta)
  times <- sort(unique(d$stop[member & d$event==1]))
  base <- 0
  product <- 1
  for (t in times) {
    risk <- member & d$start<t & d$stop>=t
    event <- member & d$event==1 & d$stop==t
    Y <- sum(risk)
    D <- sum(event)
    delta <- exposure <- 0
    m <- if (efron) D else 1
    ll <- ll+sum(eta[event])
    for (j in 0:(m-1)) {
      # Remove equal fractions of every tied failure at successive substeps.
      part <- risk-event*(j/m)
      norm <- sum(w*part)
      p <- w*part/norm
      delta <- delta+D/m/norm
      exposure <- exposure+(1-j/m)*D/m/norm
      expected <- expected+D/m*p
      null <- null-D/m*log(sum(part))
      ll <- ll-D/m*log(norm)
      Z <- sweep(X,2,colSums(X*p))
      score <- score+Z*(event/m-D/m*p)
      info <- info+D/m*crossprod(Z,p*Z)
    }
    base <- base+delta
    jump[member & d$stop==t] <- w[member & d$stop==t]*delta
    H[risk] <- H[risk]+w[risk]*delta
    # Product-limit increment from the conditional likelihood at this knot.
    survivors <- sum(w[risk & !event])
    v <- w[event]
    step <- if (survivors==0) Inf else
      uniroot(function(z) sum(v/expm1(z*v))-survivors,c(1e-15,D/survivors+1),tol=1e-14)$root
    KP[risk] <- KP[risk]+w[risk]*step
    product <- product*exp(-step)
    knots[[length(knots)+1]] <- data.frame(g,t,Y,D,delta,base,S=exp(-base),kp=product)
    if (efron) knots[[length(knots)]]$exposure <- exposure
  }
  check(sum(expected[member]),sum(d$event[member]))
  cat("group",g,sum(member),"rows",sum(d$event[member]),"events",length(times),"knots\n")
}
if (!efron) expected <- H
check(solve(info),V)
check(fit$loglik,c(null,ll))
check(residuals(fit,type="martingale"),d$event-expected)
check(predict(fit,type="expected"),expected)
check(fit$var,crossprod(rowsum(score,d$id)%*%V))
check(colSums(score),rep(0,k))
lr <- 2*(ll-null)
ph <- do.call(rbind,lapply(c("identity","log","rank","km"),function(method) {
  z <- cox.zph(fit,terms=FALSE,transform=method)$table
  data.frame(method,term=rownames(z),chi=z[,1],df=z[,2],p=z[,3])
}))
print(ph[ph$term=="GLOBAL",])
stopifnot(dir.create(a[2]))
save_rows <- function(name, data) {
  for (j in seq_along(data)) if (is.numeric(data[[j]]))
    data[[j]] <- sprintf("%.17g",data[[j]])
  write.table(data,file.path(a[2],paste0(name,".csv")),quote=FALSE,sep=",",row.names=FALSE)
}
save_rows("knots",do.call(rbind,knots))
save_rows("means",do.call(rbind,means))
save_rows("ph",ph)
save_rows("points",data.frame(row=seq_len(n),g=d$g,xb=drop(X%*%b),H,S=exp(-H),
                              kp=exp(-KP),jump,martingale=d$event-expected))
for (method in c("model","robust","cluster")) {
  covar <- switch(method,model=V,robust=crossprod(score%*%V)*n/(n-1),cluster=fit$var*G/(G-1))
  se <- sqrt(diag(covar))
  z <- b/se
  half <- qnorm(.975)*se
  wald <- drop(crossprod(b,solve(covar,b)))
  save_rows(method,data.frame(term=x,b,se,z,p=2*pnorm(-abs(z)),lo=b-half,hi=b+half,unname(covar)))
  save_rows(paste0(method,"_summary"),data.frame(n,G,events=sum(d$event),k,null,ll,lr,
            lrp=pchisq(lr,k,lower.tail=FALSE),wald,wp=pchisq(wald,k,lower.tail=FALSE)))
}

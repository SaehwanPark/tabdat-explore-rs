# Independent profiling in base R by generalized eigenvalues. The homoskedastic
# subset AR statistic uses residual df times the smallest root, with q-r df.
shape <- function(d, controls, endog, excluded, outcome, constant=TRUE) {
  data <- d[complete.cases(d[c(outcome,controls,endog,excluded)]),,drop=FALSE]
  C <- as.matrix(data[controls])
  if (constant) C <- cbind(1,C)
  Z <- cbind(C,as.matrix(data[excluded]))
  X <- as.matrix(data[endog])
  y <- data[[outcome]]
  q <- length(excluded)
  df <- nrow(data)-ncol(Z)
  score <- function(test,b) {
    keep <- setdiff(endog,test)
    r <- length(keep)
    M <- cbind(y-X[,test,drop=FALSE]%*%b,X[,keep,drop=FALSE])
    V <- lm.fit(Z,M)$residuals
    P <- if(ncol(C)) lm.fit(C,M)$residuals-V else M-V
    D <- chol(crossprod(V),pivot=FALSE)
    A <- crossprod(P%*%solve(D))
    value <- df*min(eigen(A,symmetric=TRUE,only.values=TRUE)$values)
    c(value,pchisq(value,q-r,lower.tail=FALSE))
  }
  interval <- function(test,center,width,level=.95) {
    target <- qchisq(level,q-length(endog)+1)
    h <- function(t) score(test,t)[1]-target
    stopifnot(h(center)<0)
    roots <- sapply(c(-1,1),function(s) uniroot(h,sort(c(center,center+s*width)),tol=1e-12)$root)
    c(target,roots)
  }
  list(n=nrow(data),score=score,interval=interval)
}
args <- commandArgs(trailingOnly=TRUE)
options(digits=17)
stopifnot(length(args) <= 1)
if (length(args)==1) {
  emit <- function(x) cat(paste(sprintf("%.17g",x),collapse=","),"\n",sep="")
  d <- read.csv(args[1],na.strings="",check.names=FALSE)
  controls <- c("black","south76","smsa76",paste0("reg",2:9),"smsa66","momdad14",
    "sinmom14","nodaded","nomomed","daded","momed",paste0("famed",1:8))
  f <- shape(subset(d,nlsflt==1),controls,c("grade76","exp76","expsq76"),
    c("col4","age76","agesq76"),"wage76")
  stopifnot(f$n==3010)
  emit(f$score("grade76",.1))
  emit(f$score("exp76",.04))
  forward <- f$score(c("grade76","exp76"),c(.1,.04))
  reverse <- f$score(c("exp76","grade76"),c(.04,.1))
  stopifnot(max(abs(forward-reverse))<1e-11)
  emit(forward)
  emit(reverse)
  emit(f$score(c("grade76","expsq76"),c(.1,-.001)))
  for (lev in c(.95,.90,.99)) emit(f$interval("grade76",.1,.5,lev))
  emit(f$interval("exp76",.04,.2))
} else {
  d <- read.csv("crates/tabdat-stats/tests/fixtures/robust_ar_data.csv")
  for(const in c(TRUE,FALSE)) {
    f <- shape(d,if(const) "w" else character(),c("x1","x2"),c("z1","z2","z3"),"y",const)
    print(c(n=f$n,f$score("x1",1.7),f$score("x2",-.6)))
    if (const) {
      print(f$interval("x1",1.7,2))
    } else {
      print(f$interval("x1",1.7,10,.90))
      # At 95% the nuisance-only ratio lies below the threshold. Every
      # target value is accepted by a sufficiently large nuisance coefficient.
      z <- d[complete.cases(d[c("y","z1","z2","z3","x1","x2")]),]
      aux <- lm.fit(as.matrix(z[c("z1","z2","z3")]),z$x2)
      limit <- (nrow(z)-3)*sum(aux$fitted.values^2)/sum(aux$residuals^2)
      stopifnot(limit<qchisq(.95,2))
      print(limit)
      g <- function(b) f$score("x2",b)[1]-qchisq(.95,2)
      print(c(uniroot(g,c(-100,-1),tol=1e-11)$root,uniroot(g,c(-1,1),tol=1e-11)$root))
    }
  }
}

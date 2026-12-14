# Independent hurdle model reference. Use pscl for likelihood estimation,
# then polish the score equations and differentiate them numerically.
hurdle_fit <- function(data,count,positive,dist,intercept=TRUE) {
  rhs <- function(vars) paste(c(if (!intercept) "0",vars),collapse=" + ")
  f <- as.formula(paste("y ~",rhs(count),"|",rhs(positive)))
  x <- model.matrix(as.formula(paste("~",rhs(count))),data)
  z <- model.matrix(as.formula(paste("~",rhs(positive))),data)
  y <- data$y
  n <- nrow(x)
  used <- as.numeric(y>0)
  k <- ncol(x)
  m <- ncol(z)
  nb <- dist=="negbin"
  start <- pscl::hurdle(f,data=data,dist=dist,zero.dist="binomial",link="logit",
    control=pscl::hurdle.control(maxit=500,reltol=1e-13))
  stopifnot(start$converged)
  b0 <- unname(c(coef(start,model="count"),coef(start,model="zero"),
                 if (nb) -log(start$theta[["count"]])))
  components <- function(b) {
    xb <- drop(x %*% b[seq_len(k)])
    zg <- drop(z %*% b[k+seq_len(m)])
    mu <- exp(xb)
    p <- plogis(zg)
    size <- if (nb) exp(-b[k+m+1]) else Inf
    f <- function(a) if (nb) dnbinom(a,mu=mu,size=size,log=TRUE) else dpois(a,mu,log=TRUE)
    zpos <- -expm1(f(0))
    ll <- ifelse(y>0, log(p)+f(y)-log(zpos),log1p(-p))
    list(xb=xb,mu=mu,p=p,size=size,zpos=zpos,ll=ll)
  }
  scores <- function(b) {
    c <- components(b)
    size <- c$size
    mu <- c$mu
    excess <- 1/c$zpos-1
    s <- cbind(x*(used*(y-mu/c$zpos)/(1+mu/size)),z*(used-c$p))
    if (nb) {
      derivative <- function(a) digamma(a+size)-digamma(size)+log(size/(mu+size))+
        1-(size+a)/(mu+size)
      s <- cbind(s,-used*size*(derivative(y)+excess*derivative(0)))
    }
    s
  }
  gradient <- function(b) colSums(scores(b))
  steps <- 1/sqrt(colMeans(cbind(x,z,if (nb) rep(1,n))^2))
  information <- function(b,h=.02) {
    G <- function(offset) gradient(b+steps*offset)*steps
    -numDeriv::jacobian(G,rep(0,length(b)),method.args=list(eps=h,r=4))/outer(steps,steps)
  }
  b <- b0
  for (i in seq_len(6)) {
    step <- solve(information(b),gradient(b))
    b <- unname(b+step)
    if (max(abs(step))<1e-10) break
  }
  c <- components(b)
  ll <- sum(c$ll)
  H <- information(b)
  H2 <- information(b,.01)
  stopifnot(max(abs(H-H2)/pmax(1,abs(H)))<1e-7,
    max(abs(gradient(b)))<1e-7,abs(ll-as.numeric(logLik(start)))<1e-5)
  H <- (H+t(H))/2
  stopifnot(min(eigen(H,symmetric=TRUE)$values)>0)
  bread <- solve(H)
  S <- scores(b)
  if (n<1000) {
    fd <- numDeriv::jacobian(function(q)components(q)$ll,b)
    stopifnot(max(abs(fd-S))<2e-6)
  }
  sg <- rowsum(S,data$unit)
  g <- nrow(sg)
  v <- list(nonrobust=bread,robust=bread%*%crossprod(S)%*%bread*n/(n-1),
            cluster=bread%*%crossprod(sg)%*%bread*g/(g-1))
  positive_mean <- c$mu/c$zpos
  mean <- c$p*positive_mean
  variance <- mean*(1+c$mu*(1+1/c$size)-mean)
  pmf <- function(j) {
    if (!j) return(1-c$p)
    prob <- if (nb) dnbinom(j,size=c$size,mu=c$mu) else dpois(j,c$mu)
    c$p*prob/c$zpos
  }
  predictions <- data.frame(xb=c$xb,n=mean,pr=c$p,positive=positive_mean,pmf0=pmf(0),
    pmf2=pmf(2),cdf2=pmf(0)+pmf(1)+pmf(2),residuals=y-mean,pearson=(y-mean)/sqrt(variance))
  p <- length(b)
  null <- numeric()
  if (intercept) {
    base <- pscl::hurdle(y~1|1,data=data,dist=dist,zero.dist="binomial",link="logit",
      control=pscl::hurdle.control(maxit=500,reltol=1e-13))
    stopifnot(base$converged)
    ll0 <- as.numeric(logLik(base))
    null <- c(log_likelihood_null=ll0,pseudo_r_squared=1-ll/ll0)
  }
  list(b=b,v=v,predictions=predictions,delta=max(abs(b0-b)),
       stats=c(observation_count=n,log_likelihood=ll,observed_zeros=sum(y==0),
         expected_zeros=sum(pmf(0)),pearson_chi2=sum(predictions$pearson^2),
         aic=2*p-2*ll,bic=log(n)*p-2*ll,null))
}

if (sys.nframe()==0L) {
  args <- commandArgs(TRUE)
  stopifnot(length(args)==1,dir.exists(args[1]))
  file <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
  folder <- file.path(dirname(normalizePath(file)),"../zero_inflated")
  source(file.path(folder,"reference.R"))
  data <- read.csv(file.path(folder,"inputs.csv"))
  for (dist in c("poisson","negbin")) {
    for (intercept in c(TRUE,FALSE)) {
      fit <- hurdle_fit(data,c("x","w"),c("z","x"),dist,intercept)
      label <- paste0(dist,if(intercept) "" else "_nc")
      write_zi_fit(label,fit,args[1])
      cat(label,fit$stats[["log_likelihood"]],"delta",fit$delta,"\n")
    }
  }
}

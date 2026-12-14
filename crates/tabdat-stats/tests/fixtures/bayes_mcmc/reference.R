# Independent quadrature for Gaussian MCMC regression with one slope.
# Orthogonality of the centered regressor and intercept makes the slope
# and centered intercept conditionally independent given the residual SD.
gaussian_integral <- function(y, x, intercept=TRUE, slope=NULL, location=NULL,
                              uniform=FALSE, points=6001L, all_rows=FALSE) {
  n <- length(y)
  sx <- sqrt(mean((x-mean(x))^2))
  sy <- sqrt(mean((y-mean(y))^2))
  mx <- if (intercept) mean(x) else 0
  u <- x-mx
  ss <- sum(u*u)
  b <- sum(u*y)/ss
  a <- if (intercept) mean(y) else 0
  rss <- sum((y-a-u*b)^2)
  if (is.null(location)) {
    var <- (2.5*sy)^2
    if (is.null(slope)) var <- var+(mx*2.5*sy/sx)^2
    location <- c(mean(y),sqrt(var))
  }
  if (is.null(slope)) slope <- c(0,2.5*sy/sx)
  stopifnot(rss>0, !uniform || !intercept)
  # Integrate the log of sigma. Use a wide window around the ML noise
  # estimate and require negligible endpoint mass at both ends.
  scale <- sqrt(rss/n)
  grid <- seq(log(scale)-6,log(scale)+6,length.out=points)
  sig <- exp(grid)
  logw <- (1-n)*grid - rss/(2*sig^2) + dt(sig/sy,df=4,log=TRUE)
  normal <- function(value,denom,prior) {
    v <- sig^2/denom
    h <- prior[2]^2
    list(offset=.5*log(v/(h+v))-.5*(value-prior[1])^2/(h+v),
         mean=(h*value+v*prior[1])/(v+h),var=h*v/(v+h))
  }
  if (uniform) {
    s <- sig/sqrt(ss)
    lo <- (slope[1]-b)/s
    hi <- (slope[2]-b)/s
    mass <- pnorm(hi)-pnorm(lo)
    stopifnot(all(mass>0))
    delta <- (dnorm(lo)-dnorm(hi))/mass
    sb <- list(offset=log(s*mass), mean=b+s*delta,
               var=s*s*(1+(lo*dnorm(lo)-hi*dnorm(hi))/mass-delta^2))
  } else sb <- normal(b,ss,slope)
  logw <- logw+sb$offset
  if (intercept) {
    ia <- normal(a,n,location)
    logw <- logw+ia$offset
  }
  weights <- exp(logw-max(logw))
  weights <- weights/sum(weights)
  stopifnot(max(weights[c(1,points)])<1e-20)
  average <- function(z) sum(weights*z)
  if (all_rows) {
    stopifnot(intercept,!uniform)
    # Total predictive variance in centered coordinates, including residual
    # noise and the covariance of conditional means across sigma values.
    am <- average(ia$mean)
    bm <- average(sb$mean)
    av <- average(ia$var+sig^2+(ia$mean-am)^2)
    bv <- average(sb$var+(sb$mean-bm)^2)
    cov <- average((ia$mean-am)*(sb$mean-bm))
    return(cbind(mean=am+bm*u,sd=sqrt(av+2*cov*u+bv*u^2)))
  }
  interval <- function(mu,var,range=NULL,cdf=NULL) {
    center <- average(mu)
    sd <- sqrt(average(var+(mu-center)^2))
    if (is.null(cdf)) cdf <- function(z) pnorm(z,mu,sqrt(var))
    if (is.null(range)) range <- center+c(-15,15)*sd
    quant <- function(p) uniroot(function(z) average(cdf(z))-p,range,tol=1e-12)$root
    c(mean=center,sd=sd,lower=quant(.025),upper=quant(.975))
  }
  if (uniform) {
    slope_stats <- interval(sb$mean,sb$var,slope,function(z)(pnorm((z-b)/s)-pnorm(lo))/mass)
  } else slope_stats <- interval(sb$mean,sb$var)
  result <- rbind(slope=slope_stats)
  if (intercept) {
    result <- rbind(Intercept=interval(ia$mean-mx*sb$mean,ia$var+mx^2*sb$var),result)
  }
  # Interpolate a trapezoidal CDF on the same uniform log grid.
  cdf <- cumsum(weights)-weights/2
  quant <- function(p) exp(approx(cdf,grid,xout=p,ties="ordered")$y)
  result <- rbind(result,sigma=c(average(sig),sqrt(average((sig-average(sig))^2)),quant(.025),quant(.975)))
  if (intercept) {
    pred <- interval(ia$mean+u[1]*sb$mean,ia$var+u[1]^2*sb$var+sig^2)
    result <- rbind(result,predictive=pred)
  }
  result
}

reference <- function(y,x,...){
  coarse <- gaussian_integral(y,x,...,points=20001L)
  result <- gaussian_integral(y,x,...,points=40001L)
  stopifnot(max(abs(result-coarse)/pmax(1,abs(result)))<1e-5)
  result
}

# Conditional QR orientation is checked independently on an
# unbalanced, nonorthogonal design. Integrate over all slope priors
# analytically at each residual SD, then mix the conditional covariances.
multi_reference <- function(y, x, points) {
  x <- as.matrix(x)
  n <- length(y)
  mx <- colMeans(x)
  sx <- sqrt(colMeans(sweep(x,2,mx)^2))
  sy <- sqrt(mean((y-mean(y))^2))
  sd <- 2.5*sy/sx
  scale <- c(sqrt((2.5*sy)^2+sum((sd*mx)^2)),sd)
  center <- c(mean(y),rep(0,ncol(x)))
  transform <- diag(ncol(x)+1L)
  transform[1,-1] <- -mx
  z <- cbind(1,sweep(x,2,mx))
  gram <- crossprod(z)
  score <- crossprod(z,y)
  s0 <- sqrt(mean(lm.fit(z,y)$residuals^2))
  grid <- seq(log(s0)-6,log(s0)+6,length.out=points)
  collect <- function(t) {
    s <- exp(t)
    h <- chol(gram/s^2+diag(1/scale^2))
    v <- chol2inv(h)
    m <- drop(v%*%(score/s^2+center/scale^2))
    ell <- (1-n)*t + dt(s/sy,4,log=TRUE) - sum(log(diag(h))) -
            .5*(sum(((y-z%*%m)/s)^2)+sum(((m-center)/scale)^2))
    c(ell,transform%*%m,s,transform%*%v%*%t(transform))
  }
  trace <- vapply(grid,collect,numeric(1+ncol(z)+1+ncol(z)^2))
  w <- exp(trace[1,]-max(trace[1,]))
  w <- w/sum(w)
  m <- t(trace[2:(ncol(z)+2),])
  avg <- colSums(m*w)
  v <- crossprod(sweep(m,2,avg)*sqrt(w))
  v[-nrow(v),-ncol(v)] <- v[-nrow(v),-ncol(v)]+matrix(trace[-seq_len(ncol(z)+2),]%*%w,ncol(z))
  data.frame(mean=avg,v,row.names=NULL)
}

if (sys.nframe()==0L) {
  args <- commandArgs(TRUE)
  stopifnot(length(args)==1L)
  script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
  d <- read.csv(file.path(dirname(script),"../bayesian_ridge/inputs.csv"))
  data <- rbind(
    default=reference(d$y,d$x),
    custom=reference(d$y,d$x,TRUE,c(-1,.35),c(2,1)),
    bounded=reference(d$y,d$x,FALSE,c(.5,1.7),uniform=TRUE))
  rownames(data) <- c(paste0("default_",rownames(data)[1:4]),paste0("custom_",rownames(data)[5:8]),
                      "bounded_slope","bounded_sigma")
  options(digits=17)
  write.csv(data,file.path(args[1],"gaussian.csv"),quote=FALSE)
  print(data)
  small <- multi_reference(d$y,d[c("x","z","w")],2001L)
  large <- multi_reference(d$y,d[c("x","z","w")],4001L)
  stopifnot(max(abs(large-small))<1e-9)
  write.csv(large,file.path(args[1],"joint.csv"),quote=FALSE,row.names=FALSE)
}

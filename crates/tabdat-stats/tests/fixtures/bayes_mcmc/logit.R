# Independent posterior integration on the original intercept and slope.
# Input limits are wider than the posterior. Uniform slopes need finite
# boundaries and get trapezoidal half-weights at the edges.
logit_grid <- function(y,x,ar,br,intercept=TRUE,a_sd=1.5,a_mean=0,
                       b_sd=NULL,b_mean=0,bounded=FALSE,points=321L,intervals=FALSE) {
  stopifnot(length(y)==length(x), all(y %in% 0:1))
  mx <- if (intercept) mean(x) else 0
  sx <- sqrt(mean((x-mean(x))^2))
  if (is.null(b_sd)) b_sd <- 1/sx
  a <- if (intercept) seq(ar[1],ar[2],length.out=points) else 0
  b <- seq(br[1],br[2],length.out=points)
  aa <- rep(a,times=length(b))
  bb <- rep(b,each=length(a))
  logw <- rep(0,length(aa))
  if (intercept) logw <- logw + dnorm(aa+mx*bb,a_mean,a_sd,log=TRUE)
  if (!bounded) logw <- logw + dnorm(bb,b_mean,b_sd,log=TRUE)
  for (i in seq_along(x)) {
    logw <- logw + plogis(aa+x[i]*bb,lower.tail=y[i]==1,log.p=TRUE)
  }
  raw <- matrix(exp(logw-max(logw)),nrow=length(a))
  ends <- c(1,points)
  if (intercept) {
    stopifnot(max(raw[ends,])<1e-12)
    raw[ends,] <- raw[ends,]/2
  }
  if (!bounded) stopifnot(max(raw[,ends])<1e-12)
  raw[,ends] <- raw[,ends]/2
  w <- raw/sum(raw)
  ws <- as.vector(w)
  stat <- function(z,mass) {
    mean <- sum(z*mass)
    sd <- sqrt(sum(mass*(z-mean)^2))
    # CDF at nodes by integrating the interpolated density in each bin.
    dens <- mass
    dens[ends] <- 2*dens[ends]
    cdf <- c(0,cumsum((dens[-1]+dens[-points])/2))
    quant <- function(p) {
      j <- min(which(cdf>=p))
      area <- p-cdf[j-1]
      delta <- dens[j]-dens[j-1]
      t <- 2*area/(dens[j-1]+sqrt(dens[j-1]^2+2*delta*area))
      z[j-1]+(z[j]-z[j-1])*t
    }
    c(mean=mean,sd=sd,lower=quant(.025),upper=quant(.975))
  }
  bsum <- stat(b,colSums(w))
  coeff <- rbind(slope=bsum)
  if (intercept) {
    asum <- stat(a,rowSums(w))
    coeff <- rbind(Intercept=asum,coeff)
    cov <- sum(ws*(aa-asum[1])*(bb-bsum[1]))
  } else cov <- 0
  pred <- vapply(x,function(xi) sum(ws*plogis(aa+xi*bb)),numeric(1))
  result <- c(as.vector(t(coeff)),cov,pred)
  if (!intervals) return(result)
  stopifnot(intercept)
  # Integrate over the intercept below a threshold at each slope node.
  # Interpolation inside each grid interval uses its linear density.
  densities <- w
  densities[ends,] <- 2*densities[ends,]
  mass <- (densities[-points,]+densities[-1,])/2
  cumulative <- rbind(0,apply(mass,2,cumsum))
  da <- a[2]-a[1]
  offsets <- (seq_along(b)-1)*points
  limits <- function(xi) {
    cdf <- function(z) {
      index <- pmax(0,pmin(points-1,(z-xi*b-a[1])/da))
      bin <- pmin(points-2,floor(index))
      frac <- index-bin
      k <- 1+bin+offsets
      sum(cumulative[k]+frac*(densities[k]+frac*(densities[k+1]-densities[k])/2))
    }
    range <- c(min(a)+min(xi*b),max(a)+max(xi*b))
    sapply(c(.025,.975),function(q)plogis(uniroot(function(z)cdf(z)-q,range,tol=1e-10)$root))
  }
  bands <- vapply(x,limits,numeric(2))
  c(result,bands[1,],bands[2,])
}

integrated <- function(...,n=401L,tolerance=5e-4) {
  small <- logit_grid(...,points=n)
  large <- logit_grid(...,points=2*n-1)
  stopifnot(max(abs(small-large))<tolerance)
  large
}

# Multivariate normal priors. Independent Gauss-Legendre product rule on
# standardized coordinates includes the prior density at each node.
joint <- function(d,nodes) {
  k <- seq_len(nodes-1)
  jacobi <- matrix(0,nodes,nodes)
  jacobi[cbind(k,k+1)] <- k/sqrt(4*k*k-1)
  eig <- eigen(jacobi+t(jacobi),symmetric=TRUE)
  grid <- eig$values*8
  weights <- 16*eig$vectors[1,]^2*dnorm(grid)
  raw <- as.matrix(expand.grid(grid,grid,grid))
  factors <- expand.grid(weights,weights,weights)
  weight <- factors[[1]]*factors[[2]]*factors[[3]]
  x <- as.matrix(d[c("x","z")])
  mx <- colMeans(x)
  sd <- sqrt(colMeans(sweep(x,2,mx)^2))
  b <- sweep(raw,2,c(1.5,1/sd),"*")
  b[,1] <- b[,1]-drop(b[,2:3]%*%mx)
  for(i in seq_len(nrow(d))) {
    weight <- weight*plogis(b[,1]+b[,2]*x[i,1]+b[,3]*x[i,2],lower.tail=d$u[i]==1)
  }
  weight <- weight/sum(weight)
  center <- colSums(weight*b)
  delta <- sweep(b,2,center)
  cbind(center,crossprod(delta,delta*weight))
}

if (sys.nframe()==0L) {
  args <- commandArgs(TRUE)
  stopifnot(length(args)==1L)
  script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
  d <- read.csv(file.path(dirname(script),"../bayesian_ridge/inputs.csv"))
  cases <- list(
    default=integrated(d$u,d$x,c(-8,9),c(-3,3)),
    custom=integrated(d$u,d$x,c(-6,8),c(-.15,.45),
                      a_sd=.45,a_mean=1,bounded=TRUE),
    bounded=integrated(d$u,d$x,NULL,c(-.6,.4),intercept=FALSE,bounded=TRUE),
    separated=integrated(as.numeric(d$x>0),d$x,c(-8,8),c(-2,4),n=481L)
  )
  lines <- vapply(names(cases),function(name) {
    paste(c(name,sprintf("%.16g",cases[[name]])),collapse=",")
  },character(1))
  writeLines(lines,file.path(args[1],"logit.csv"))
  coarse <- joint(d,95)
  refined <- joint(d,127)
  stopifnot(max(abs(coarse-refined))<2e-6)
  write.table(refined,file.path(args[1],"logit_joint.csv"),sep=",",row.names=FALSE,col.names=FALSE)
}

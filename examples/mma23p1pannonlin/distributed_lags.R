# Independent Table 23.1 distributed lags, from the raw-history R reference.
args <- commandArgs(trailingOnly=TRUE)

gamma_reference <- function(X,y,g,b) {
  k <- ncol(X)
  groups <- function(v) rowsum(v,g,reorder=FALSE)
  total <- drop(groups(y))
  stopifnot(all(unique(g)==seq_along(total)))
  # Negative binomial firm total times the conditional multinomial allocation.
  # Optimize in log(alpha), retaining intercept and all nuisance cross terms.
  gamma_fit <- function(p) {
    size <- exp(-p[k+1])
    eta <- drop(X%*%p[seq_len(k)])
    mu <- exp(eta)
    M <- drop(groups(mu))
    q <- (size+total)/(size+M)
    h <- groups(X*mu)
    ll <- sum(dnbinom(total,size=size,mu=M,log=TRUE)+lgamma(total+1)-total*log(M))+
      sum(y*eta-lgamma(y+1))
    dg <- digamma(size+total)-digamma(size)+log(size)+1-log(size+M)-q
    score <- c(drop(crossprod(X,y-q[g]*mu)),-size*sum(dg))
    A <- crossprod(X,X*(mu*q[g]))-crossprod(h,h*(q/(size+M)))
    B <- -size*colSums(h*((M-total)/(size+M)^2))
    d2 <- trigamma(size+total)-trigamma(size)+1/size-1/(size+M)+(total-M)/(size+M)^2
    info <- rbind(cbind(A,B),c(B,-sum(size*dg+size^2*d2)))
    list(ll=ll, score=score, info=info, mu=mu)
  }
  objective <- function(p) -gamma_fit(p)$ll
  gradient <- function(p) -gamma_fit(p)$score
  opt <- optim(c(b,lnalpha=0),objective,gradient,method="BFGS",control=list(reltol=1e-13,maxit=1000))
  stopifnot(opt$convergence==0)
  p <- opt$par
  for (j in 1:4) {
    a <- gamma_fit(p)
    p[] <- p+solve(a$info,a$score)
  }
  a <- gamma_fit(p)
  V <- solve(a$info)
  numeric <- optimHess(p,objective,gradient,control=list(ndeps=rep(1e-5,k+1)))
  stopifnot(max(abs(a$score))<1e-7,max(abs(V-solve(numeric)))<1e-8)
  dimnames(V) <- list(names(p),names(p))
  list(beta=p,covariance=V,mu=a$mu)
}

# The unbalanced 40-firm fixture also checks both log mixing coordinates.
if (length(args)==2 && args[1]=="--fixture") {
  path <- args[2]
  d <- read.csv(file.path(path,"input.csv"))
  X <- model.matrix(y~x+z,data=d)
  g <- d$id
  y <- d$y
  groups <- function(v) rowsum(v,g,reorder=FALSE)
  total <- drop(groups(y))
  check <- function(b,V) {
    if(length(b)==2) {
      w <- c(1,1)
      R <- diag(2)
      h <- c(.25,-.3)
      off <- -.3
    } else {
      w <- c(1,.5,-2,.25)
      R <- rbind(c(0,1,1,0),c(1,0,0,-.1))
      h <- c(.25,.5)
      off <- -1
    }
    estimate <- sum(w*b)+off
    se <- sqrt(drop(t(w)%*%V%*%w))
    diff <- R%*%b-h
    statistic <- drop(crossprod(diff,solve(R%*%V%*%t(R),diff)))
    print(c(est=estimate,se=se,z=estimate/se,p=2*pnorm(-abs(estimate/se)),chi2=statistic,tail=pchisq(statistic,2,lower.tail=FALSE)),digits=16)
  }
  keep <- total[g]>0
  fit <- glm(y~x+z+factor(id)-1,data=d[keep,],family=poisson(),control=glm.control(epsilon=1e-14))
  m <- model.matrix(fit)
  check(coef(fit)[1:2],solve(crossprod(m,m*fitted(fit)))[1:2,1:2])
  b <- coef(glm(y~x+z,data=d,family=poisson()))
  gamma <- gamma_reference(X,y,g,b)
  check(gamma$beta,gamma$covariance)
  src <- read.csv(file.path(path,"reference.csv"))
  ref <- setNames(src$value,src$field)
  k <- c("intercept","x","z","lnvariance")
  b <- ref[paste0("estimate_",k)]
  V <- matrix(0,4,4)
  for(i in 1:4)for(j in i:4)V[j,i]<-V[i,j]<-ref[paste("covariance",k[i],k[j],sep="_")]
  check(b,V)
  quit(status=0)
}

if (length(args)!=2 || file.exists(args[2])) stop("usage: Rscript distributed_lags.R selected.csv new-directory")
options(digits=17)
d <- read.csv(args[1])
stopifnot(nrow(d)==1730, all(d$id==rep(1:346,each=5)), all(d$year==rep(1975:1979,346)))
dir.create(args[2])
file <- function(name) file.path(args[2],paste0(name,".csv"))
terms <- c("logr",paste0("logrl",1:5))
f <- reformulate(terms,"pat")
X <- model.matrix(f,d)
y <- d$pat
g <- d$id
groups <- function(v) rowsum(v,g,reorder=FALSE)
total <- drop(groups(y))
keep <- total[g]>0
stopifnot(sum(keep)==1620,sum(total==0)==22)
results <- list()
save_fit <- function(name,b,V,mu) {
  stopifnot(length(mu)==1730, all(is.finite(b)), min(eigen(V,symmetric=TRUE)$values)>0)
  # Six structural coefficients. Distinguish their sum from the joint five-lag test.
  w <- as.numeric(names(b) %in% terms)
  stopifnot(sum(w)==6)
  lag <- terms[-1]
  estimate <- sum(w*b)
  se <- sqrt(drop(t(w)%*%V%*%w))
  test <- drop(crossprod(b[lag],solve(V[lag,lag],b[lag])))
  write.csv(data.frame(term=names(b),estimate=b,se=sqrt(diag(V))),file(name),row.names=FALSE)
  write.csv(V,file(paste0(name,"_cov")),row.names=FALSE)
  d[[name]] <<- mu
  results[[name]] <<- data.frame(name,estimate,se,z=estimate/se,p=2*pnorm(-abs(estimate/se)),
    lower=estimate-qnorm(.975)*se,upper=estimate+qnorm(.975)*se,chi2=test,
    joint_p=pchisq(test,5,lower.tail=FALSE))
}

# A pooled GLM and independent firm-score sandwich.
pool <- glm(f,data=d,family=poisson(),control=glm.control(epsilon=1e-13))
b <- coef(pool)
mu <- fitted(pool)
bread <- solve(crossprod(X,X*mu))
V <- bread%*%crossprod(groups(X*(y-mu)))%*%bread*346/345
save_fit("pool",b,V,mu)

# Exchangeable Poisson marginal model. Independently build the two covariances.
pa <- gee::gee(f,id=id,data=d,family=poisson(),corstr="exchangeable",
  scale.fix=TRUE,scale.value=1,v4.4compat=TRUE,b=b,tol=1e-12,maxiter=200,silent=TRUE)
stopifnot(pa$error==0)
mu <- drop(exp(X%*%coef(pa)))
r <- (y-mu)/sqrt(mu)
rho <- (sum(groups(r)^2)-sum(r^2))/(4*sum(r^2))
stopifnot(abs(rho-pa$working.correlation[1,2])<1e-10)
B <- matrix(0,7,7)
scores <- matrix(0,346,7)
for (i in 1:346) {
  ix <- which(g==i)
  W <- diag(sqrt(mu[ix]))
  V <- W%*%(diag(5)*(1-rho)+rho)%*%W
  A <- X[ix,]*mu[ix]
  B <- B+crossprod(A,solve(V,A))
  scores[i,] <- crossprod(A,solve(V,y[ix]-mu[ix]))
}
bread <- solve(B)
robust <- bread%*%crossprod(scores)%*%bread*346/345
stopifnot(max(abs(robust-pa$robust.variance*346/345))<1e-8)
save_fit("gee",coef(pa),robust,mu)
write.csv(bread,file("gee_working"),row.names=FALSE)
write.csv(data.frame(rho),file("correlation"),row.names=FALSE)

gamma <- gamma_reference(X,y,g,b)
save_fit("gamma",gamma$beta,gamma$covariance,gamma$mu)

# Dummy-intercept Poisson GLM on the 324 positive-total firms. The joint
# information inverse profiles out 324 intercepts when extracting the slope block.
fe <- glm(update(f,.~.+factor(id)-1),data=d[keep,],family=poisson(),
  control=glm.control(epsilon=1e-13,maxit=100))
stopifnot(fe$converged,fe$rank==330)
b <- coef(fe)[terms]
design <- model.matrix(fe)
V <- solve(crossprod(design,design*fitted(fe)))[terms,terms]
mu <- rep(NA_real_,nrow(d))
mu[keep] <- fitted(fe)
save_fit("fe",b,V,mu)
write.csv(d[c("id","year","pat",terms,names(results))],file("rows"),row.names=FALSE,na="")
write.csv(do.call(rbind,results),file("contrasts"),row.names=FALSE)
print(do.call(rbind,results),digits=9)

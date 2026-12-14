# Independent development reference. Pass --fixture or an original nswpsid.da1.
# A separate Python implementation supplies the ordered pairs draw indices.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==1)
options(digits=17)
synthetic <- args[1]=="--fixture"
if (synthetic) {
  set.seed(2177)
  n <- 144
  x <- rnorm(n)
  w <- runif(n,-2,2)
  treated <- rbinom(n,1,plogis(0.35*x-0.45*w-0.3))
  y0 <- rnorm(n)+2*x-w
  y1 <- y0+0.7*x-0.25*w+1.5*treated+rnorm(n)
  data <- data.frame(id=1:n,treated,x,w,y0,y1)
  write.csv(data,"pairs.csv",row.names=FALSE,quote=FALSE)
  data <- read.csv("pairs.csv")
  X <- as.matrix(data[c("x","w")])
  D <- data$treated
  delta <- data$y1-data$y0
} else {
  data <- read.table(args[1],col.names=c("treat","age","educ","black","hisp",
    "marr","re74","re75","re78","u74","u75"))
  n <- nrow(data)
  stopifnot(n==2675,sum(data$treat)==185)
  X <- as.matrix(data[c("age","educ","black","hisp","marr","re74")])
  D <- data$treat
  delta <- data$re78-data$re75
}
X <- cbind(1,scale(X))
p <- ncol(X)
methods <- c("or","ipw","aipw")
fit <- function(i,wt=rep(1,length(i))) {
  x <- X[i,,drop=FALSE]
  d <- D[i]
  y <- delta[i]
  m <- glm.fit(x,d,weights=wt,family=quasibinomial(),
    control=glm.control(epsilon=1e-13,maxit=100))
  b <- lm.wfit(x[d==0,,drop=FALSE],y[d==0],w=wt[d==0])$coefficients
  stopifnot(m$converged,m$rank==p,all(is.finite(b)))
  ps <- plogis(drop(x %*% m$coefficients))
  cwt <- wt*(1-d)*(ps<.995)*ps/(1-ps)
  twt <- wt*d
  e <- y-drop(x %*% b)
  theta <- c(sum(twt*e)/sum(twt),
    sum((twt-cwt)*y)/sum(twt),
    sum(twt*e)/sum(twt)-sum(cwt*e)/sum(cwt))
  list(att=theta,ps=ps,cwt=cwt,coef=c(m$coefficients,b))
}
idx <- seq_len(n)
ref <- fit(idx)
# A numerical Jacobian of the joint logit, least-squares and ATT moments
# includes both generated nuisances and all random normalizing constants.
# This uses a different route from explicit coefficient influences.
moments <- function(par) {
  ps <- plogis(drop(X %*% par[seq_len(p)]))
  e <- delta-drop(X %*% par[p+seq_len(p)])
  odds <- (1-D)*(ps<.995)*ps/(1-ps)
  scores <- cbind(X*(D-ps),X*((1-D)*e))
  cbind(scores,D*(e-par[2*p+1]),(D-odds)*delta-D*par[2*p+2],
        D*(e-par[2*p+3]),odds*(e-par[2*p+4]))
}
part <- ref$cwt
weighted <- sum(part*(delta-drop(X %*% tail(ref$coef,p))))/sum(part)
par <- c(ref$coef,ref$att[1:2],ref$att[1],weighted)
score <- moments(par)
stopifnot(max(abs(colMeans(score)))<1e-6)
jac <- function(h) sapply(seq_along(par),function(j){
  step <- numeric(length(par))
  step[j] <- h*max(1,abs(par[j]))
  colMeans(moments(par+step)-moments(par-step))/(2*step[j])
})
J <- (4*jac(5e-5)-jac(1e-4))/3
influences <- -t(solve(J,t(score)))
phi <- cbind(influences[,2*p+1],influences[,2*p+2],
  influences[,2*p+3]-influences[,2*p+4])
# Cross-check derivatives by actual re-fitting with perturbed case weights.
for (j in if (synthetic) idx else c(1,130,185,186,250,1512,2675)) {
  step <- numeric(n)
  step[j] <- 0.0005
  observed <- suppressWarnings((fit(idx,1+step)$att-fit(idx,1-step)$att)*n/0.001)
  stopifnot(all(abs(observed-phi[j,]) < (if (synthetic) 1e-6 else 0.005)+1e-6*abs(phi[j,])))
}
se <- sqrt(colSums(scale(phi,center=TRUE,scale=FALSE)^2))/n
x <- as.matrix(read.csv("draws.csv",header=FALSE))
stopifnot(ncol(x)==n,all(x>=1),all(x<=n))
boot <- t(apply(x,1,function(draw)fit(draw)$att))
colnames(boot) <- methods
iqr <- apply(boot,2,IQR,type=7)/(qnorm(.75)-qnorm(.25))
radius <- apply(abs(sweep(boot,2,ref$att)),2,quantile,probs=.95,type=7)
report <- data.frame(method=methods,att=ref$att,se=se,
  lower=ref$att-qnorm(.975)*se,upper=ref$att+qnorm(.975)*se,
  p_value=2*pnorm(-abs(ref$att/se)),boot_se=iqr,boot_lower=ref$att-radius,
  boot_upper=ref$att+radius,boot_sd=apply(boot,2,sd),boot_mean=colMeans(boot))
write.csv(report,"reference.csv",row.names=FALSE,quote=FALSE)
write.csv(boot,"refits.csv",row.names=FALSE,quote=FALSE)
diagnostics <- data.frame(min_ps=min(ref$ps),max_ps=max(ref$ps),mean_ps=mean(ref$ps),
  trimmed=sum(ref$ps>=.995 & D==0),effective=sum(part)^2/sum(part^2),
  largest=max(part)/sum(part),mass=sum(part),treated=sum(D))
write.csv(diagnostics,"diagnostics.csv",row.names=FALSE,quote=FALSE)
colnames(phi) <- methods
write.csv(phi,"influences.csv",row.names=FALSE,quote=FALSE)
print(report[,1:3])
print(diagnostics)

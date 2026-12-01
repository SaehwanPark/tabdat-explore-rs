#!/usr/bin/env Rscript
# Dense base-R reference for the bounded whole-person Gaussian AR(1) bootstrap.
# Draw indices are supplied by the independent xoshiro oracle so this script
# only supplies the numerical refits and summary calculations.
args <- commandArgs(trailingOnly=TRUE)
exchangeable <- length(args)==4 && args[4]=='--exchangeable'
if((!exchangeable && length(args)!=3) || (exchangeable && length(args)!=4))
  stop('usage: Rscript ar1_gee_bootstrap_reference.R MOM.dat reference_directory draws.csv [--exchangeable]')
stopifnot(!file.exists(args[2]),file.exists(args[3]))

d <- read.table(args[1],col.names=c('lnhr','lnwg','kids','ageh','agesq','disab','id','year'))
if(exchangeable) {
  stopifnot(nrow(d)>0,nrow(d)<=5320,all(is.finite(as.matrix(d))),
    !anyDuplicated(d[c('id','year')]),all(d$id==floor(d$id)),
    all(d$year==floor(d$year) & d$year>=1979 & d$year<=1988),
    all(abs(d$lnhr)<=20),all(abs(d$lnwg)<=20))
} else stopifnot(nrow(d)>0,nrow(d)<=5320,all(is.finite(as.matrix(d))),
  !anyDuplicated(d[c('id','year')]),
  all(d$id==floor(d$id) & d$id>=1 & d$id<=532),
  all(d$year==floor(d$year) & d$year>=1979 & d$year<=1988),
  all(abs(d$lnhr)<=20),all(abs(d$lnwg)<=20))
d$source_row <- seq_len(nrow(d))
ids <- unique(d$id); G <- length(ids); T <- 10; N <- nrow(d)
if(exchangeable) stopifnot(G>=3,G<=532,all(table(d$id)>=2)) else
  stopifnot(G>=3,G<=532,N==G*T,all(table(d$id)==T),all(sort(unique(d$year))==1979:1988))
sorted <- d[order(match(d$id,ids),d$year),]
groups <- lapply(ids,function(id) which(sorted$id==id))

fit_exchangeable <- function(frame, labels) {
  unique_labels <- unique(labels); ordered <- order(match(labels,unique_labels),frame$year)
  frame <- frame[ordered,]; labels <- labels[ordered]
  unique_labels <- unique(labels); blocks <- lapply(unique_labels,function(label) which(labels==label))
  sizes <- vapply(blocks,length,integer(1)); g <- length(blocks); n <- nrow(frame)
  X <- cbind(1,frame$lnwg); y <- frame$lnhr
  beta <- unname(coef(lm(lnhr~lnwg,frame))); converged <- FALSE
  evaluate <- function(beta) {
    residual <- drop(y-X%*%beta); rss <- sum(residual^2); phi <- rss/n
    pairs <- sum(sizes*(sizes-1L)); stopifnot(pairs>0)
    rho <- sum(vapply(blocks,function(ix) {e<-residual[ix];sum(e)^2-sum(e^2)},0.0))/(phi*pairs)
    stopifnot(all(is.finite(c(beta,phi,rho))),rss>1e-12,rho<1,
      all(1+(sizes-1)*rho>1e-10))
    H <- matrix(0,2,2); scores <- matrix(0,g,2)
    for(i in seq_len(g)) {ix<-blocks[[i]];m<-sizes[i];Z<-X[ix,,drop=FALSE]
      a<-1/(phi*(1-rho));b<--rho/(phi*(1-rho)*(1+(m-1)*rho))
      zsum<-colSums(Z);esum<-sum(residual[ix]);H<-H+a*crossprod(Z)+b*tcrossprod(zsum)
      scores[i,]<-a*drop(crossprod(Z,residual[ix]))+b*zsum*esum}
    W<-solve(H);step<-drop(W%*%colSums(scores))
    list(residual=residual,phi=phi,rho=rho,W=W,step=step)
  }
  for(iteration in seq_len(100)) {value<-evaluate(beta);next_beta<-beta+value$step
    stopifnot(all(is.finite(next_beta)),all(abs(next_beta)<=100))
    if(max(abs(next_beta-beta)/(1+abs(beta)))<=1e-12) {beta<-next_beta;converged<-TRUE;break};beta<-next_beta}
  stopifnot(converged,iteration<100);final<-evaluate(beta)
  stopifnot(max(abs(final$step)/(1+abs(beta)))<=1e-10)
  list(beta=beta,phi=final$phi,rho=final$rho,iterations=iteration,step=final$step)
}

fit_ar1 <- function(frame, labels) {
  ordered <- order(labels,frame$year)
  frame <- frame[ordered,]
  labels <- labels[ordered]
  unique_labels <- unique(labels); g <- length(unique_labels); n <- nrow(frame)
  periods <- sort(unique(frame$year)); t <- length(periods)
  stopifnot(t==10,all(periods==1979:1988),all(table(labels)==t))
  blocks <- lapply(unique_labels,function(label) which(labels==label))
  X <- cbind(1,frame$lnwg); y <- frame$lnhr
  beta <- unname(coef(lm(lnhr~lnwg,frame))); converged <- FALSE
  evaluate <- function(beta) {
    residual <- drop(y-X%*%beta); rss <- sum(residual^2); phi <- rss/n
    rho <- sum(vapply(blocks,function(ix) sum(residual[ix[-1]]*residual[ix[-length(ix)]]),0.0))/(g*(t-1)*phi)
    stopifnot(all(is.finite(c(beta,phi,rho))),rss>1e-12,1-rho^2>1e-10)
    V <- phi*rho^abs(outer(seq_len(t),seq_len(t),'-')); IV <- solve(V)
    H <- matrix(0,2,2); scores <- matrix(0,g,2)
    for(i in seq_len(g)) { ix <- blocks[[i]]; Z <- X[ix,,drop=FALSE]
      H <- H + crossprod(Z,IV%*%Z)
      scores[i,] <- drop(crossprod(Z,IV%*%residual[ix])) }
    W <- solve(H); step <- drop(W%*%colSums(scores))
    list(residual=residual,rss=rss,phi=phi,rho=rho,W=W,scores=scores,step=step)
  }
  for(iteration in seq_len(100)) {
    value <- evaluate(beta); next_beta <- beta + value$step
    stopifnot(all(is.finite(next_beta)),all(abs(next_beta)<=100))
    if(max(abs(next_beta-beta)/(1+abs(beta)))<=1e-12) { beta <- next_beta; converged <- TRUE; break }
    beta <- next_beta
  }
  stopifnot(converged,iteration<100)
  final <- evaluate(beta)
  stopifnot(max(abs(final$step)/(1+abs(beta)))<=1e-10)
  list(beta=beta,phi=final$phi,rho=final$rho,iterations=iteration,step=final$step)
}

point <- if(exchangeable) fit_exchangeable(sorted,sorted$id) else fit_ar1(sorted,sorted$id)
draws <- read.csv(args[3],stringsAsFactors=FALSE)
if('indices' %in% names(draws)) {
  expanded <- lapply(seq_len(nrow(draws)),function(row) {
    indices <- as.integer(strsplit(draws$indices[row],':',fixed=TRUE)[[1]])
    data.frame(replication=draws$replication[row],position=seq_along(indices),
      step=seq_along(indices),index0=indices)
  })
  draws <- do.call(rbind,expanded)
}
stopifnot(all(c('replication','position','step','index0') %in% names(draws)),
  nrow(draws)==500*G)
draws <- draws[order(draws$replication,draws$position),]
stopifnot(identical(as.integer(draws$replication),rep(rep(1:500,each=G))),
  identical(as.integer(draws$position),rep(seq_len(G),500)))
rep_beta <- matrix(NA_real_,500,2); rep_rho <- rep(NA_real_,500); rep_phi <- rep(NA_real_,500)
rep_observations <- rep(NA_integer_,500)
for(r in seq_len(500)) {
  ix <- as.integer(draws$index0[(r-1)*G+seq_len(G)])+1L
  stopifnot(all(ix>=1 & ix<=G))
  frame <- do.call(rbind,lapply(ix,function(i) sorted[groups[[i]],]))
  sizes <- vapply(ix,function(i) length(groups[[i]]),integer(1))
  labels <- rep(seq_len(G),times=sizes)
  fit <- if(exchangeable) fit_exchangeable(frame,labels) else fit_ar1(frame,labels)
  rep_beta[r,] <- fit$beta; rep_rho[r] <- fit$rho; rep_phi[r] <- fit$phi
  rep_observations[r] <- nrow(frame)
}

mean_anchor <- function(x) x[1] + sum(x-x[1])/length(x)
variance <- function(x) sum((x-mean_anchor(x))^2)/(length(x)-1)
type7 <- function(x,p) { x <- sort(x); h <- (length(x)-1)*p; lo <- floor(h)+1; hi <- ceiling(h)+1; x[lo]+(x[hi]-x[lo])*(h-floor(h)) }
names <- c('_cons','lnwg'); estimate <- point$beta
means <- apply(rep_beta,2,mean_anchor); vars <- apply(rep_beta,2,variance)
summary <- data.frame(parameter=names,estimate=estimate,bootstrap_mean=means,bias=means-estimate,
  standard_error=sqrt(vars),ci_lower=vapply(seq_len(2),function(i) type7(rep_beta[,i],.025),0.0),
  ci_upper=vapply(seq_len(2),function(i) type7(rep_beta[,i],.975),0.0))
covariance <- cov(rep_beta)
group_sizes <- vapply(groups,length,integer(1))
fit <- data.frame(observations=N,people=G,periods=if(exchangeable) max(group_sizes) else T,
  minimum_periods=min(group_sizes),maximum_periods=max(group_sizes),intercept=point$beta[1],slope=point$beta[2],
  rho=point$rho,phi=point$phi,iterations=point$iterations)
replicates <- data.frame(replication=seq_len(500),intercept=rep_beta[,1],slope=rep_beta[,2],rho=rep_rho,phi=rep_phi)
if(exchangeable) replicates$observations <- rep_observations
prediction <- sorted
prediction$ar1_mean <- point$beta[1]+point$beta[2]*prediction$lnwg
prediction$ar1_residual <- prediction$lnhr-prediction$ar1_mean
prediction <- prediction[order(prediction$source_row),]
write_precise <- function(frame,name) {
  text <- as.data.frame(lapply(frame,function(x) if(is.numeric(x)) sprintf('%.17g',x) else x))
  write.table(text,file.path(args[2],name),sep=',',quote=FALSE,row.names=FALSE,col.names=TRUE)
}
dir.create(args[2]); write_precise(fit,'fit.csv'); write_precise(summary,'coefficients.csv')
write_precise(replicates,'replicates.csv'); write_precise(prediction,'predictions.csv')
draws_out <- draws[c('replication','position','step','index0')]
write_precise(draws_out,'draws.csv')
covariance_rows <- expand.grid(row=names,column=names,kind='bootstrap',stringsAsFactors=FALSE)
covariance_rows$value <- as.vector(covariance)
write_precise(covariance_rows[c('kind','row','column','value')],'covariance.csv')
cat(R.version.string,if(exchangeable) 'exchangeable' else 'AR1','N',N,'G',G,'replications',500,'rho',point$rho,'\n')

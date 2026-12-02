#!/usr/bin/env Rscript
# Independent fixed-draw Base R replay for the Chapter 12 MSL/MSM example.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==4, all(file.exists(args[1:3])), !file.exists(args[4]))
dir.create(args[4])
options(digits=17)
observations <- read.csv(args[1], check.names=FALSE)
msl <- read.csv(args[2], check.names=FALSE)
msm <- read.csv(args[3], check.names=FALSE)
stopifnot(identical(names(observations),c('source_row','u','e','y')),
  identical(names(msl),c('simulation','row','gumbel')),
  identical(names(msm),c('simulation','row','gumbel','normal_u')))
n <- nrow(observations); simulations <- max(msl$simulation)
stopifnot(n>2, simulations>=2, nrow(msl)==n*simulations,
  nrow(msm)==n*simulations, all(is.finite(as.matrix(observations))),
  all(is.finite(as.matrix(msl))), all(is.finite(as.matrix(msm))))
stopifnot(identical(msl$simulation,rep(seq_len(simulations),each=n)),
  identical(msl$row,rep(seq_len(n),simulations)),
  identical(msm$simulation,rep(seq_len(simulations),each=n)),
  identical(msm$row,rep(seq_len(n),simulations)))
y <- observations$y
g <- matrix(msl$gumbel,nrow=simulations,byrow=TRUE)
mg <- t(g)
density <- function(theta) {
  residual <- y - theta - mg
  rowMeans(exp(-0.5*residual^2)/sqrt(2*pi))
}
loglik <- function(theta) sum(log(density(theta)))
score <- function(theta) {
  residual <- y - theta - mg
  weights <- exp(-0.5*residual^2)
  sum(rowSums(residual*weights)/rowSums(weights))
}
information <- function(theta) {
  residual <- y - theta - mg
  weights <- exp(-0.5*residual^2)
  row_score <- rowSums(residual*weights)/rowSums(weights)
  sum(rowSums((1-residual^2)*weights)/rowSums(weights) + row_score^2)
}
interval <- c(min(y)-10,max(y)+10)
stopifnot(score(interval[1])>0,score(interval[2])<0)
theta <- uniroot(score,interval,tol=1e-12)$root
info <- information(theta)
msl_log_density <- log(density(theta))
msl_score <- {
  residual <- y-theta-mg; weights <- exp(-0.5*residual^2)
  rowSums(residual*weights)/rowSums(weights)
}
g2 <- matrix(msm$gumbel,nrow=simulations,byrow=TRUE)
z2 <- matrix(qnorm(msm$normal_u),nrow=simulations,byrow=TRUE)
gmean <- colMeans(g2); zmean <- colMeans(z2)
moment <- y-gmean-zmean
msm_theta <- mean(moment)
msm_row_se <- sd(moment)/sqrt(n)
msm_author_se <- sd(moment)/sqrt(simulations)
write_numeric <- function(data,path) {
  formatted <- as.data.frame(lapply(data,function(x) if(is.numeric(x)) sprintf('%.17g',x) else x))
  write.table(formatted,path,sep=',',quote=FALSE,row.names=FALSE,col.names=TRUE)
}
rows <- data.frame(source_row=observations$source_row,u=observations$u,e=observations$e,y=y,
  msl_log_density=msl_log_density,msl_score=msl_score,msm_gumbel_mean=gmean,
  msm_normal_mean=zmean,msm_moment=moment)
fit <- data.frame(observations=n,simulations=simulations,seed=10101,
  msl_theta=theta,msl_log_likelihood=sum(msl_log_density),msl_score=sum(msl_score),
  msl_information=info,msl_se=1/sqrt(info),msl_objective_gap=0,
  msm_theta=msm_theta,msm_row_se=msm_row_se,msm_author_se=msm_author_se)
write_numeric(fit,file.path(args[4],'fit.csv'))
write_numeric(rows,file.path(args[4],'rows.csv'))
cat('reference MSL theta',theta,'MSM theta',msm_theta,'rows',n,'simulations',simulations,'\n')

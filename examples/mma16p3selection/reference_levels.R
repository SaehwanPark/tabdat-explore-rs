#!/usr/bin/env Rscript
# Independently integrate over the selection disturbance, conditional on
# which the log outcome has mean xb + lambda*u and variance sigma²-lambda².
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==3L,!file.exists(args[3]))
d <- read.csv(args[1])
g <- read.csv(args[2])
dir.create(args[3])
getq <- function(key){
  x <- g$value[g$quantity==key]
  stopifnot(length(x)==1L,is.finite(x))
  x
}
single <- function(x) readBin(writeBin(as.double(x),raw(),size=4L),"double",length(x),size=4L)
for (m in c("ml","twostep")) {
  s <- if(m=="ml") "hml" else "h2s"
  p <- if(m=="ml") "ml_" else "ts_"
  sigma <- getq(paste0("heckman_",m,"_sigma"))
  lambda <- getq(paste0("heckman_",m,"_lambda"))
  prob <- d[[paste0(m,"_probability")]]
  z <- qnorm(prob)
  xb <- d[[paste0(m,"_xb")]]
  cond <- d[[paste0(m,"_ycond")]]
  imr <- d[[paste0(m,"_mills")]]
  stopifnot(all(is.finite(z)),sigma>abs(lambda))
  contributions <- vapply(seq_along(z),function(i){
    density <- function(u) exp(dnorm(u,log=TRUE)+xb[i]+lambda*u+(sigma^2-lambda^2)/2)
    area <- integrate(density,-z[i],Inf,rel.tol=1e-12,abs.tol=1e-12)
    stopifnot(area$value>0,area$abs.error<1e-10*area$value)
    area$value
  },numeric(1))
  stopifnot(max(abs(contributions/(exp(xb+sigma^2/2)*pnorm(z+lambda))-1))<1e-11)
  d[[paste0(p,"positive")]] <- contributions/prob
  d[[paste0(p,"all")]] <- contributions
  d[[paste0(p,"sigma")]] <- sigma
  d[[paste0(p,"log_xb")]] <- xb
  d[[paste0(p,"log_cond")]] <- cond
  d[[paste0(p,"log_contribution")]] <- prob*cond
  d[[paste0(p,"pr")]] <- prob
  d[[paste0(p,"mills")]] <- imr
  d[[paste0("ystar",s)]] <- single(xb)
  d[[paste0("ypos",s)]] <- single(cond)
  d[[paste0("yall",s)]] <- single(prob*cond)
  d[[paste0("invmill",s)]] <- single(imr)
  d[[paste0("probsel",s)]] <- single(prob)
  author <- single(exp(single(cond)+sigma^2/2))
  d[[paste0("pMEDpos",s)]] <- author
  d[[paste0("pMEDall",s)]] <- single(single(prob)*author)
}
write.csv(d,file.path(args[3],"levels.csv"),row.names=FALSE,na="")
panel <- function(vars,selected=FALSE){
  x <- d[if(selected) d$DMED==1 else rep(TRUE,nrow(d)),vars]
  stopifnot(!anyNA(x))
  stats <- t(vapply(x,function(a)c(mean(a),sd(a),min(a),max(a)),numeric(4)))
  colnames(stats) <- c("mean","sd","min","max")
  out <- file.path(args[3],paste(vars,collapse="-"))
  write.csv(stats,paste0(out,"-summary.csv"))
  write.csv(cor(x),paste0(out,"-cor.csv"))
}
for (s in c("hml","h2s")){
  panel(paste0(c("ystar","ypos","invmill","probsel","yall"),s))
  panel(c("LNMED",paste0("ypos",s),"MED",paste0("pMEDpos",s)),TRUE)
  panel(c("LNMED",paste0("ypos",s),"MED","pMEDpos2part"),TRUE)
  panel(c("MED",paste0("pMEDall",s),"DMED",paste0("probsel",s)))
}
panel(c("MED","pMEDpos2part","pMEDposhml","pMEDposh2s"),TRUE)
panel(c("MED","pMEDall2part","pMEDallhml","pMEDallh2s","DMED","probsel2part","probselhml","probselh2s"))
panel(c("MED","pMEDpos2part","ml_positive","ts_positive"),TRUE)
panel(c("MED","pMEDall2part","ml_all","ts_all"))

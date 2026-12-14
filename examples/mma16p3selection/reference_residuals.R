#!/usr/bin/env Rscript
# Base R references for Stata [R] sktest and regress postestimation.
normality <- function(values) {
  values <- values[is.finite(values)]
  n <- length(values)
  stopifnot(n>=8,sd(values)>0)
  z <- (values-mean(values))/sqrt(mean((values-mean(values))^2))
  g <- mean(z^3)
  b <- mean(z^4)
  Y <- g*sqrt((n+1)*(n+3)/(6*(n-2)))
  B <- 3*(n^2+27*n-70)*(n+1)*(n+3)/((n-2)*(n+5)*(n+7)*(n+9))
  W <- sqrt(sqrt(2*(B-1))-1)
  alpha <- sqrt(2/(W^2-1))
  z1 <- log(Y/alpha+sqrt((Y/alpha)^2+1))/sqrt(log(W))
  Eb <- 3*(n-1)/(n+1)
  Vb <- 24*n*(n-2)*(n-3)/((n+1)^2*(n+3)*(n+5))
  X <- (b-Eb)/sqrt(Vb)
  s <- 6*(n^2-5*n+2)/((n+7)*(n+9))*sqrt(6*(n+3)*(n+5)/(n*(n-2)*(n-3)))
  A <- 6+8/s*(2/s+sqrt(1+4/s^2))
  t <- (1-2/A)/(1+X*sqrt(2/(A-4)))
  z2 <- (1-2/(9*A)-sign(t)*abs(t)^(1/3))/sqrt(2/(9*A))
  raw <- z1^2+z2^2
  zc <- -qnorm(-raw/2,log.p=TRUE)
  threshold <- 0.55*n^0.2-0.21
  a1 <- (-5+3.46*log(n))*n^-1.37
  b1 <- 1+(0.854-0.148*log(n))*n^-0.55
  a2 <- a1-2.13/(1-2.37*log(n))*threshold
  b2 <- b1+2.13/(1-2.37*log(n))
  Z <- if (zc < -1) zc else if (zc < threshold) a1+b1*zc else a2+b2*zc
  lp <- pnorm(Z,lower.tail=FALSE,log.p=TRUE)
  c(observation_count=n,skewness=g,kurtosis=b,skewness_z=z1,kurtosis_z=z2,
    skewness_p=2*pnorm(-abs(z1)),kurtosis_p=2*pnorm(-abs(z2)),raw_chi_squared=raw,
    chi_squared=-2*lp,p_value=exp(lp),log_p_value=lp)
}

variance_tests <- function(residual,fitted,design) {
  u <- residual^2/mean(residual^2)
  n <- length(u)
  do.call(rbind,lapply(c(FALSE,TRUE),function(rhs){
    Z <- if (rhs) design else matrix(fitted,ncol=1)
    aux <- lm(u~Z)
    q <- ncol(Z)
    explained <- sum((fitted.values(aux)-mean(u))^2)
    score <- explained/2
    r2 <- summary(aux)$r.squared
    F <- unname(summary(aux)$fstatistic[1])
    values <- c(score,n*r2,F)
    probabilities <- c(pchisq(values[1:2],q,lower.tail=FALSE),pf(F,q,n-q-1,lower.tail=FALSE))
    data.frame(rhs=rhs,method=c("normal","iid","fstat"),observation_count=n,
               df_numerator=q,df_denominator=c(NA,NA,n-q-1),explained_sum_squares=explained,
               auxiliary_r_squared=r2,statistic=values,p_value=probabilities)
  }))
}

args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2L, !file.exists(args[2]))
dir.create(args[2])
save_table <- function(x, name) {
  write.csv(x, file.path(args[2],paste0(name,".csv")),row.names=FALSE,na="")
}
X <- c("LC","IDP","LPI","FMDE","PHYSLIM","NDISEASE","HLTHG","HLTHF","HLTHP",
       "LINC","LFAM","EDUCDEC","AGE","FEMALE","CHILD","FEMCHILD","BLACK")
d <- read.table(args[1],na.strings=".",col.names=c("DMED","MED","LNMED",X))
keep <- d$MED>0
stopifnot(nrow(d)==5574L, sum(keep)==4281L, all(keep==!is.na(d$LNMED)))
fit <- lm(reformulate(X,response="LNMED"),data=d[keep,],na.action=na.fail)
stopifnot(fit$rank==18,df.residual(fit)==4263)
e <- unname(resid(fit))
single <- function(x) readBin(writeBin(as.double(x),raw(),size=4L),"double",length(x),size=4L)
save_table(data.frame(source_row=which(keep),residual=e,rLNMED=single(e)),"residuals")
save_table(variance_tests(e,fitted(fit),model.matrix(fit)[,-1]),"variance")
values <- list(LNMED=d$LNMED[keep],rLNMED=single(e),MED=d$MED[keep],part_residual=e)
save_table(data.frame(variable=names(values),do.call(rbind,lapply(values,normality))),"normality")

summarize <- function(x,name) {
  x <- x[is.finite(x)]
  data.frame(variable=name,count=length(x),mean=mean(x),std_dev=sd(x),minimum=min(x),maximum=max(x))
}
save_table(do.call(rbind,lapply(c("MED","DMED","LNMED",X),function(n) summarize(d[[n]],n))),"summary")
save_table(do.call(rbind,lapply(c("MED","LNMED"),function(n) summarize(d[[n]][keep],n))),"positive")
detail <- c("MED","LNMED")
save_table(do.call(rbind,lapply(sort(detail),function(name){
  x <- d[[name]][keep]
  pct <- c(1,5,10,25,50,75,90,95,99)
  z <- (x-mean(x))/sqrt(mean((x-mean(x))^2))
  data.frame(term=name,pct=pct,type7=quantile(x,pct/100,type=7),
             percentile_value=quantile(x,pct/100,type=2),
             tail_value=c(head(sort(x),4),NA,tail(sort(x),4)),
             variance=ifelse(pct==50,var(x),NA),skewness=ifelse(pct==50,mean(z^3),NA),
             kurtosis=ifelse(pct==50,mean(z^4),NA))
})),"detail")

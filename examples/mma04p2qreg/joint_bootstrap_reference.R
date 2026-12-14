# R 4.6, quantreg 6.1. Use the original ASC or DTA with common row draws.
# Usage: Rscript joint_bootstrap_reference.R input-file draws.csv output-directory
options(digits=17)
a<-commandArgs(TRUE);dir.create(a[3],recursive=TRUE,showWarnings=FALSE)
stata <- grepl("[.]dta$",a[1],ignore.case=TRUE)
if (stata) {
  d <- foreign::read.dta(a[1],convert.factors=FALSE)
  stopifnot(identical(names(d),c("sex","age","educyr98","farm","urban98","hhsize",
                                "lhhexp1","lhhex12m","lnrlfood")))
  stopifnot(sum(is.na(d$lhhex12m))==993, sum(d$lhhex12m==0,na.rm=TRUE)==2)
  raw <- data.frame(source_row=seq_len(nrow(d)),d)
  # Emit every stored float round-trip exactly for an all-cell comparison.
  exact <- function(x) ifelse(is.na(x),"",sprintf("%.17g",x))
  write.csv(lapply(raw,exact),file.path(a[3],"source.csv"),row.names=FALSE,quote=FALSE)
} else {
  d<-as.data.frame(scan(a[1],what=list(0,0,0,'','',0,0,0,0),na.strings='.',quote='"',quiet=TRUE),stringsAsFactors=FALSE)
  names(d)<-c('sex','age','educyr98','farm','urban98','hhsize','lhhexp1','lhhex12m','lnrlfood')
}
stopifnot(nrow(d)==5999);d$source_row<-seq_len(nrow(d))
d<-d[is.finite(d$lhhexp1)&is.finite(d$lhhex12m),];stopifnot(nrow(d)==5006)
d$lntotal<-d$lhhexp1;d$lnmed<-d$lhhex12m
qs<-(1:19)/20;fit<-function(z)as.vector(coef(quantreg::rq(lnmed~lntotal,z,tau=qs,method='br')))
original<-fit(d);draws<-read.csv(a[2]);stopifnot(nrow(draws)==200,identical(draws$replication,1:200))
estimates<-t(vapply(draws$indices,function(v){
 ix<-as.integer(strsplit(v,':',fixed=TRUE)[[1]])+1
 stopifnot(length(ix)==5006,all(ix>=1&ix<=5006));fit(d[ix,])
},numeric(38)))
if (stata) {
  write.csv(estimates,file.path(a[3],"refits.csv"),row.names=FALSE,quote=FALSE)
  fit0 <- lm(lnmed~lntotal,d)
  n <- nrow(d)
  qrX <- qr(model.matrix(fit0))
  influence <- backsolve(qr.R(qrX),t(qr.Q(qrX)))
  v <- tcrossprod(sweep(influence,2,residuals(fit0),"*"))*n/(n-2)
  ols <- data.frame(b=coef(fit0),classical=vcov(fit0),hc1=v)
  colnames(ols) <- c("value","v00","v01","hc00","hc01")
  write.csv(ols,file.path(a[3],"ols.csv"),row.names=FALSE,quote=FALSE)
  difference <- estimates[,30]-estimates[,10]
  slope <- original[30]-original[10]
  paired <- data.frame(estimate=slope,se=sd(difference),F=slope^2/var(difference))
  write.csv(paired,file.path(a[3],"paired.csv"),row.names=FALSE,quote=FALSE)
}
V<-cov(estimates);means<-colMeans(estimates);rows<-list()
emit<-function(path,value)rows[[length(rows)+1]]<<-data.frame(path,value=unname(value))
for(j in 1:38){
 v<-c(estimate=original[j],bootstrap_mean=means[j],bias=means[j]-original[j],standard_error=sqrt(V[j,j]),ci_lower=quantile(estimates[,j],.025,type=7,names=FALSE),ci_upper=quantile(estimates[,j],.975,type=7,names=FALSE))
 for(n in names(v))emit(paste0('/coefficients/',j-1,'/',n),v[[n]])
 for(k in 1:38)emit(paste0('/covariance_matrix/',j-1,'/',k-1),V[j,k])
}
write.csv(do.call(rbind,rows),file.path(a[3],'reference.csv'),row.names=FALSE,quote=FALSE)
slope_index<-seq(2,38,2)
slope_estimate<-original[slope_index]
slope_se<-sqrt(diag(V)[slope_index])
ols_slope<-unname(coef(lm(lnmed~lntotal,d))[2])
figure41<-data.frame(quantile=qs,estimate=slope_estimate,standard_error=slope_se,lower=slope_estimate-1.96*slope_se,upper=slope_estimate+1.96*slope_se,ols_coefficient=ols_slope)
write.csv(figure41,file.path(a[3],'figure_4_1.csv'),row.names=FALSE,quote=FALSE)
out<-d[,c('source_row','lntotal','lnmed')]
out$median<-original[19]+original[20]*d$lntotal;out$median_residual<-d$lnmed-out$median
write.csv(out,file.path(a[3],'cohort.csv'),row.names=FALSE,quote=FALSE)
cat(R.version.string,'quantreg',as.character(packageVersion('quantreg')),';',length(rows),'quantities\n')

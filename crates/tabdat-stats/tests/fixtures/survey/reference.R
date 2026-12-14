# Generate a small W/R stratified reference. Run in this fixture directory.
suppressPackageStartupMessages(library(survey))
i <- 1:27
d <- data.frame(id=i,h=rep(1:3,c(6,9,12)),unit=rep(c(1:2,1:3,1:4),each=3),
  w=((i*13)%%11+1)/4,a=(i*7)%%13-5,b=(i*i)%%17+3,x=as.numeric(i%%4==0),
  domain=as.integer(i%%3!=1))
# A PSU without domain members remains in the design.
d$domain[d$h==2 & d$unit==2] <- 0
write.csv(d,"sample.csv",row.names=FALSE,quote=FALSE)
design <- svydesign(ids=~unit,strata=~h,weights=~w,nest=TRUE,data=d)
stopifnot(degf(design)==6)
out <- list()
for (member in 0:1) {
  z <- if(member==0) design else subset(design,domain==1)
  for (mode in c("mean","total")) {
    a <- if(mode=="mean") svymean(~a+b+x,z) else svytotal(~a+b+x,z)
    ci <- confint(a,df=degf(design))
    out[[length(out)+1]] <- data.frame(domain=member,mode,name=names(coef(a)),
      estimate=coef(a),se=SE(a),lower=ci[,1],upper=ci[,2],vcov(a),w=sum(weights(z)))
  }
}
out <- do.call(rbind,out)
for (j in 4:ncol(out)) out[[j]] <- sprintf("%.17g",out[[j]])
write.table(out,"reference.csv",sep=",",quote=FALSE,row.names=FALSE)

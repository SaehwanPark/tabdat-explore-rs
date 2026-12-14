args <- commandArgs(TRUE)
stopifnot(length(args)==2L)
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
source(file.path(dirname(script),"../../crates/tabdat-stats/tests/fixtures/bayes_mcmc/logit.R"))
source_rows <- read.csv(args[1])
d <- subset(source_rows,mode %in% c(2,4))
y <- as.numeric(d$mode==4)
x <- log(d$pcharter/d$ppier)
stopifnot(nrow(source_rows)==1182,nrow(d)==630,sum(y)==452,all(diff(d$source_row)>0))
ref <- integrated(y,x,c(0,4.5),c(-4,0),n=181L,tolerance=1e-3,intervals=TRUE)
print(ref[1:9],digits=12)
p <- matrix(ref[-(1:9)],ncol=3)
stopifnot(all(p[,2]<p[,1]),all(p[,3]>p[,1]))
print(apply(p,2,range))
write.csv(data.frame(name=c("Intercept","lnrelp"),mean=ref[c(1,5)],sd=ref[c(2,6)],
  lower=ref[c(3,7)],upper=ref[c(4,8)],covariance=ref[9]),
  file.path(args[2],"posterior.csv"),row.names=FALSE,quote=FALSE)
write.csv(data.frame(source_row=d$source_row,y=y,x=x,probability=p[,1],lower=p[,2],upper=p[,3]),
  file.path(args[2],"predictive.csv"),row.names=FALSE,quote=FALSE)

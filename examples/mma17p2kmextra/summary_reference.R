# Developer-only first-crossing reference. R's default quantile function
# can interpolate a plateau, so read the fitted KM steps directly.
library(survival)
art <- read.csv("censored.csv")
emp <- read.csv("duration.csv")
heart <- read.csv("observations.csv")
a <- transform(art, start=0, stop=duration, event=failed, id=source_row)
b <- transform(emp, start=0, stop=spell, event=censor1, id=source_row)
stopifnot(nrow(a)==80, sum(a$event)==40, sum(a$stop)==3170,
          nrow(b)==3343, sum(b$event)==1073, sum(b$stop)==20887,
          nrow(heart)==172, length(unique(heart$id))==103, sum(heart$event)==75)
summarize <- function(x, name) {
  fit <- survfit(Surv(start,stop,event)~1, x, id=id, stype=1, ctype=1, robust=FALSE)
  first <- function(y) fit$time[which(fit$surv<=y)[1]]
  days <- sum(x$stop-x$start)
  data.frame(sample=name, subjects=length(unique(x$id)), intervals=nrow(x),
             failures=sum(x$event), time_at_risk=days, incidence_rate=sum(x$event)/days,
             p25=first(.75), p50=first(.5), p75=first(.25))
}
describe <- function(x, name) {
  by_subject <- t(vapply(split(x,x$id),function(v) {
    v <- v[order(v$start),]
    stopifnot(all(head(v$stop,-1)==tail(v$start,-1)))
    c(records=nrow(v),first_entry=min(v$start),final_exit=max(v$stop),
      time_at_risk=sum(v$stop-v$start),failures=sum(v$event))
  }, numeric(5)))
  data.frame(sample=name, key=colnames(by_subject),mean=colMeans(by_subject),
             minimum=apply(by_subject,2,min), median=apply(by_subject,2,median),
             maximum=apply(by_subject,2,max))
}
cases <- list(art=a,emp=b,heart=heart)
stats <- rbind(do.call(rbind,Map(summarize,cases,names(cases))),
               summarize(subset(b,ui==0),"ui0"),summarize(subset(b,ui==1),"ui1"))
desc <- do.call(rbind,Map(describe,cases,names(cases)))
write.table(stats,"quartiles.csv",row.names=FALSE,quote=FALSE,sep=",")
write.table(desc,"per_subject.csv",row.names=FALSE,quote=FALSE,sep=",")
print(stats)

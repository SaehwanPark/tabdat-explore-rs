# Run in the survey fixture directory, using R with survey.
source("../../../../../examples/nhanes-survey/binary_reference.R")
i <- 1:96
h <- (i-1)%/%24 + 1
u <- (i-1)%/%8 %% 3 + 1
a <- ((i*7)%%23-11)/4
b <- ((i*i+3*i+5)%%17)/5
member <- as.integer(u!=3 & (i%%4!=1))
w <- 1 + ((13*i)%%19)/4
y <- as.integer(plogis(.2 + a*.48 - b*.42) > ((i*37)%%97+.5)/97)
a[3] <- NA_real_
b[22] <- NA_real_
y[c(4,18)] <- NA_integer_
d <- data.frame(i,h,u,w,member,a,b,y)
write_ref("binary_sample",d)
output <- data.frame(i)
for (sub in c(FALSE,TRUE)){
  eligible <- complete.cases(d) | (sub & !member)
  full <- svydesign(ids=~u,strata=~h,weights=~w,nest=TRUE,data=d[eligible,])
  for (link in c("logit","probit")){
    key <- paste0("binary_",link,if(sub)"_sub" else "_full")
    out <- reference(full,if(sub) member[eligible]==1 else NULL,y~a+b,
       link,key,d,c(a=1,b=-2),2)
    output <- cbind(output,out)
  }
}
write_ref("binary_expected",output)

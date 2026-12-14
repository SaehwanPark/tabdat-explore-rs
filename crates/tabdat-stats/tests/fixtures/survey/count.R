# Run in the survey fixture directory after binary.R, using R with survey.
source("../../../../../examples/nhanes-survey/glm_reference.R")
d <- read.csv("binary_sample.csv")
d$count <- with(d,(i*53)%%7 + as.integer(a>0)+y)
write_ref("count_sample",d[c("i","h","u","w","member","a","b","count")])
output <- data.frame(i=d$i)
for (sub in c(FALSE,TRUE)){
  eligible <- complete.cases(d) | (sub & !d$member)
  full <- svydesign(ids=~u,strata=~h,weights=~w,nest=TRUE,data=d[eligible,])
  key <- if(sub) "count_sub" else "count_full"
  out <- reference(full,if(sub) d$member[eligible]==1 else NULL,count~a+b,
     "poisson",key,d,c(a=1,b=-2),2)
  output <- cbind(output,out)
}
write_ref("count_expected",output)

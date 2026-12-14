source(file.path(dirname(sub("^--file=", "", grep("^--file=",commandArgs(),value=TRUE)[1])), "binary_reference.R"))
d <- readstata13::read.dta13("nhanes2d.dta", convert.factors=FALSE)
stopifnot(nrow(d)==10351, sum(d$female)==5436, sum(d$finalwgt)==117157513,
          !anyNA(d[c("highbp","height","weight","age","female")]))
original <- svydesign(ids=~psu,strata=~strata,weights=~finalwgt,nest=TRUE,data=d)
stopifnot(degf(original)==31)
predictions <- data.frame(sampl=d$sampl,w=d$finalwgt,female=d$female)
for (link in c("logit","probit")) {
  predictions <- cbind(predictions,
    reference(original,NULL,highbp~height+weight+age+female,
      link,paste0(link,"_full"),d,c(age=10),2:3),
    reference(original,d$female==1,highbp~height+weight+age,
      link,paste0(link,"_sub"),d,c(age=10),2:3))
}
write_ref("binary_predictions",predictions)

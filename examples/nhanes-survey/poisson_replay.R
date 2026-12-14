source(file.path(dirname(sub("^--file=", "", grep("^--file=",commandArgs(),value=TRUE)[1])), "glm_reference.R"))
d <- readstata13::read.dta13("nhanes2d.dta", convert.factors=FALSE)
stopifnot(nrow(d)==10351,sum(d$rural)==3803, sum(d$finalwgt)==117157513,
          !anyNA(d[c("houssiz","age","rural","female")]), all(d$houssiz %in% 1:14))
rural_psus <- xtabs(rural ~ strata+psu,d) > 0
stopifnot(sum(rural_psus)==52, all(as.integer(table(rowSums(rural_psus)))==c(2,6,23)))
d$others <- d$houssiz-1
d$decade <- (d$age-40)/10
d$square <- d$decade^2
original <- svydesign(ids=~psu,strata=~strata,weights=~finalwgt,nest=TRUE,data=d)
stopifnot(degf(original)==31)
predictions <- data.frame(sampl=d$sampl,w=d$finalwgt,rural=d$rural,others=d$others,
                          decade=d$decade,square=d$square)
predictions <- cbind(predictions,
  reference(original,NULL,others~decade+square+female+rural,
    "poisson","poisson_full",d,c(decade=1,square=1),2:3),
  reference(original,d$rural==1,others~decade+square+female,
    "poisson","poisson_sub",d,c(decade=1,square=1),2:3))
write_ref("poisson_predictions",predictions)

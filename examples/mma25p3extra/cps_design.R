# Source columns and Stata float storage for generated products.
cps_design <- function(root) {
  x <- read_arm_data(file.path(root,"propensity_cps.dta"),16177)
  treated <- read_arm_data(file.path(root,"nswre74_treated.dta"),185)
  stopifnot(sum(x$treat)==185,
    identical(unname(as.matrix(x[1:185,])),unname(as.matrix(treated))))
  raw <- x
  x$u74 <- as.integer(x$re74==0)
  x$u75 <- as.integer(x$re75==0)
  check_ascii(x,file.path(root,"propensity_cps.asc"))
  x <- transform(x,age2=age^2,age3=age^3,edu2=edu^2,
    edure74=binary32(edu*re74),edre74age3=binary32(edu*re74*age^3))
  d <- transform(x,source_row=seq_len(nrow(x)),u74_raw=raw$u74,u75_raw=raw$u75,
    re742=binary32(re74^2),re752=binary32(re75^2),blacku74=black*u74)
  d <- transform(d,age_s=age/10,age_s2=age2/100,age_s3=age3/1000,
    edu_s=edu/10,edu_s2=edu2/100,edu_re74=edure74/1e5,
    re74_s=re74/1e4,re75_s=re75/1e4,re74_s2=re742/1e8,re75_s2=re752/1e8)
  list(summary=x,design=d)
}

cps_models <- list(
  pdw02=c("age_s","age_s2","age_s3","edu_s","edu_s2","married","nodegree",
    "black","hisp","re74_s","re75_s","u74","u75","edu_re74"),
  pdw99=c("age_s","age_s2","edu_s","edu_s2","nodegree","married","black",
    "hisp","re74_s","re75_s","u74","u75","edu_re74","age_s3"),
  pbi02=c("age_s","age_s2","edu_s","edu_s2","married","black","hisp",
    "re74_s","re75_s","re74_s2","re75_s2","blacku74"))

source(file.path(dirname(sub("^--file=", "", grep("^--file=",commandArgs(),value=TRUE)[1])), "reference.R"))
d <- readstata13::read.dta13("klein.dta",convert.factors=FALSE)
stopifnot(nrow(d)==22,all(d$yr==1920:1941))
system_iv(d,list(consump~wagepriv+wagegovt,wagepriv~consump+govt+capital1),
  c("wagegovt","govt","capital1"),c("consump","wagepriv"),"klein",c(0,1,0,0,-1,0,0),c(2,5))
for(iterate in c(FALSE,TRUE)) {
  key <- if(iterate) "iterated" else "system"
  system_iv(d,list(consump~profits+profits1+wagetot,invest~profits+profits1+capital1,
    wagepriv~totinc+totinc1+year),c("profits1","capital1","totinc1","year","taxnetx","wagegovt","govt"),
    c("profits","wagetot","totinc"),key,c(0,1,0,0,0,-1,0,0,0,0,0,0),c(2,6,10),iterate)
}

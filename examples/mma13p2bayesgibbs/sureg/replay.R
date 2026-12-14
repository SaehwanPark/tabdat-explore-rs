source(file.path(dirname(sub("^--file=", "", grep("^--file=",commandArgs(),value=TRUE)[1])), "reference.R"))
d <- readstata13::read.dta13("auto.dta",convert.factors=FALSE)
stopifnot(nrow(d)==74L)
sur_reference(d,list(price~foreign+mpg+displacement,weight~foreign+length),
  "auto",c(0,1,5,0,0,0,0),c(2,6))
d <- read.csv("observations.csv")
stopifnot(nrow(d)==1000L)
sur_reference(d,list(y1~x1,y2~x2),"paired",c(0,1,0,-1),c(2,4))

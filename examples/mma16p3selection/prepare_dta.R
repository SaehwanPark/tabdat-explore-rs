#!/usr/bin/env Rscript
# Developer reference. Emit full precision inputs for reference_selection.R
# and preserve original one-based row identities independently of DuckDB.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==3L,!file.exists(args[2]),!file.exists(args[3]))
panel <- foreign::read.dta(args[1],convert.factors=FALSE)
stopifnot(nrow(panel)==20190L,ncol(panel)==45L,sum(panel$year==2)==5575L,
  identical(which(panel$year==2 & is.na(panel$educdec)),10400L))
keep <- which(panel$year==2 & !is.na(panel$educdec))
order <- c("binexp","meddol","lnmeddol","logc","idp","lpi",
  "fmde","physlm","disea","hlthg","hlthf","hlthp",
  "linc","lfam","educdec","xage","female","child",
  "fchild","black")
d <- panel[keep,order]
stopifnot(nrow(d)==5574L,sum(is.na(d))==1293L,all(is.na(d$lnmeddol)==(d$binexp==0)))
x <- as.matrix(d)
x[] <- ifelse(is.na(x),".",sprintf("%.17g",x))
write.table(x,args[2],row.names=FALSE,col.names=FALSE,quote=FALSE)
writeLines(as.character(keep),args[3])

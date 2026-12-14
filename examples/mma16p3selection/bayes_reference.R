# Independent DTA input, year-two preparation, posterior and prediction checks.
args <- commandArgs(TRUE)
stopifnot(length(args)==2L)
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
source(file.path(dirname(script),"../../crates/tabdat-stats/tests/fixtures/bayesian_ridge/reference.R"))
out <- args[2]
dir.create(out,recursive=TRUE,showWarnings=FALSE)
d <- foreign::read.dta(args[1],convert.factors=FALSE)
id <- which(d$year==2 & !is.na(d$educdec))
vars <- c("logc","idp","lpi","fmde","physlm","disea","hlthg","hlthf","hlthp",
          "linc","lfam","educdec","xage","female","child","fchild","black")
x <- d[id,vars]
y <- d$lnmeddol[id]
stopifnot(length(id)==5574, !anyNA(x), sum(is.finite(y))==4281,
          all(is.finite(y)==(d$binexp[id]==1)),all(is.finite(y)==(d$meddol[id]>0)))
source_data <- data.frame(source_position=id,y=y,x)
for (tag in c("default","strict","decades")) {
  if (tag=="decades") x$xage <- x$xage/10
  fit <- ridge_reference(y,x,tol=if (tag=="default") .001 else 1e-10)
  stopifnot(fit$result["converged"]==1)
  write_ridge(fit,out,tag)
  source_data[[paste0(tag,"_xb")]] <- fit$fitted
  source_data[[paste0(tag,"_resid")]] <- y-fit$fitted
  print(c(tag,fit$result[c(1:9,10,22)]),digits=15)
}
exact <- function(x) ifelse(is.na(x),"",sprintf("%.17g",x))
write.csv(as.data.frame(lapply(source_data,exact)),file.path(out,"rows.csv"),
          row.names=FALSE,quote=FALSE)

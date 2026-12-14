# Re-read the original DTA. The method reference uses independent
# constrained optimization followed by a direct active-set solve.
args <- commandArgs(TRUE)
stopifnot(length(args)==2L)
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
source(file.path(dirname(script),"../../crates/tabdat-stats/tests/fixtures/regularized/reference.R"))
d <- foreign::read.dta(args[1],convert.factors=FALSE)
out <- args[2]
dir.create(out,recursive=TRUE,showWarnings=FALSE)
id <- which(d$year==2 & !is.na(d$educdec))
vars <- c("logc","idp","lpi","fmde","physlm","disea","hlthg","hlthf","hlthp",
          "linc","lfam","educdec","xage","female","child","fchild","black")
x <- d[id,vars]
y <- d$lnmeddol[id]
stopifnot(length(id)==5574,!anyNA(x),sum(is.finite(y))==4281,
          all(is.finite(y)==(d$meddol[id]>0)))
rows <- data.frame(source_position=id,y=y,x,age10=x$xage/10)
for (units in c("years","decades")) {
  if (units=="decades") {
    x$xage <- x$xage/10
    colnames(x)[13] <- "age10"
  }
  for (kind in c("lasso","ridge","elasticnet","postlasso")) {
    key <- paste(kind,units,sep="_")
    fit <- regularized_reference(y,x,kind,if (kind=="ridge") 85.62 else 0.02,
      if (kind=="elasticnet") 0.5 else NULL,robust=(kind=="postlasso"))
    write_stats(fit,file.path(out,paste0(key,".csv")))
    rows[[key]] <- fit$xb
    rows[[paste0(key,"_e")]] <- fit$residuals
    print(c(key,fit$values[c("selected","r_squared")]))
  }
}
exact <- function(x) ifelse(is.na(x),"",sprintf("%.17g",x))
write.csv(as.data.frame(lapply(rows,exact)),file.path(out,"rows.csv"),
          row.names=FALSE,quote=FALSE)

#!/usr/bin/env Rscript
# Development only. Reuse the four independent fit and prediction references.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2,!file.exists(args[2]))
here <- dirname(normalizePath(sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))))
dir.create(args[2])
out <- normalizePath(args[2])
run <- function(script,source,dest) {
  stopifnot(system2(file.path(R.home("bin"),"Rscript"),c("--vanilla",
    shQuote(file.path(here,script)),shQuote(source),shQuote(file.path(out,dest))))==0)
}
run("pooled_pivot_reference.R",args[1],"base")
fields <- c("lnhr","lnwg","kids","ageh","agesq","disab","id","year")
d <- read.table(args[1],col.names=fields)
stopifnot(nrow(d)==5320,length(unique(d$id))==532,all(table(d$id,d$year)==1L))
stats <- function(x) c(count=length(x),mean=mean(x),std_dev=sd(x),minimum=min(x),maximum=max(x))
save_stats <- function(data,name) {
  s <- t(vapply(data,stats,numeric(5)))
  write.csv(data.frame(variable=names(data),s),file.path(out,name),row.names=FALSE)
}
options(digits=17)
save_stats(d,"summary.csv")
# A storage probe for the historical independent fit. Freeze source order
# and round inputs once, leaving all computation and output in double.
as_single <- function(x) readBin(writeBin(as.double(x),raw(),size=4),"numeric",n=length(x),size=4)
single <- data.frame(lapply(d,as_single))
save_stats(single,"summary_binary32.csv")
path <- tempfile(fileext=".csv")
write.csv(data.frame(source_row=seq_len(nrow(d)),single),path,row.names=FALSE)
run("independent_gee_reference.R",path,"independent_binary32")
unlink(path)
cat("P4 summaries and independent binary32 QR probe complete\n")

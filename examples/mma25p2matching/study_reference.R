#!/usr/bin/env Rscript
# Rebuild peer groups from the raw rows, with and without a logit intercept.
args <- commandArgs(TRUE)
if (length(args)!=2) stop("usage: Rscript study_reference.R nswpsid.da1 new-reference-directory")
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))
source(file.path(dirname(script),"score_reference.R"))
source(file.path(dirname(script),"matching_reference.R"))
out <- args[2]
stopifnot(!file.exists(out),dir.create(out))
save_table <- function(x,file) write.csv(x,file.path(out,paste0(file,".csv")),row.names=FALSE,na="")
d <- score_design(args[1])
stopifnot(all(d$u74_source==d$u75),all(d$u75_source==d$u74))
d <- transform(d,u74hisp_source=u74_source*hisp,u74black_source=u74_source*black,
  re74_re75=re74*re75/1e8)
common <- c("age_s","age_s2","educ_s","educ_s2","marr","nodegree","black","hisp",
  "re74_s","re74_s2","re75_s","re75_s2")
models <- c("p_raw","p_corrected","p_raw_int","p_corrected_int")
for (name in models) {
  flags <- c("u74","u75","u74hisp")
  if (startsWith(name,"p_raw")) flags <- paste0(flags,"_source")
  fit <- fit_assignment(d,c(common,flags),intercept=endsWith(name,"_int"))
  d[[name]] <- fit$p
  for (part in c("fit","coefficients","covariance")) {
    save_table(fit[[part]],paste(name,part,sep="_"))
  }
}
save_table(d,"rows")

# Each plan entry owns a separate matrix and ordered unit report.
estimates <- list()
for (mode in c("first","all","drop")) {
  active <- if (mode=="first") models else "p_raw"
  for (name in active) {
    for (r in c(0,0.001,0.0001,0.00005,0.00001)) {
      if (mode=="drop" && r==0) next
      prefix <- sprintf("match%02d",length(estimates)+1)
      estimates[[prefix]] <- check_method(d,d[[name]],name,
        if (r==0) "nearest" else "radius",save_table,radius=if(r>0) r else NA_real_,
        common=FALSE,fallback=r>0 && mode!="drop",first=mode=="first",prefix=prefix)
    }
  }
}
save_table(do.call(rbind,estimates),"contrasts")

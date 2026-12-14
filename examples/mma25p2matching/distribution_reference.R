#!/usr/bin/env Rscript
# Fit from the original ASCII rows and reconstruct both support definitions.
args <- commandArgs(TRUE)
if (length(args)!=2) stop("usage: Rscript distribution_reference.R nswpsid.da1 new-directory")
script <- sub("^--file=", "", grep("^--file=",commandArgs(),value=TRUE))
source(file.path(dirname(script),"score_reference.R"))
d <- score_design(args[1])
stopifnot(all(d$u74_source==d$u75),all(d$u75_source==d$u74))
d <- transform(d, u74black_source=u74_source*black, u74hisp_source=u74_source*hisp,
  re74_re75=re74*re75/1e8)
specs <- list()
for (name in c("p02","p02extra","p99","p99cross")) {
  terms <- terms_by_model[[substr(name,1,3)]]
  if (name=="p02extra") terms <- c(terms,"re75_s2")
  if (name=="p99cross") terms <- c(terms,"re74_re75")
  specs[[name]] <- terms
  specs[[paste0(name,"raw")]] <- sub("^(u7.*)$","\\1_source",terms)
}
rows <- write_balance(d,args[2],specs,setNames(rep(5,length(specs)),names(specs)))
locations <- lapply(sort(names(specs)),function(name) {
  p <- rows[[name]]
  tr <- range(p[d$treat==1])
  co <- range(p[d$treat==0])
  selected <- p>=tr[1] & p<=tr[2]
  block <- cut(p,c(-Inf,0.1,0.2,0.4,0.6,0.8,Inf),right=FALSE,labels=FALSE)
  block[!selected] <- NA
  data.frame(model=sub("^p","dw",name),source_row=d$source_row,treat=d$treat,score=p,
    in_range=selected,in_both=selected & p>=co[1] & p<=co[2],printed_block=block)
})
write.csv(do.call(rbind,locations),file.path(args[2],"locations.csv"),row.names=FALSE,na="")

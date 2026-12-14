#!/usr/bin/env Rscript
# Compute all published-program variants, then alter the grid and its sample.
args <- commandArgs(TRUE)
if (length(args)!=2) stop("usage: Rscript printed_reference.R nswpsid.da1 new-reference-directory")
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))
source(file.path(dirname(script),"score_reference.R"))
source(file.path(dirname(script),"matching_reference.R"))
d <- matching_reference(score_design(args[1]),args[2])
for (variant in c("p99_full","p02_range","p99_range")) {
  out <- file.path(args[2],variant)
  stopifnot(dir.create(out))
  save_table <- function(x,file) write.csv(x,file.path(out,paste0(file,".csv")),row.names=FALSE,na="")
  name <- substr(variant,1,3)
  p <- d[[name]]
  keep <- rep(TRUE,length(p))
  if (endsWith(variant,"_range")) {
    bounds <- range(p[d$treat==1])
    keep <- p>=bounds[1] & p<=bounds[2]
  }
  people <- d[keep,c("source_row","treat","re78",name)]
  save_table(people,"rows")
  contrast <- check_method(people,p[keep],name,"strata",save_table,grid=5)
  save_table(contrast,"contrast")
}

# The log shows an additional decimal in the DW99 bootstrap table.
# Change outcome storage alone, with the same fitted scores and links.
nearest <- read.csv(file.path(args[2],"p99_nearest_units.csv"))
stopifnot(all(nearest$treated==d$treat))
w <- nearest$weight
t <- d$treat==1
y <- binary32(d$re78)
probe <- weighted.mean(y[t],w[t])-weighted.mean(y[!t],w[!t])
write.csv(data.frame(nearest=probe),file.path(args[2],"binary32.csv"),row.names=FALSE)

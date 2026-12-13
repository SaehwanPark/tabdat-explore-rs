#!/usr/bin/env Rscript
# Read the original NSW and CPS files independently from the CLI.
args <- commandArgs(TRUE)
if (length(args)!=3) stop("usage: Rscript cps_bootstrap_reference.R source-directory draws.txt reference")
file <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE)[1])
here <- dirname(normalizePath(file))
shared <- file.path(here,"..","mma25p2matching")
source(file.path(here,"source.R"))
source(file.path(shared,"score_reference.R"))
source(file.path(shared,"matching_reference.R"))
source(file.path(here,"cps_design.R"))
source(file.path(shared,"bootstrap_reference.R"))
d <- cps_design(args[1])$design
out <- args[3]
draws <- ordered_draws(d,args[2],out)
for (name in names(cps_models)) {
  reference_draws(name,d,cps_models[[name]],draws,out,5,4)
}

#!/usr/bin/env Rscript
# Read the original NSW and CPS files independently from the CLI.
args <- commandArgs(TRUE)
if (length(args)!=2) stop("usage: Rscript cps_reference.R source-directory reference")
file <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE)[1])
here <- dirname(normalizePath(file))
shared <- file.path(here,"..","mma25p2matching")
source(file.path(here,"source.R"))
source(file.path(shared,"score_reference.R"))
source(file.path(shared,"matching_reference.R"))
source(file.path(here,"cps_design.R"))
source(file.path(here,"iteration_probe.R"))
data <- cps_design(args[1])
out <- args[2]
d <- write_balance(data$design,out,cps_models,c(pdw02=5,pdw99=5,pbi02=5))
write_summaries(data$summary,out)

save <- function(x,file) write.csv(x,file.path(out,paste0(file,".csv")),row.names=FALSE,na="")
comparisons <- list()
for (name in names(cps_models)) {
  replay(d,cps_models[[name]],name,out)
  for (method in c("nearest","radius","kernel","strata")) {
    comparisons[[length(comparisons)+1]] <- check_method(d,d[[name]],name,method,save,
      radius=if(method=="radius") 0.0001 else NA_real_,grid=5)
  }
}
contrasts <- do.call(rbind,comparisons)
save(contrasts,"contrasts")
print(contrasts[,c("prefix","law","matched_treated","matched_controls","difference")])

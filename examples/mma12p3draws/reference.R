#!/usr/bin/env Rscript
# Independent Base R values for Figures 12.2 and 12.3.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2, file.exists(args[1]), !file.exists(args[2]))
dir.create(args[2])
options(digits=17)
d <- read.csv(args[1], check.names=FALSE)
stopifnot(identical(names(d),'uniform_value'), nrow(d)==1L,
  is.finite(d$uniform_value), d$uniform_value>0, d$uniform_value<1)
u <- d$uniform_value
q <- qexp(u)
summary <- data.frame(uniform_value=u, exponential_quantile=q,
  displayed_quantile=round(q,2), cdf_at_displayed_quantile=pexp(round(q,2)))
inverse <- data.frame(x=seq_len(100)/20)
inverse$cdf <- pexp(inverse$x)
envelope <- data.frame(x=seq_len(101)/10-.05)
envelope$target_density <- dnorm(envelope$x-4)
envelope$envelope <- 1.5*envelope$target_density+0.005
envelope$acceptance_ratio <- envelope$target_density/envelope$envelope
write_numeric <- function(data,path) {
  formatted <- as.data.frame(lapply(data,function(x) if(is.numeric(x)) sprintf('%.17g',x) else x))
  write.table(formatted,path,sep=',',quote=FALSE,row.names=FALSE,col.names=TRUE)
}
write_numeric(summary,file.path(args[2],'inverse_summary.csv'))
write_numeric(inverse,file.path(args[2],'inverse_grid.csv'))
write_numeric(envelope,file.path(args[2],'envelope_grid.csv'))

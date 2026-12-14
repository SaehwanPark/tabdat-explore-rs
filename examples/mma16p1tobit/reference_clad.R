#!/usr/bin/env Rscript
# Development-only independent CLAD check. First run reference_figure.R
# and the Python resampling oracle. No native values enter this script.
suppressPackageStartupMessages(library(quantreg))
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==3,!file.exists(args[3]))
ref <- args[3]
dir.create(ref)
d <- read.csv(args[1])
d <- d[order(d$lnwage,d$source_row),1:7]
stopifnot(nrow(d)==200,all(diff(d$lnwage)>0),sum(d$ycens==0)==70)
emit <- function(data,path) write.csv(data,file.path(ref,path),row.names=FALSE,quote=FALSE,na="")

# Check the initial ML benchmark on the same binary32 simulation.
# The original reference script reads six whitespace-separated columns.
script <- sub("^--file=","",commandArgs()[grepl("^--file=",commandArgs())])
raw <- tempfile()
values <- apply(d[-1],2,function(x) ifelse(is.na(x),".",sprintf("%.17g",x)))
write.table(values,raw,row.names=FALSE,col.names=FALSE,quote=FALSE)
result <- system2("Rscript",c("--vanilla",shQuote(file.path(dirname(script),"reference_tobit.R")),
                  shQuote(raw),shQuote(file.path(ref,"tobit_predictions.csv"))),
                  stdout=file.path(ref,"tobit.csv"))
unlink(raw)
stopifnot(result==0)
tr <- read.csv(file.path(ref,"tobit_predictions.csv"))
d$gaussian_index <- tr$latent
d$gaussian_mean <- tr$observed_mean

X <- cbind(1,d$lnwage)
Y <- d$ycens
indices <- read.csv(args[2])
stopifnot(identical(indices$replication,1:100))
samples <- lapply(indices$indices,function(s){
  a <- as.integer(strsplit(s,":",fixed=TRUE)[[1]])+1L
  stopifnot(length(a)==200,all(a>=1 & a<=200))
  a
})

local_fit <- function(selection,positive) {
  x <- X[selection,]
  y <- Y[selection]
  active <- seq_along(y)
  history <- list()
  repeat {
    stopifnot(length(active)>2,length(history)<50)
    b <- unname(rq.fit.br(x[active,],y[active],tau=0.5)$coefficients)
    z <- drop(x%*%b)
    # On these samples the separation between exact ties and all other
    # fitted values is large. Check it before comparing the rules.
    stopifnot(all(abs(z)<1e-9 | abs(z)>1e-6))
    keep <- if(positive) z>1e-9 else z >= -1e-9
    new <- active[keep[active]]
    history[[length(history)+1]] <- data.frame(observation_count=length(active),
      boundary_count=sum(abs(z[active])<1e-9),trimmed_count=length(active)-length(new),
      intercept=b[1],slope=b[2])
    if (identical(active,new)) break
    active <- new
  }
  loss <- sum(abs(y-pmax(0,z)))
  above <- sum(z>1e-9)
  removed <- sum(z[-active]>1e-9)
  pseudo <- 1-sum(abs(y[active]-z[active]))/sum(abs(y[active]-median(y[active])))
  list(values=c(intercept=b[1],slope=b[2],absolute_loss=loss,
    above_limit_count=above,final_observation_count=length(active),
    passes=length(history),removed_above_limit=removed),
    active=active-1L,history=do.call(rbind,history),index=z,pseudo=pseudo)
}

# Independently enumerate every two-observation line. This comparison
# evaluates a concrete competing objective, without a global guarantee.
pairs <- combn(seq_along(Y),2)
left <- pairs[1,]
right <- pairs[2,]
slope <- (Y[left]-Y[right])/(X[left,2]-X[right,2])
intercept <- Y[left]-slope*X[left,2]
loss <- vapply(seq_along(slope),function(i) sum(abs(Y-pmax(0,intercept[i]+slope[i]*X[,2]))),0.0)
i <- which.min(loss)
emit(data.frame(intercept=intercept[i],slope=slope[i],absolute_loss=loss[i],
                above_limit_count=sum(intercept[i]+slope[i]*X[,2]>1e-9),
                source_left=d$source_row[left[i]],source_right=d$source_row[right[i]]),"pair.csv")

for (key in c("keep","positive")) {
  strict <- key=="positive"
  fit <- local_fit(1:200,strict)
  draws <- t(vapply(samples,function(s) local_fit(s,strict)$values,fit$values))
  point <- as.data.frame(t(fit$values))
  point$final_pseudo_r_squared <- fit$pseudo
  stopifnot(fit$values["absolute_loss"]>loss[i],nrow(draws)==100)
  V <- cov(draws[,1:2])
  v <- c(.025,.975)
  summary <- lapply(1:2,function(j) {
    obs <- unname(fit$values[j])
    sample <- draws[,j]
    # Treat numerically identical LAD vertices as ties.
    stopifnot(all(abs(sample-obs)<1e-8 | abs(sample-obs)>1e-6))
    below <- sum(sample<obs-1e-8)
    ties <- sum(abs(sample-obs)<1e-8)
    z <- qnorm(below/length(sample))
    adjusted <- pnorm(2*z+qnorm(v))
    stopifnot(all(is.finite(c(z,adjusted))))
    data.frame(estimate=obs,bootstrap_mean=mean(sample),bias=mean(sample)-obs,
      standard_error=sd(sample),below_count=below,tie_count=ties,bias_correction=z,
      bound=c("lower","upper"),symmetric_interval=obs+qt(v,99)*sd(sample),
      percentile_interval=quantile(sample,v,type=2,names=FALSE),
      adjusted_probabilities=adjusted,bias_corrected_interval=quantile(sample,adjusted,type=2,names=FALSE))
  })
  emit(point,paste0(key,"_point.csv"))
  emit(fit$history,paste0(key,"_passes.csv"))
  emit(data.frame(index=fit$active),paste0(key,"_indices.csv"))
  emit(draws,paste0(key,"_draws.csv"))
  emit(do.call(rbind,summary),paste0(key,"_coefficients.csv"))
  emit(V,paste0(key,"_covariance.csv"))
  d[[paste0(key,"_index")]] <- fit$index
  d[[paste0(key,"_median")]] <- pmax(0,fit$index)
  cat(key,"final N",length(fit$active),"replicates with earlier removals above limit",
      sum(draws[,"removed_above_limit"]>0),"slope",fit$values[2],"SE",sqrt(V[2,2]),"\n")
}
emit(d,"predictions.csv")
cat(R.version.string,"quantreg",as.character(packageVersion("quantreg")),"\n")

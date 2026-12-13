#!/usr/bin/env Rscript
# Development-only paired QR refits on the original prepared designs.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2, !file.exists(args[2]))
here <- dirname(normalizePath(sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))))
out <- args[2]
dir.create(out)
options(digits=17)
reference <- file.path(out,"preparation")
stopifnot(system2(file.path(R.home("bin"),"Rscript"), c("--vanilla",
  shQuote(file.path(here,"manual_comparisons_reference.R")),shQuote(args[1]),
  shQuote(reference)))==0)
d <- read.csv(file.path(reference,"rows.csv"),check.names=FALSE)
single <- read.csv(file.path(reference,"rows_float32.csv"),check.names=FALSE)
stopifnot(nrow(d)==5320,nrow(single)==5320,identical(d$id,rep(1:532,each=10)))
members <- split(seq_len(nrow(d)),factor(d$id,levels=1:532))
file <- file.path(out,"indices.csv")
generator <- file.path(here,"../../crates/tabdat-stats/tests/fixtures/bootstrap/draws.py")
stopifnot(system2("python3",c(shQuote(generator),"--draws",10001,532,500,shQuote(file)))==0)
stream <- read.csv(file,colClasses="character")
ids <- lapply(stream$indices,function(s) as.integer(strsplit(s,":",fixed=TRUE)[[1]])+1L)
stopifnot(length(ids)==500,all(lengths(ids)==532),all(unlist(ids) %in% 1:532))
indices <- lapply(ids,function(v) unlist(members[v],use.names=FALSE))

draws <- list()
fields <- list()
for (name in c("bebootse","febootse","remlebootse","reglsbootse")) {
  between <- name=="bebootse"
  prefix <- switch(name,bebootse="ave",febootse="md",remlebootse="remled",reglsbootse="reglsd")
  take <- if (between) !duplicated(d$id) else rep(TRUE,nrow(d))
  frame <- function(data) {
    x <- data[[paste0(prefix,"lnwg")]][take]
    y <- data[[paste0(prefix,"lnhr")]][take]
    list(X=cbind(1,x),y=y)
  }
  fit <- function(f,index=seq_along(f$y)) {
    point <- lm.fit(f$X[index,,drop=FALSE], f$y[index])
    stopifnot(point$rank==2,all(is.finite(point$coefficients)))
    unname(point$coefficients)
  }
  f <- frame(d)
  original <- fit(f)
  historical <- fit(frame(single))
  rows <- if (between) ids[1:200] else indices
  beta <- t(vapply(rows,function(idx) fit(f,idx),numeric(2)))
  means <- colMeans(beta)
  V <- cov(beta)
  draws[[name]] <- data.frame(matrix_name=name,replicate=seq_along(rows),
                              observation_count=lengths(rows),slope=beta[,2],intercept=beta[,1])
  for (i in 1:2) {
    ci <- quantile(beta[,i],c(.025,.975),type=7,names=FALSE)
    fields[[length(fields)+1L]] <- data.frame(matrix_name=name,index=i-1,
      estimate=original[i],bootstrap_mean=means[i],bias=means[i]-original[i],
      standard_error=sqrt(V[i,i]),ci_lower=ci[1],ci_upper=ci[2],
      cov0=V[i,1],cov1=V[i,2],binary32=historical[i])
  }
}
all_draws <- do.call(rbind,draws)
stopifnot(nrow(all_draws)==1700,length(fields)==8)
write.csv(all_draws,file.path(out,"refits.csv"),row.names=FALSE)
write.csv(do.call(rbind,fields),file.path(out,"summary.csv"),row.names=FALSE)
cat("1,700 QR refits on fixed designs from 500 ordered samples of 532 people\n")

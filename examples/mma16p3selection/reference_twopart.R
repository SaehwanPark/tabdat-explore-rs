#!/usr/bin/env Rscript
# Starts with the independent Base R fits from reference_selection.R.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2L,!file.exists(args[2]))
dir.create(args[2])
d <- read.csv(args[1])
stopifnot(nrow(d)==5574,identical(d$source_row,seq_len(nrow(d))))
positive <- d$MED>0
stopifnot(all(positive==(d$DMED==1)),sum(positive)==4281,all(is.na(d$LNMED)==!positive))
single <- function(x) readBin(writeBin(as.double(x),raw(),size=4L),"double",length(x),size=4L)
residual <- d$LNMED-d$twopart_lnmed_xb
variance <- sum(residual[positive]^2)/(sum(positive)-18)
d$part_probability <- d$probit_probability
d$part_log_mean <- d$twopart_lnmed_xb
d$part_residual <- residual
d$xbprobit <- qnorm(d$probit_probability)
d$ols_variance <- variance
d$probsel2part <- single(d$probit_probability)
d$pLNMED <- single(d$twopart_lnmed_xb)
d$pMEDpos2part <- single(exp(d$pLNMED+variance/2))
d$pMEDall2part <- single(d$probsel2part*d$pMEDpos2part)
write.csv(d,file.path(args[2],"values.csv"),row.names=FALSE,na="")

matrix_checks <- function(x,tag){
  stopifnot(!anyNA(x))
  s <- t(vapply(x,function(a)c(mean(a),sd(a),min(a),max(a)),numeric(4)))
  colnames(s) <- c("mean","sd","min","max")
  write.csv(s,file.path(args[2],paste0(tag,"-summary.csv")))
  write.csv(cor(x),file.path(args[2],paste0(tag,"-cor.csv")))
  write.csv(cov(x),file.path(args[2],paste0(tag,"-cov.csv")))
}
matrix_checks(d[positive,c("LNMED","pLNMED","MED","pMEDpos2part")],"positive")
matrix_checks(d[c("MED","pMEDall2part","DMED","probsel2part")],"all")

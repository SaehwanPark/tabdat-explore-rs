#!/usr/bin/env Rscript
# school comes from the dictionary-driven Table 4.5 extraction.
# housing comes directly from the pinned DTA data block.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2)
source(args[1])
setwd(args[2])
school <- read.csv("ref/stages.csv")
housing <- read.csv("housing.csv")
stopifnot(nrow(school)==3010, nrow(housing)==50,
          all(with(school,grade76+exp76==age76-6)))
controls <- c("black","south76","smsa76",paste0("reg",2:9),"smsa66","momdad14","sinmom14",
              "nodaded","nomomed","daded","momed",paste0("famed",1:8))

compare <- function(name,W,Y,Z,group,rank) {
  ref <- stage_reference(W,Y,Z,group)
  stopifnot(ref$rank==rank)
  cols <- data.frame(endogenous=colnames(Y),ref$cols,root=ref$cd)
  write.csv(cols,paste0(name,".csv"),row.names=FALSE,na="")
}
W <- cbind(intercept=1,as.matrix(school[controls]))
Y <- as.matrix(school[c("grade76","exp76","expsq76")])
Z <- as.matrix(school[c("col4","age76","agesq76")])
ids <- school$source_position
compare("original",W,Y,Z,ids,2)
compare("reduced",cbind(W,Z[,2]),Y[,-2],Z[,-2],ids,2)

H <- cbind(intercept=1,pcturban=housing$pcturban)
D <- model.matrix(~factor(region),housing)[,-1]
compare("single",H,as.matrix(housing["hsngval"]),cbind(housing$faminc,D),housing$division,1)
compare("multiple",H,as.matrix(housing[c("hsngval","faminc")]),
        cbind(D,housing$popden),housing$division,2)

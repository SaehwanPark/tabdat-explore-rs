# Synthetic ties, split spells, staggered starts and repeated event rows.
source("../../../../../examples/heart-cox/reference.R")
set.seed(170064)
n <- 36
begin <- sample(0:4,n,replace=TRUE)
end <- begin+sample(2:9,n,replace=TRUE)
split <- begin+1
x <- rnorm(n)
d <- data.frame(start=c(begin,split),stop=c(split,end),
  event=c(as.integer(seq_len(n)%%6==1),as.integer(seq_len(n)%%3!=0)),
  id=rep(seq_len(n),2),x=rep(x,2),z=rnorm(2*n))
reference(d[sample(nrow(d)),],c("x","z"))

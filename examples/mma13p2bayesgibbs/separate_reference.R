args <- commandArgs(TRUE)
stopifnot(length(args)==2L)
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
source(file.path(dirname(script),"../../crates/tabdat-stats/tests/fixtures/bayes_mcmc/reference.R"))
d <- read.csv(args[1])
stopifnot(nrow(d)==1000L,identical(d$row,seq_len(1000L)))
v <- c(0,sqrt(10))
for (i in 1:2) {
  f <- reference(d[[paste0("y",i)]],d[[paste0("x",i)]],TRUE,v,v)
  print(f,digits=10)
  write.csv(f,file.path(args[2],paste0("response",i,".csv")),quote=FALSE)
}

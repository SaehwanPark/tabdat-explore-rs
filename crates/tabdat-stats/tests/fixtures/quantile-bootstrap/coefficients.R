# From the repository root
# Rscript --vanilla crates/tabdat-stats/tests/fixtures/quantile-bootstrap/coefficients.R
# Uses the pinned independent IID and whole-cluster draws, not TabDat estimates.
directory <- dirname(normalizePath(sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))))
read <- function(path) read.csv(file.path(directory,path))
iid <- read("inputs.csv")
cluster <- na.omit(read("../cluster-quantile-bootstrap/inputs.csv"))
indices <- subset(read("draws.csv"),case=="joint")
groups <- read("../cluster-quantile-bootstrap/cluster_draws.csv")
stopifnot(nrow(iid)==120,nrow(cluster)==100)
estimate <- function(frame) {
  q <- quantreg::rq(y~x+z,data=frame,tau=c(.25,.75),method="br")
  c(nrow(frame),as.vector(coef(q)))
}
fits <- do.call(rbind,lapply(1:8,function(i) {
  stopifnot(indices$replication[i]==i,groups$replicate[i]==i)
  id <- as.integer(strsplit(indices$indices[i],":")[[1]])+1L
  g <- as.integer(groups[i,-1])
  ix <- unlist(lapply(g,function(k) which(cluster$group==k)))
  rbind(c("iid",i,estimate(iid[id,])),c("cluster",i,estimate(cluster[ix,])))
}))
colnames(fits) <- c("sampling","replicate","N","q25_intercept","q25_x","q25_z",
                    "q75_intercept","q75_x","q75_z")
write.csv(fits,row.names=FALSE,quote=FALSE)

# Development-only companion checks. Keep the source indicator semantics.
read_arm_data <- function(path, expected) {
  d <- foreign::read.dta(path, convert.factors=FALSE)
  stopifnot(nrow(d)==expected,identical(names(d),
    c("treat","age","edu","black","hisp","married","nodegree","re74","re75","re78","u74","u75")),
    all(is.finite(as.matrix(d))),all(d$treat %in% c(0,1)),
    all(d$u74==(d$re74>0)),all(d$u75==(d$re75>0)),all(d$nodegree==(d$edu<12)))
  d
}

# The author sorted by treatment with unspecified order within arms.
# Compare duplicate-preserving multisets at the printed earnings precision.
check_ascii <- function(d,path) {
  values <- scan(path,quiet=TRUE)
  stopifnot(length(values)==nrow(d)*ncol(d))
  archive <- matrix(values,ncol=ncol(d),byrow=TRUE)
  printed <- as.matrix(d)
  printed[,8:10] <- signif(printed[,8:10],7)
  sorted <- function(x) unname(x[do.call(order,as.data.frame(x)),,drop=FALSE])
  stopifnot(identical(sorted(printed),sorted(archive)))
}

write_summaries <- function(d,out) {
  groups <- list(all=d,controls=d[d$treat==0,],treated=d[d$treat==1,])
  result <- lapply(groups,function(g) {
    s <- t(vapply(g,function(v) c(count=length(v),mean=mean(v),std_dev=sd(v),
      minimum=min(v),maximum=max(v)),numeric(5)))
    data.frame(variable=colnames(g),s)
  })
  write.csv(do.call(rbind,result),file.path(out,"summaries.csv"),row.names=FALSE)
}

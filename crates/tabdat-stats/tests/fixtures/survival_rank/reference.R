# Each possible allocation of d events to the current n distinct people
# has equal conditional probability. Enumerate the complete set for each
# failure time and use its population covariance.
x <- read.csv("input.csv", stringsAsFactors=FALSE)
levels <- sort(unique(x$group))
k <- length(levels)
membership <- diag(k)[match(x$group,levels),]
run <- function(method) {
  observed <- expected <- u <- numeric(k)
  v <- matrix(0,k,k)
  for (block in unique(x$block)) {
    w <- 1
    for (t in sort(unique(x$time[x$block==block & x$failed==1]))) {
      risk <- which(x$block==block & x$entry<t & t<=x$time)
      events <- which(x$block==block & x$time==t & x$failed==1)
      n <- length(risk)
      d <- length(events)
      w <- switch(method, logrank=1, wilcoxon=n, tware=sqrt(n), peto=w*(1-d/(n+1)))
      counts <- t(combn(seq_len(n),d,function(i) colSums(membership[risk[i],,drop=FALSE])))
      obs <- colSums(membership[events,,drop=FALSE])
      mu <- colMeans(counts)
      centered <- sweep(counts,2,mu)
      observed <- observed+obs
      expected <- expected+mu
      u <- u+w*(obs-mu)
      v <- v+w^2*crossprod(centered)/nrow(centered)
    }
  }
  # Drop the first score. All components sum to zero.
  chi <- drop(crossprod(u[-1],solve(v[-1,-1],u[-1])))
  data.frame(method,group=levels,observed,expected,score=u,v,chi,df=k-1,
             p=pchisq(chi,k-1,lower.tail=FALSE))
}
result <- do.call(rbind,lapply(c("logrank","wilcoxon","tware","peto"),run))
write.table(result,"reference.csv",row.names=FALSE,quote=FALSE,sep=",")

# Sensitivity of the PA matrix to the identities and weights of repeated firms.
# Development only. No probe changes the production draws or failure policy.
options(digits = 17)
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 5L, !file.exists(args[5]))
tokens <- scan(args[1],what=character(),quiet=TRUE)
stopifnot(length(tokens)==346L*25L)
raw <- matrix(tokens,ncol=25,byrow=TRUE)
stopifnot(nrow(raw)==346L, all(which(raw==".",arr.ind=TRUE)[,2]==2L))
v <- suppressWarnings(matrix(as.numeric(raw),ncol=25))
stopifnot(all(is.finite(v[,-2L])))
X <- v[,11:15]
Y <- v[,21:25]
draws <- read.csv(args[2])
stopifnot(nrow(draws)==346L*500L,
  identical(draws$replicate,rep(1:500,each=346L)),
  identical(draws$position,rep(1:346,500L)),
  all(draws$index0 %in% 0:345), all(draws$step>=draws$position))
selected <- split(draws$index0 + 1L,draws$replicate)
start <- unname(coef(glm(c(Y) ~ c(X),family=poisson())))

# One block per copy for the baseline. The two counterfactuals concatenate
# duplicate five-year panels by source firm. Frequency factors avoid expanding
# the block to a long vector, and m is its effective number of observations.
fit <- function(ids, mode, max_iter=100L) {
  if (mode=="distinct") {
    ix <- ids
    f <- rep(1,length(ids))
  } else {
    frequency <- tabulate(ids,nrow(v))
    ix <- which(frequency>0)
    f <- frequency[ix]
  }
  m <- 5*f
  x <- X[ix,,drop=FALSE]
  y <- Y[ix,,drop=FALSE]
  b <- start
  output <- function(status, beta=c(NA_real_,NA_real_)) {
    data.frame(status=status,groups=length(ix),max_size=max(m),iterations=iter,
               intercept=beta[1],slope=beta[2],rho=rho)
  }
  for (iter in seq_len(max_iter)) {
    eta <- b[1] + b[2]*x
    stopifnot(all(is.finite(eta)),max(abs(eta))<=40)
    mu <- exp(eta)
    root <- sqrt(mu)
    e <- (y-mu)/root
    s <- f*rowSums(e)
    q <- f*rowSums(e^2)
    # Same formula on balanced copies. Two different normalizers on unequal
    # groups. The legacy R gee convention gives equal weight to each group.
    if (mode=="merged_group") {
      rho <- sum((s*s-q)/(m*(m-1)))/sum(q/m)
    } else {
      rho <- sum(s*s-q)/(sum(q)/sum(m)*sum(m*(m-1)))
    }
    stopifnot(is.finite(rho))
    if (rho>=1 || rho<= -1/(max(m)-1)) return(output("invalid_correlation"))
    # The common factor 1/(1-rho) cancels in this expected-information step.
    r <- rho/(1+(m-1)*rho)
    j0 <- f*rowSums(root)
    j1 <- f*rowSums(root*x)
    b00 <- sum(f*rowSums(mu)-r*j0*j0)
    b01 <- sum(f*rowSums(mu*x)-r*j0*j1)
    b11 <- sum(f*rowSums(mu*x*x)-r*j1*j1)
    stopifnot(b00>0,b11-b01^2/b00>0)
    score <- c(sum(f*rowSums(y-mu)-r*j0*s),
               sum(f*rowSums((y-mu)*x)-r*j1*s))
    step <- solve(matrix(c(b00,b01,b01,b11),2),score)
    if (max(abs(step)/(1+abs(b)))<=1e-12) return(output("converged",b))
    b <- b+step
  }
  output("iteration_limit")
}

modes <- c("distinct","merged_group","merged_pair")
out <- do.call(rbind,lapply(modes,function(mode) {
  z <- do.call(rbind,lapply(selected,fit,mode=mode))
  data.frame(convention=mode,replicate=seq_along(selected),z,row.names=NULL)
}))
ok <- out$status=="converged"
stopifnot(nrow(out)==1500L, all(is.na(out$slope)==!ok),
          all(is.na(out$intercept)==!ok), all(out$rho[ok]<1))
# Cross-check every baseline fit with the independent refits and the first
# unequal-size, group-weighted fit with the separate R gee two-ID probe.
baseline <- read.csv(args[3])
probe <- read.csv(args[4])
keys <- c("intercept","slope","rho")
stopifnot(identical(baseline$replicate,1:500),
  identical(probe$convention,c("distinct_copies","merged_source_ids")),
  max(abs(out[out$convention=="distinct",keys]-baseline[,keys]))<1e-9,
  max(abs(out[c(1,501),keys]-probe[,keys]))<1e-9)
# Keep the 100-step results intact. For the iteration limits only, also check
# whether the same equation at the same tolerance converges with ten times
# as many updates. Never retry an invalid working correlation or draw anew.
extended <- out
for (i in which(out$status=="iteration_limit")) {
  solve_longer <- fit(selected[[out$replicate[i]]],out$convention[i],1000L)
  extended[i,names(solve_longer)] <- solve_longer
}
# Explicit long rows with no multiplicity weights. Rebuild the two Pearson
# normalizers and solve each distinct block size directly to check every
# converged counterfactual, including the unequal-size pair-weighted cases.
for (i in which(extended$status=="converged" & extended$convention!="distinct")) {
  row <- extended[i,]
  ids <- sort(selected[[row$replicate]])
  id <- rep(ids,each=5)
  m <- as.integer(table(id))
  x <- as.vector(t(X[ids,,drop=FALSE]))
  y <- as.vector(t(Y[ids,,drop=FALSE]))
  mu <- exp(row$intercept+row$slope*x)
  e <- (y-mu)/sqrt(mu)
  diag_sum <- drop(rowsum(e^2,id))
  off_sum <- drop(rowsum(e,id))^2-diag_sum
  pairs <- m*(m-1)
  rho <- if (row$convention=="merged_pair")
    sum(off_sum)/sum(pairs)/mean(e^2) else mean(off_sum/pairs)/mean(diag_sum/m)
  stopifnot(abs(rho-row$rho)<1e-12, max(m)==row$max_size, length(m)==row$groups)
  transformed <- numeric(length(id))
  size <- rep(m,m)
  for (len in unique(m)) {
    ix <- size==len
    correlation <- matrix(rho,len,len)
    diag(correlation) <- 1
    transformed[ix] <- solve(correlation,matrix(e[ix],nrow=len))
  }
  parts <- cbind(sqrt(mu),sqrt(mu)*x)*transformed
  stopifnot(max(abs(colSums(parts))/(1+colSums(abs(parts))))<1e-10)
}
print(table(out$convention,out$status))
for (mode in modes) {
  z <- out[out$convention==mode & ok,]
  # Diagnostic spread conditional on successful solves only. This is not a
  # replacement SE, particularly when convergence depends on the draw.
  cat(mode,nrow(z),"successful draws, conditional SD",
      sprintf("%.10f %.10f\n",sd(z$slope),sd(z$intercept)))
}
long <- extended[extended$convention=="merged_pair" & extended$status=="converged",]
cat("merged_pair up to 1000 steps",nrow(long),"successful draws, conditional SD",
    sprintf("%.10f %.10f\n",sd(long$slope),sd(long$intercept)))
print(extended[out$status=="iteration_limit",])
cols <- c("status","iterations","intercept","slope","rho")
out[paste0("extended_",cols)] <- extended[cols]
write.csv(out,args[5],row.names=FALSE,na="",quote=FALSE)

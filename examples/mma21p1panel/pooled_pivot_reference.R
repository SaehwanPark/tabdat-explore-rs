#!/usr/bin/env Rscript
# Independent dense estimating equations for a pooled unstructured moment model.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2L,!file.exists(args[2]))
here <- dirname(normalizePath(sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))))
out <- args[2]
dir.create(out)
options(digits=17)
for (method in c("independent","exchangeable","ar1","unstructured")) {
  script <- switch(method,independent="native_independent_gee",exchangeable="gaussian_pa",
                   ar1="ar1_gee",unstructured="unstructured_gee")
  stopifnot(system2(file.path(R.home("bin"),"Rscript"),c("--vanilla",
    shQuote(file.path(here,paste0(script,"_reference.R"))),shQuote(args[1]),
    shQuote(file.path(out,method)),if (method %in% c("exchangeable","ar1")) "--dense-only"))==0)
}
d <- read.table(args[1],col.names=c("lnhr","lnwg","kids","ageh","agesq","disab","id","year"))
d$source_row <- seq_len(nrow(d))
stopifnot(nrow(d)==5320L,all(is.finite(as.matrix(d))),all(table(d$id,d$year)==1),
          setequal(d$id,1:532),setequal(d$year,1979:1988))
float <- function(x) readBin(writeBin(x,raw(),size=4),"numeric",n=length(x),size=4)

# Recompute the conditional variances by solving full principal systems,
# independently of the native incremental elimination. Do not hard-code a year.
pivots <- function(C) {
  selected <- integer()
  for (i in seq_len(nrow(C))) {
    v <- diag(C)
    if (length(selected)>0L) {
      a <- C[,selected,drop=FALSE]
      v <- v-diag(a %*% solve(C[selected,selected,drop=FALSE],t(a)))
      v[selected] <- -Inf
    }
    if (max(v)<=1e-12) break
    selected <- c(selected,which.max(v))
  }
  stopifnot(length(selected)>=2L)
  sort(selected)
}

fit <- function(d,dest) {
  dir.create(dest)
  z <- d[order(d$id,d$year),]
  times <- sort(unique(z$year))
  G <- length(unique(z$id))
  T <- length(times)
  stopifnot(all(table(z$id,z$year)==1L))
  X <- cbind(1,z$lnwg)
  y <- z$lnhr
  # Keep all columns in the score calculation. Unselected rows of the
  # precision matrix are zero. Use cross-products instead of GLS whitening.
  x1 <- matrix(X[,1],T,G)
  x2 <- matrix(X[,2],T,G)
  Y <- matrix(y,T,G)
  moment <- function(beta) {
    E <- Y-beta[1]*x1-beta[2]*x2
    phi <- mean(E^2)
    C <- tcrossprod(E)/(G*phi)
    diag(C) <- 1
    J <- pivots(C)
    W <- matrix(0,T,T)
    W[J,J] <- solve(C[J,J])
    B <- solve(rbind(c(sum(W%*%x1),sum(W%*%x2)),c(sum(W%*%x2),sum(x2*(W%*%x2)))))
    S <- rbind(colSums(W%*%E),colSums(x2*(W%*%E)))
    list(C=C,J=J,W=W,S=S,B=B,phi=phi,step=drop(B%*%rowSums(S)))
  }
  beta <- unname(lm.fit(X,y)$coefficients)
  changes <- c()
  min_eigen <- c()
  for (i in 1:100) {
    r <- moment(beta)
    changes[i] <- max(abs(r$step)/(1+abs(beta)))
    min_eigen[i] <- min(eigen(r$C,symmetric=TRUE,only.values=TRUE)$values)
    beta <- beta+r$step
    if (changes[i]<=1e-6) break
  }
  f <- moment(beta)
  guard <- max(abs(f$step)/(1+abs(beta)))
  stopifnot(tail(changes,1)<=1e-6,guard<=1e-6,identical(f$J,r$J))
  working <- f$phi*f$B
  raw <- f$B %*% tcrossprod(f$S) %*% f$B
  stopifnot(all(is.finite(raw)),all(diag(raw)>0),all(diag(working)>0))
  save <- function(x,name) write.csv(x,file.path(dest,paste0(name,".csv")),row.names=FALSE)
  save(data.frame(intercept=beta[1],slope=beta[2],scale=f$phi,guard=guard),"fit")
  save(data.frame(time=times,score=as.integer(seq_len(T) %in% f$J),f$C),"periods")
  save(data.frame(change=changes,min_eigen=min_eigen),"updates")
  save(working,"working")
  save(raw,"sandwich")
  save(raw*G/(G-1),"adjusted")
  yhat <- drop(X%*%beta)
  result <- data.frame(source_row=z$source_row,mean=yhat,residual=y-yhat)
  save(result[order(result$source_row),],"predictions")
}
fit(d,file.path(out,"pooled"))
d$lnhr <- float(d$lnhr)
d$lnwg <- float(d$lnwg)
fit(d,file.path(out,"binary32"))
synthetic <- read.csv(file.path(here,"../../tests/fixtures/mma21_gaussian_pa/negative_inputs.csv"))
fit(synthetic,file.path(out,"synthetic"))
cat("Dense pooled-moment fits verified on the original, binary32 and interleaved synthetic panels\n")

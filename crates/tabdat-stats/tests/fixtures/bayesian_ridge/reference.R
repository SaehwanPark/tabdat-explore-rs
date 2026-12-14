# Independent base R evidence updates. Use Cholesky solves in the
# original predictor basis and the trace of the smoothing matrix.
ridge_reference <- function(y, x, intercept=TRUE, maxit=300L, tol=.001) {
  x <- as.matrix(x)
  keep <- is.finite(y) & rowSums(!is.finite(x))==0L
  data <- x
  x <- x[keep,,drop=FALSE]
  y <- y[keep]
  n <- length(y)
  p <- ncol(x)
  a <- 1/(mean((y-mean(y))^2)+.Machine$double.eps)
  l <- 1
  x0 <- if (intercept) colMeans(x) else rep(0,p)
  y0 <- if (intercept) mean(y) else 0
  u <- sweep(x,2,x0)
  v <- y-y0
  gram <- crossprod(u)
  score <- crossprod(u,v)
  previous <- NULL
  done <- FALSE
  for (i in seq_len(maxit)) {
    post <- chol2inv(chol(a*gram+diag(l,p)))
    b <- a*drop(post%*%score)
    df <- a*sum(gram*post)
    rss <- sum((v-u%*%b)^2)
    a <- (n-df+2e-6)/(rss+2e-6)
    l <- (df+2e-6)/(sum(b*b)+2e-6)
    if (!is.null(previous) && sum(abs(b-previous))<tol) {
      done <- TRUE
      break
    }
    previous <- b
  }
  post <- chol2inv(chol(a*gram+diag(l,p)))
  b <- a*drop(post%*%score)
  df <- a*sum(gram*post)
  offset <- y0-sum(b*x0)
  fitted <- drop(data%*%b)+offset
  residual <- y-fitted[keep]
  rss <- sum(residual^2)
  tss <- sum((y-mean(y))^2)
  r2 <- if (tss>0) 1-rss/tss else as.numeric(rss==0)
  sd <- sqrt(diag(post))
  z <- qnorm(.975)
  fields <- c(n=n, iterations=i, converged=as.numeric(done), alpha=a, lambda=l,
              effective_parameters=df, rss=rss, r_squared=r2, intercept=offset)
  result <- c(fields,unname(b),as.vector(t(post)),sd,b-z*sd,b+z*sd)
  names(result) <- c(names(fields),paste0("slope/",seq_len(p)),
    as.vector(outer(seq_len(p),seq_len(p),function(col,row) paste0("cov/",row,"/",col))),
    paste0("sd/",seq_len(p)),paste0("lower/",seq_len(p)),paste0("upper/",seq_len(p)))
  list(result=result, keep=keep, fitted=fitted, residual=residual)
}

write_ridge <- function(fit, folder, tag) {
  out <- data.frame(field=names(fit$result),value=sprintf("%.17g",fit$result))
  write.csv(out,file.path(folder,paste0(tag,"_ref.csv")),row.names=FALSE,quote=FALSE)
}

if (sys.nframe()==0L) {
  args <- commandArgs(TRUE)
  stopifnot(length(args)==1L,dir.exists(args[1]))
  script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
  d <- read.csv(file.path(dirname(script),"inputs.csv"))
  for (tag in c("default","no_intercept","one_step","strict","dependent","wide")) {
    cols <- c("x","z","w")
    if (tag=="dependent") cols <- c(cols,"twice","constant")
    if (tag=="wide") cols <- c("x","z","w","u","v","twice","constant")
    rows <- if (tag=="wide") 1:6 else seq_len(nrow(d))
    fit <- ridge_reference(d$y[rows],d[rows,cols],tag!="no_intercept",
      if (tag=="one_step") 1L else 300L,if (tag=="strict") 1e-10 else .001)
    write_ridge(fit,args[1],tag)
    print(c(tag,fit$result[1:5]))
  }
}

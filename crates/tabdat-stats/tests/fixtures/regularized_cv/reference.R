# Source regularized/reference.R first when calling cv_reference directly.
# order is 1-based and refers only to complete records.
cv_reference <- function(y,x,kind,k,order,ratios=NULL,constant=TRUE) {
  n <- length(y)
  stopifnot(all(is.finite(y)),all(is.finite(as.matrix(x))),identical(sort(as.integer(order)),seq_len(n)))
  blocks <- n%/%k + (seq_len(k) <= n%%k)
  folds <- split(order,rep(seq_len(k),blocks))
  alphas <- 10^(-4:3)
  grid <- expand.grid(alpha=alphas,ratio=if (is.null(ratios)) NA_real_ else ratios)
  estimate <- function(i,ids) {
    ratio <- if (is.null(ratios)) NULL else grid$ratio[i]
    response <- y
    response[ids] <- NA_real_
    regularized_reference(response,x,kind,grid$alpha[i],ratio,intercept=constant)
  }
  mse <- vapply(folds,function(ids) vapply(seq_len(nrow(grid)),function(i){
    fit <- estimate(i,ids)
    mean((y[ids]-fit$xb[ids])^2)
  },0.0),numeric(nrow(grid)))
  colnames(mse) <- paste0("fold",seq_len(k))
  scores <- rowMeans(mse)
  best <- which.min(scores)
  list(grid=cbind(grid,mse,mean=scores,chosen=as.integer(seq_along(scores)==best)),
       refit=estimate(best,integer()),best=best)
}

write_grid <- function(result,path){
  cells <- lapply(result$grid,function(col) sprintf("%.17g",col))
  write.csv(as.data.frame(cells),path,row.names=FALSE,quote=FALSE)
}

if (sys.nframe()==0){
  args <- commandArgs(TRUE)
  stopifnot(length(args)==1L)
  root <- args[1]
  source(file.path(root,"../regularized/reference.R"))
  d <- read.csv(file.path(root,"../bayesian_ridge/inputs.csv"))
  # numpy.random.default_rng(42).permutation(16)+1, NumPy 2.4.4
  order <- c(7,16,12,11,10,4,1,8,13,6,3,5,15,2,14,9)
  check <- function(name,kind,ratios=NULL,constant=TRUE){
    cv <- cv_reference(d$y,d[,c("x","z","w")],kind,5,order,ratios,constant)
    write_grid(cv,file.path(root,paste0(name,".csv")))
    write_stats(cv$refit,file.path(root,paste0(name,"_fit.csv")))
    print(cv$grid[cv$best,])
  }
  check("lasso","lasso")
  check("ridge","ridge")
  check("elastic","elasticnet",c(0,0.5,1))
  check("origin","elasticnet",c(0.9,0,0.2),FALSE)
}

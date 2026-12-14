# Independent reference for fixed penalties in unscaled input units.
# Find a support by bounded optimization of the smooth split problem.
# Re-solve that support without a numerical threshold on the gradients.
regularized_reference <- function(y,x,kind,alpha,ratio=NULL,intercept=TRUE,robust=FALSE) {
  x <- as.matrix(x)
  ok <- is.finite(y) & apply(is.finite(x),1,all)
  X <- x[ok,,drop=FALSE]
  Y <- y[ok]
  n <- length(Y)
  p <- ncol(x)
  cx <- if (intercept) colMeans(X) else rep(0,p)
  cy <- if (intercept) mean(Y) else 0
  Z <- sweep(X,2,cx)
  if (is.null(ratio)) ratio <- if (kind=="ridge") 0 else 1
  a <- alpha*ratio
  b <- if (kind=="ridge") alpha/n else alpha*(1-ratio)
  G <- crossprod(Z)/n + diag(b,p)
  xy <- drop(crossprod(Z,Y-cy))/n
  if (a==0) {
    beta <- solve(G,xy)
  } else {
    # beta = (positive - negative) / column_scale. This constrained
    # quadratic has no nonsmooth term and no coordinate descent.
    s <- sqrt(diag(G))
    s[s==0] <- 1
    u <- seq_len(p)
    slopes <- function(z) (z[u]-z[u+p])/s
    objective <- function(z) {
      beta <- slopes(z)
      drop(crossprod(beta, G%*%beta/2 - xy)) + a*sum((z[u]+z[u+p])/s)
    }
    grad <- function(z) {
      g <- drop(G%*%slopes(z))-xy
      c((g+a)/s,(-g+a)/s)
    }
    opt <- optim(rep(0,2*p),objective,grad,method="L-BFGS-B",lower=0,
                 control=list(factr=1,pgtol=1e-12,maxit=10000))
    trial <- slopes(opt$par)
    active <- which(abs(trial)>1e-8)
    beta <- rep(0,p)
    if (length(active)>0) {
      beta[active] <- solve(G[active,active,drop=FALSE],xy[active]-a*sign(trial[active]))
      stopifnot(all(sign(beta[active])==sign(trial[active])))
    }
  }
  g <- drop(G%*%beta)-xy
  violation <- ifelse(beta==0,pmax(0,abs(g)-a),abs(g+a*sign(beta)))
  stopifnot(max(violation)<1e-10)
  b0 <- cy-sum(cx*beta)
  e <- Y-b0-drop(X%*%beta)
  rss <- sum(e^2)
  objective <- rss/(2*n)+a*sum(abs(beta))+b*sum(beta^2)/2
  selected <- which(abs(beta)>1e-12)
  result <- c(n=n,alpha=alpha,l1=a,l2=b,objective=objective,selected=length(selected),
              screen_intercept=b0,unname(beta))
  names(result)[7+seq_len(p)] <- paste0("screen_",colnames(x))
  tss <- sum((Y-mean(Y))^2)
  if (kind=="postlasso") {
    D <- x[,selected,drop=FALSE]
    if (intercept) D <- cbind(intercept=1,D)
    R <- D[ok,,drop=FALSE]
    fit <- lm.fit(R,Y)
    df <- fit$df.residual
    stopifnot(fit$rank==ncol(D),df>0)
    bread <- solve(crossprod(R))
    rss <- sum(fit$residuals^2)
    V <- if (robust) n/df * bread %*% crossprod(R*fit$residuals) %*% bread else rss/df*bread
    se <- sqrt(diag(V))
    coef <- unname(fit$coefficients)
    z <- coef/se
    pred <- drop(D%*%coef)
    if (!intercept) tss <- sum(Y^2)
    result <- c(result,df=df,root_mse=sqrt(rss/df),adjusted=1-rss/df/(tss/(n-intercept)))
    fields <- list(coef=coef,se=se,t=z,p=2*pt(-abs(z),df))
    for (field in names(fields)) {
      result <- c(result,setNames(fields[[field]],paste0(field,"_",colnames(D))))
    }
    result <- c(result,setNames(as.vector(t(V)),paste0("V",seq_along(V))))
  } else {
    pred <- b0 + drop(x%*%beta)
  }
  result <- c(result,rss=rss,r_squared=1-rss/tss)
  list(values=result,xb=pred,residuals=y-pred,selected=colnames(X)[selected])
}

write_stats <- function(fit,path) {
  write.csv(data.frame(field=names(fit$values),value=sprintf("%.17g",fit$values)),
            path,row.names=FALSE,quote=FALSE)
}

if (sys.nframe()==0) {
  args <- commandArgs(TRUE)
  stopifnot(length(args)==1L)
  root <- args[1]
  dat <- read.csv(file.path(root,"../bayesian_ridge/inputs.csv"))
  check <- function(name,...) {
    fit <- regularized_reference(dat$y,dat[,c("x","z","w")],...)
    write_stats(fit,file.path(root,paste0(name,".csv")))
    print(c(name,fit$selected))
  }
  check("lasso","lasso",0.55)
  check("ridge","ridge",2.5)
  check("elastic","elasticnet",0.35,0.6)
  check("origin","elasticnet",0.35,0.6,intercept=FALSE)
  check("refit","postlasso",0.55)
  check("hc1","postlasso",0.55,robust=TRUE)
  check("bare","postlasso",0.55,intercept=FALSE,robust=TRUE)
  check("empty","postlasso",1000)
}

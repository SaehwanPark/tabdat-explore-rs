# Independent dense three-stage least squares reference.
# Input formulas use the structural design in coefficient order.
system_iv <- function(d, equations, instruments, endogenous, key, contrast, test, iterate=FALSE) {
  names <- unique(c(unlist(lapply(equations,all.vars)), instruments))
  take <- complete.cases(d[names])
  sample <- d[take,,drop=FALSE]
  n <- nrow(sample)
  m <- length(equations)
  Q <- model.matrix(reformulate(instruments),sample)
  stopifnot(qr(Q)$rank==ncol(Q), n>ncol(Q))
  P <- tcrossprod(qr.Q(qr(Q)))
  X <- lapply(equations,model.matrix,data=sample)
  starts <- c(0,cumsum(vapply(X,ncol,integer(1))))
  p <- tail(starts,1)
  xx <- matrix(0,n*m,p)
  y <- numeric(n*m)
  stages <- data.frame()
  for (j in seq_len(m)) {
    row <- seq_len(n)+(j-1)*n
    ix <- seq_len(ncol(X[[j]]))+starts[j]
    y[row] <- sample[[all.vars(equations[[j]])[1]]]
    xx[row,ix] <- X[[j]]
    A <- X[[j]]
    endo <- which(colnames(A) %in% endogenous)
    if(!length(endo)) next
    B <- A[,-endo,drop=FALSE]
    excluded <- setdiff(instruments,colnames(B))
    for (i in endo) {
      restricted <- sum(lm.fit(B,A[,i])$residuals^2)
      full <- sum(lm.fit(Q,A[,i])$residuals^2)
      df1 <- length(excluded)
      df2 <- n-ncol(Q)
      f <- (restricted-full)*df2/(full*df1)
      ratio <- solve(crossprod(A))[i,i]/solve(crossprod(P%*%A))[i,i]
      stages <- rbind(stages,data.frame(eq=j,term=colnames(A)[i],df1,df2,partial=1-full/restricted,
        shea=ratio,f,p=pf(f,df1,df2,lower.tail=FALSE)))
    }
  }
  # Independently form the entire block projection and precision matrices.
  zz <- kronecker(diag(m),P)%*%xx
  b2 <- qr.solve(zz,y)
  sigma <- function(b) crossprod(matrix(y-xx%*%b,n,m))/n
  initial <- sigma(b2)
  S <- initial
  gls <- function(S) {
    A <- kronecker(chol(solve(S)),diag(n))
    scaled <- A%*%zz
    b <- qr.solve(scaled,A%*%y)
    s <- sqrt(colSums(scaled^2))
    V <- solve(crossprod(sweep(scaled,2,s,"/")))/outer(s,s)
    list(b=as.vector(b),v=V)
  }
  fit <- gls(S)
  if(iterate) {
    for (iter in 1:200) {
      S <- sigma(fit$b)
      next_fit <- gls(S)
      step <- max(abs(next_fit$b-fit$b)/(1+abs(fit$b)))
      if(step<1e-12) break
      fit <- next_fit
    }
    stopifnot(iter<200)
    fit$v <- next_fit$v
    cat(key,"updates",iter,"relative step",step,"\n")
  }
  b <- fit$b
  V <- fit$v
  se <- sqrt(diag(V))
  z <- b/se
  half <- qnorm(.975)*se
  coef <- data.frame(b,se,z,p=2*pnorm(-abs(z)),lo=b-half,hi=b+half,initial=b2,unname(V))
  out <- function(name,data) {
    v <- as.data.frame(data)
    for (j in seq_along(v)) if(is.numeric(v[[j]])) {
      v[[j]] <- ifelse(is.na(v[[j]]),"",sprintf("%.17g",v[[j]]))
    }
    write.table(v,paste0(key,"_",name,".csv"),sep=",",row.names=FALSE,quote=FALSE)
  }
  eq <- data.frame()
  scores <- data.frame(row=seq_len(nrow(d)),retained=as.integer(take))
  for (j in seq_len(m)) {
    ix <- seq_len(ncol(X[[j]]))+starts[j]
    slopes <- ix[-1]
    x <- model.matrix(delete.response(terms(equations[[j]])),model.frame(
      delete.response(terms(equations[[j]])),data=d,na.action=na.pass))
    eta <- drop(x%*%b[ix])
    std <- sqrt(rowSums((x%*%V[ix,ix])*x))
    target <- d[[all.vars(equations[[j]])[1]]]
    residual <- target-eta
    rss <- sum(residual[take]^2)
    stat <- drop(crossprod(b[slopes],solve(V[slopes,slopes,drop=FALSE],b[slopes])))
    eq <- rbind(eq,data.frame(rmse=sqrt(rss/n),r2=1-rss/(var(target[take])*(n-1)),chi2=stat,
      df=length(slopes),p=pchisq(stat,length(slopes),lower.tail=FALSE)))
    scores[[paste0("fit",j)]] <- eta
    scores[[paste0("se",j)]] <- std
    scores[[paste0("fit",j,"_lower")]] <- eta-qnorm(.975)*std
    scores[[paste0("fit",j,"_upper")]] <- eta+qnorm(.975)*std
    scores[[paste0("res",j)]] <- residual
  }
  lc <- sum(contrast*b)
  lcse <- sqrt(drop(crossprod(contrast,V%*%contrast)))
  joint <- drop(crossprod(b[test],solve(V[test,test,drop=FALSE],b[test])))
  tests <- data.frame(n=n,lc,lcse,lp=2*pnorm(-abs(lc/lcse)),joint,
    jp=pchisq(joint,length(test),lower.tail=FALSE))
  out("coefficients",coef)
  out("equations",eq)
  out("stages",stages)
  out("initial",initial)
  out("sigma",S)
  out("predictions",scores)
  out("tests",tests)
  cat(key,"\n")
  print(tests,digits=10)
  print(coef[,1:2],digits=9)
  print(eq,digits=9)
  print(stages,digits=6)
}

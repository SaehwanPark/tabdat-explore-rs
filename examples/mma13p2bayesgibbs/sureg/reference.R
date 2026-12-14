# Independent block GLS reference for systems of equations.
# The example uses a dense inverse only for these small verification samples.
sur_reference <- function(d, formulas, key, contrast, tests, iterated=FALSE) {
  complete <- complete.cases(d[unique(unlist(lapply(formulas, all.vars)))])
  source <- d[complete,,drop=FALSE]
  fits <- lapply(formulas, lm, data=source)
  E <- sapply(fits, residuals)
  n <- nrow(E)
  m <- ncol(E)
  S <- crossprod(E)/n
  initial <- S
  corr <- cov2cor(S)
  lmstat <- n * sum(corr[lower.tri(corr)]^2)
  df <- m*(m-1)/2
  Y <- unlist(lapply(fits, function(model) model.response(model.frame(model))),use.names=FALSE)
  sizes <- sapply(fits,function(fit) length(coef(fit)))
  offsets <- c(0,cumsum(sizes))
  indices <- lapply(seq_len(m), function(j) (1+offsets[j]):offsets[j+1])
  X <- matrix(0,n*m,sum(sizes))
  for (j in seq_len(m)) X[seq_len(n)+(j-1)*n,indices[[j]]] <- model.matrix(fits[[j]])
  score <- function(z) as.vector(z)
  if (iterated) {
    # Independent equation-block information and score equations.
    # Scaling the columns makes the joint solve insensitive to units.
    scale <- sqrt(colSums(X*X))
    Z <- sweep(X,2,scale,"/")
    b <- unname(unlist(lapply(fits,coef))) * scale
    profile <- function(sigma) {
      -n/2*(m*(log(2*pi)+1) + as.numeric(determinant(sigma,logarithm=TRUE)$modulus))
    }
    start_ll <- profile(S)
    block <- function(A,precision) {
      as.vector(matrix(A,nrow=n)%*%precision)
    }
    for(i in 1:150) {
      precision <- solve(S)
      information <- crossprod(Z,apply(Z,2,block,precision=precision))
      residual <- matrix(Y-Z%*%b,nrow=n)
      gradient <- crossprod(Z,block(residual,precision))
      step <- as.vector(solve(information,gradient))
      if(max(abs(step)/(1+abs(b)))<1e-13) break
      b <- b+step
      S <- crossprod(matrix(Y-Z%*%b,nrow=n))/n
    }
    ll <- profile(S)
    stopifnot(i<150, ll>=start_ll-1e-9, max(abs(step)/(1+abs(b)))<1e-13)
    V <- solve(information)/outer(scale,scale)
    b <- b/scale
    cat(key,"profile log likelihood",sprintf("%.12g",ll),"steps",i,"max step",max(abs(step)),"\n")
  } else {
    W <- kronecker(solve(S),diag(n))
    V <- solve(crossprod(X,W%*%X))
    # Solve the full stacked system under the upper Cholesky factor of
    # precision. Do not multiply an explicit inverse by the score for beta.
    U <- kronecker(chol(solve(S)),diag(n))
    b <- score(qr.solve(U%*%X,U%*%Y))
    err <- max(abs(crossprod(X,W%*%(Y-X%*%b))))
    stopifnot(err < 1e-12 * max(abs(crossprod(X,W%*%Y))))
  }
  se <- sqrt(diag(V))
  z <- b/se
  lower <- b-qnorm(.975)*se
  upper <- b+qnorm(.975)*se
  table <- data.frame(value=b,se,z,p=2*pnorm(-abs(z)),lower,upper,unname(V))
  residual <- matrix(Y-X%*%b,nrow=n)
  diagnostic <- data.frame()
  predictions <- data.frame(row=seq_len(nrow(d)))
  for (j in seq_len(m)) {
    ix <- indices[[j]]
    slopes <- ix[-1]
    sse <- sum(residual[,j]^2)
    tss <- var(matrix(Y,nrow=n)[,j])*(n-1)
    wald <- drop(crossprod(b[slopes],solve(V[slopes,slopes,drop=FALSE],b[slopes])))
    diagnostic <- rbind(diagnostic,data.frame(rmse=sqrt(sse/n),r2=1-sse/tss,chi2=wald,
      df=length(slopes),p=pchisq(wald,length(slopes),lower.tail=FALSE)))
    Xnew <- model.matrix(delete.response(terms(fits[[j]])),model.frame(
      delete.response(terms(fits[[j]])),data=d,na.action=na.pass))
    eta <- score(Xnew%*%b[ix])
    std <- sqrt(rowSums((Xnew%*%V[ix,ix])*Xnew))
    y <- d[[all.vars(formulas[[j]])[1]]]
    predictions[[paste0("fit",j)]] <- eta
    predictions[[paste0("se",j)]] <- std
    predictions[[paste0("fit",j,"_lower")]] <- eta-qnorm(.975)*std
    predictions[[paste0("fit",j,"_upper")]] <- eta+qnorm(.975)*std
    predictions[[paste0("res",j)]] <- y-eta
  }
  lc <- sum(contrast*b)
  lcse <- sqrt(drop(crossprod(contrast,V%*%contrast)))
  joint <- drop(crossprod(b[tests],solve(V[tests,tests,drop=FALSE],b[tests])))
  inference <- data.frame(n=n,lm=lmstat,df=df,lmp=pchisq(lmstat,df,lower.tail=FALSE),
    lc,lcse,lp=2*pnorm(-abs(lc/lcse)),joint,jp=pchisq(joint,length(tests),lower.tail=FALSE))
  out <- function(name, data) {
    v <- as.data.frame(data)
    for (j in seq_along(v)) v[[j]] <- ifelse(is.na(v[[j]]),"",sprintf("%.17g",v[[j]]))
    write.table(v,paste0(key,"_",name,".csv"),sep=",",row.names=FALSE,quote=FALSE)
  }
  out("coef",table)
  out("equations",diagnostic)
  if (iterated) {
    out("final_sigma",S)
    out("final_correlation",cov2cor(S))
    out("profile",data.frame(start_ll,ll))
  }
  out("sigma",initial)
  out("correlation",corr)
  out("tests",inference)
  out("predictions",predictions)
  print(inference,digits=9)
}

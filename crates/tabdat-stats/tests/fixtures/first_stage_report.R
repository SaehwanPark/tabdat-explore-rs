# R reference for postestimation and synthetic tests in iv_two_stage_least_squares.rs.
stage_reference <- function(W,Y,Z,cluster,intercept=TRUE) {
  n <- nrow(Y)
  A <- cbind(W,Z)
  k <- ncol(A)
  q <- ncol(Z)
  qrA <- qr(A)
  stopifnot(qrA$rank==k, all(qrA$pivot==seq_len(k)))
  B <- backsolve(qr.R(qrA),t(qr.Q(qrA)))
  f <- lm.fit(A,Y)
  U <- matrix(f$residuals,n)
  Fitted <- Y - U
  df <- n-k
  residual <- function(x,M) if(is.null(M) || ncol(M)==0) x else lm.fit(M,x)$residuals
  V <- matrix(residual(Y,W),n)
  H <- V-U
  roots <- svd(U,nu=0,nv=0)$d
  rank <- sum(roots > max(dim(U))*.Machine$double.eps*max(roots))
  mineig <- if (rank < ncol(Y)) NA_real_ else
    min(Re(eigen(solve(crossprod(U),crossprod(H)))$values))*df/q
  adj <- function(x) 1-(1-x)*(n-1)/(df+as.integer(intercept))
  out <- do.call(rbind,lapply(seq_len(ncol(Y)),function(j){
    y <- Y[,j]
    D <- residual(y,cbind(W,Y[,-j,drop=FALSE]))
    Dhat <- residual(Fitted[,j],cbind(W,Fitted[,-j,drop=FALSE]))
    shea <- sum(D*Dhat)^2/(sum(D^2)*sum(Dhat^2))
    rss <- sum(U[,j]^2)
    partial <- 1-rss/sum(V[,j]^2)
    classical <- df*partial/q/(1-partial)
    R2 <- 1-rss/sum((if(intercept) y-mean(y) else y)^2)
    adjR2 <- 1-(1-R2)*(n-as.integer(intercept))/df
    b <- tail(B%*%y,q)
    scores <- U[,j]*t(tail(B,q))
    wald <- function(scores,corr) drop(t(b)%*%solve(crossprod(scores)*corr,b))/q
    hc <- wald(scores,n/df)
    G <- length(unique(cluster))
    cr <- wald(rowsum(scores,cluster),G/(G-1)*(n-1)/df)
    c(R2=R2,adjR2=adjR2,partial=partial,shea=shea,adjShea=adj(shea),classical=classical,
      p=pf(classical,q,df,lower.tail=FALSE),hc=hc,hp=pf(hc,q,df,lower.tail=FALSE),
      cr=cr,cp=pf(cr,q,G-1,lower.tail=FALSE))
  }))
  list(cd=mineig,rank=rank,cols=out)
}

if (sys.nframe()==0L) {
  options(digits=16,width=164)
  i <- 1:60
  w <- sin(i/7)+i/90
  z1 <- cos(i/5)+i/70
  z2 <- sin(i/11)-cos(i/13)+i/200
  x1 <- .3+.4*w+.9*z1+.2*z2+sin(i/3)+cos(i/9)
  x2 <- -.2+.2*w-.3*z1+1.1*z2+cos(i/4)-sin(i/6)
  z3 <- sin(i/2.6)+cos(i/1.8)
  g <- (i-1)%/%5
  print(stage_reference(cbind(1,w),cbind(x1,x2),cbind(z1,z2,z3),g))
  print(stage_reference(NULL,cbind(x1,x2),cbind(z1,z2),g,FALSE))
  print(stage_reference(cbind(1,w),cbind(x1,x2),cbind(z1,z2),g))
}

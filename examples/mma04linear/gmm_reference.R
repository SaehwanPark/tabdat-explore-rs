# Independent base R reference. Work in the directory containing the two
# original source files. The GMM fit uses a Cholesky whitening and QR.
options(digits = 17)
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2, dir.create("gmm-reference"))

audit <- function(key, data, y, X, Z, M, rhs, group = NULL, contrast = M[1,], offset = -rhs[1]) {
  stopifnot(all(is.finite(c(y,X,Z))), ncol(Z) == ncol(X)+1)
  Xhat <- lm.fit(Z, X)$fitted.values
  b0 <- lm.fit(Xhat, y)$coefficients
  u0 <- drop(y-X%*%b0)
  units <- function(S) if (is.null(group)) S else rowsum(S,group)
  # This residualized instrument space has rank one for each example.
  U <- svd(lm.fit(Xhat, Z)$residuals)
  stopifnot(U$d[2] < 1e-10*U$d[1])
  r <- units(U$u[,1,drop=FALSE]*u0)
  score <- sum(r)^2 / sum(r^2)
  L <- t(chol(crossprod(units(Z*u0))))
  whiten <- function(m) forwardsolve(L,m)
  A <- whiten(crossprod(Z,X))
  fit <- lm.fit(A, drop(whiten(crossprod(Z,y))))
  beta <- fit$coefficients
  xb <- drop(X%*%beta)
  residual <- y-xb
  J <- sum(fit$residuals^2)
  stopifnot(abs(J-score)<1e-10)
  B <- qr.coef(fit$qr,diag(nrow(A)))
  influence <- B %*% whiten(t(units(Z*residual)))
  V <- tcrossprod(influence)
  slope <- sqrt(diag(V))
  stat <- beta/slope
  z <- qnorm(.975)
  se <- sqrt(rowSums((X%*%influence)^2))
  d <- drop(M%*%beta)-rhs
  S <- M%*%V%*%t(M)
  wald <- drop(crossprod(d,solve(S,d)))
  delta <- sum(contrast*beta)+offset
  err <- sqrt(drop(contrast%*%V%*%contrast))
  save <- function(name,x) write.csv(x,file.path("gmm-reference",paste0(key,"-",name,".csv")),row.names=FALSE)
  save("fit",data.frame(name=colnames(X),pilot=b0,value=beta,standard_error=slope,statistic=stat,
    p_value=2*pnorm(-abs(stat)),confidence_lower=beta-z*slope,confidence_upper=beta+z*slope))
  save("vcov",V)
  save("tests",data.frame(score,J,p=pchisq(J,1,lower.tail=FALSE),
    estimate=delta,standard_error=err,statistic=delta/err,p_value=2*pnorm(-abs(delta/err)),
    ci_lower=delta-z*err,ci_upper=delta+z*err,wald,p_wald=pchisq(wald,2,lower.tail=FALSE)))
  save("data",data.frame(data,gmm_fit=xb,gmm_fit_lower=xb-qnorm(.95)*se,
    gmm_fit_upper=xb+qnorm(.95)*se,gmm_se=se,gmm_residual=residual))
  print(c(N=length(y),pilot=tail(b0,1),final=tail(beta,1),J=J,score=score))
}

iv <- read.table(args[1],col.names=c("y","x","z","u","v"))
stopifnot(nrow(iv)==10000L)
with(iv, audit("iv",data.frame(id=seq_along(y),iv,zcube=z^3),y,
  cbind(intercept=1,x),cbind(1,z,z^3),diag(2),c(0,.5),contrast=c(1,2),offset=-1))

cig <- read.csv(args[2])
stopifnot(setequal(cig$year,c(1985,1995)),nrow(cig)==96L,length(unique(cig$state))==48L,all(table(cig$state,cig$year)==1L))
for (panel in c(FALSE,TRUE)) {
  df <- if (panel) cig else subset(cig,year==1995)
  df <- df[order(df$state,df$year),]
  design <- with(df,data.frame(state,year,later=as.integer(year==1995),lpacks=log(packs),
    lrprice=log(price/cpi),lrincome=log(income/population/cpi),tdiff=(taxs-tax)/cpi,rtax=tax/cpi))
  C <- with(design,cbind(intercept=1,lrincome))
  if (panel) C <- cbind(C,later=design$later)
  X <- cbind(C,lrprice=design$lrprice)
  Z <- with(design,cbind(C,tdiff,rtax))
  audit(if(panel) "demand_cluster" else "demand",design,design$lpacks,X,Z,
    diag(ncol(X))[c(ncol(X),2),],c(-1,0),if(panel) design$state else NULL)
}

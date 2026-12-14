# Base R. Run after reference.R and stacked_reference.R in the same directory.
# SVD of the score array avoids squaring its condition number.
options(digits=17)
stopifnot(dir.create("gmm-inference"))
xnames <- c("dlnwg","dkids","dageh","dagesq","ddisab")
for (stacked in c(FALSE,TRUE)) {
  key <- if(stacked) "stacked" else "panel"
  d <- read.csv(if(stacked) "stacked-reference/design.csv" else "reference/design.csv")
  instruments <- if (stacked) unlist(lapply(1:8,function(j) paste0("z",1:9,"y",j))) else
    c("kidsl1","agehl1","agesql1","disabl1","agehl2","kidsl2","agesql2","disabl2","lnwgl2")
  y <- d$dlnhr
  X <- as.matrix(d[xnames])
  Z <- as.matrix(d[instruments])
  unit <- function(z) sweep(z,2,sqrt(colSums(z*z)),"/")
  z <- unit(Z)
  stopifnot(length(y)==4256,length(unique(d$id))==532)
  pilot <- lm.fit(lm.fit(z,X)$fitted.values,y)$coefficients
  scores <- function(b) rowsum(z * drop(y-X%*%b),d$id)
  s <- svd(scores(pilot))
  stopifnot(min(s$d)>max(s$d)*1e-8)
  W <- sweep(t(s$v),1,s$d,"/")
  a <- W%*%crossprod(z,X)
  h <- svd(a)
  map <- h$v%*%sweep(t(h$u),1,h$d,"/")%*%W
  beta <- drop(map%*%crossprod(z,y))
  post <- scores(beta)
  v <- tcrossprod(map%*%t(post))
  J <- sum((W%*%colSums(post))^2)
  q <- ncol(z)-ncol(X)
  diff <- beta[1:2]-c(.1,0)
  wald <- drop(crossprod(diff,solve(v[1:2,1:2],diff)))
  cvec <- c(.1,1,0,0,0)
  estimate <- sum(cvec*beta)
  standard_error <- sqrt(drop(crossprod(cvec,v%*%cvec)))
  statistic <- estimate/standard_error
  half <- qnorm(.975)*standard_error
  fit <- drop(X%*%beta)
  se <- sqrt(rowSums((X%*%v)*X))
  rows <- data.frame(id=d$id,year=d$year,fit,se,fit_lower=fit-qnorm(.975)*se,fit_upper=fit+qnorm(.975)*se)
  checks <- data.frame(J,p=pchisq(J,q,lower.tail=FALSE),wald,p_wald=pchisq(wald,2,lower.tail=FALSE),
    estimate,standard_error,statistic,p_value=2*pnorm(-abs(statistic)),
    ci_lower=estimate-half,ci_upper=estimate+half)
  write.csv(rows,paste0("gmm-inference/",key,".csv"),row.names=FALSE)
  write.csv(checks,paste0("gmm-inference/",key,"-tests.csv"),row.names=FALSE)
  print(c(instruments=ncol(z),wage=beta[1],J=J,wald=wald))
}

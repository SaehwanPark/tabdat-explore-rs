# Development reference. Independently select the 1993 PSID fixed-width cohort.
options(digits=17)
x <- read.fwf("psidf3050.dat", widths=c(4,3,2,2,6,4,1,2,1),
  col.names=c("intnum","persnum","age","educatn","earnings","hours","sex","kids","married"))
stopifnot(nrow(x)==4856, all(x$sex==2))
x$source_row <- seq_len(nrow(x))
x <- subset(x, earnings>0 & age==36 & !is.na(educatn) & !educatn %in% c(0,98,99))
stopifnot(nrow(x)==177, all(x$hours>0), all(x$married %in% 1:5))
x$partner <- as.integer(x$married==1)
x$lnhwage <- log(pmin(100000,x$earnings)/x$hours)
y <- x[c("source_row","intnum","persnum","educatn","married","partner","lnhwage")]
# Five fixed knots. The reference basis comes from R's natural splines and
# does not use the application's truncated-power parameterization.
library(splines)
inner <- c(10,12,14)
bound <- c(8,16)
B <- ns(x$educatn, knots=inner, Boundary.knots=bound)
n <- nrow(x)
for (model in c("curve","partial")) {
  fit <- if (model=="curve") lm(lnhwage ~ B,x) else lm(lnhwage ~ B + partner,x)
  X <- model.matrix(fit)
  p <- ncol(X)
  df <- n-p
  stopifnot(fit$rank==p)
  bread <- solve(crossprod(X))
  V <- n/df * bread %*% crossprod(X*residuals(fit)) %*% bread
  beta <- coef(fit)
  # A natural cubic is linear when changes in its derivative all vanish.
  # Equality of slopes on four consecutive interior intervals identifies the
  # three departures from a straight line without using any native columns.
  ev <- cbind(1,predict(B,newx=seq(8,16,by=2)))
  if (model=="partial") ev <- cbind(ev,0)
  R <- diff(ev, differences=2)
  stopifnot(qr(R)$rank==3)
  delta <- R %*% beta
  f <- drop(crossprod(delta, solve(R%*%V%*%t(R),delta)))/3
  stats <- c(n=n,p=p,df=df,rss=sum(residuals(fit)^2),r2=summary(fit)$r.squared,
    F=f,pvalue=pf(f,3,df,lower.tail=FALSE))
  if (model=="partial") stats <- c(stats,partner_beta=unname(beta[p]),
    partner_se=sqrt(V[p,p]),partner_p=unname(2*pt(-abs(beta[p]/sqrt(V[p,p])),df)))
  # Recover the coefficient and covariance scale for comparison only. The
  # native basis is defined independently using direct truncated powers.
  xx <- x$educatn
  tp <- function(c) pmax(xx-c,0)^3
  Z <- cbind(1,xx,sapply(c(8,10,12),function(c)
    (tp(c) - ((16-c)*tp(14) - (14-c)*tp(16))/2)/64))
  if (model == "partial") Z <- cbind(Z,x$partner)
  change <- qr.solve(Z,X)
  stopifnot(max(abs(Z%*%change-X))<1e-12)
  b <- drop(change%*%beta)
  W <- change %*% V %*% t(change)
  s <- sqrt(diag(W))
  pars <- data.frame(beta=b,se=s,stat=b/s,p=2*pt(-abs(b/s),df),W)
  pars[] <- lapply(pars,function(v) sprintf("%.17g",v))
  write.table(pars,paste0(model,"_param.csv"),sep=",",quote=FALSE,row.names=FALSE)
  if (model=="partial") {
    t <- unname(beta[p]/sqrt(V[p,p]))
    band <- unname(qt(.975,df)*sqrt(V[p,p]))
    stats <- c(stats,partner_t=t,partner_lower=unname(beta[p])-band,
      partner_upper=unname(beta[p])+band)
  }
  print(stats)
  write.table(as.data.frame(t(stats)),paste0(model,"_test.csv"),sep=",",quote=FALSE,row.names=FALSE)
  score <- function(A) {
    point <- drop(A%*%beta)
    se <- sqrt(rowSums((A %*% V)*A))
    h <- qt(.975,df)*se
    data.frame(point,se,lo=point-h,hi=point+h)
  }
  if (model=="curve") {
    y[paste0("curve",c("","_se","_lower","_upper"))] <- score(X)
  } else {
    grid <- data.frame(educatn=3+(0:140)/10)
    newB <- predict(B,newx=grid$educatn)
    for (value in 0:1) {
      key <- if (value==0) "other" else "married"
      new <- score(cbind(1,newB,value))
      grid[paste0(key,c("","_lower","_upper"))] <- new[c("point","lo","hi")]
      Z <- X
      Z[,p] <- value
      y[paste0("at",value,c("","_se","_lower","_upper"))] <- score(Z)
    }
    grid[] <- lapply(grid,function(v) sprintf("%.17g",v))
    write.table(grid,"spline_grid_ref.csv",sep=",",row.names=FALSE,quote=FALSE)
  }
}
y[] <- lapply(y,function(v) sprintf("%.17g",v))
write.table(y,"spline_ref.csv",sep=",",row.names=FALSE,quote=FALSE)

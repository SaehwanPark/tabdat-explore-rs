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
base <- lm(lnhwage ~ educatn, x)
adjusted <- lm(lnhwage ~ partner * educatn, x)
for (mode in c("classic","robust","cluster","group")) {
  fit <- if (mode=="group") adjusted else base
  X <- model.matrix(fit)
  n <- nrow(X)
  p <- ncol(X)
  df <- n-p
  V <- vcov(fit)
  if (mode!="classic") {
    scores <- X*residuals(fit)
    bread <- solve(crossprod(X))
    correction <- n/df
    if (mode=="cluster") {
      scores <- rowsum(scores,x$intnum)
      g <- nrow(scores)
      stopifnot(g==170)
      correction <- g/(g-1)*(n-1)/df
      df <- g-1
    }
    V <- correction*bread %*% crossprod(scores) %*% bread
  }
  cat(mode,"df",df,"slope",coef(fit)["educatn"],"SE",sqrt(V["educatn","educatn"]),"\n")
  tstat <- coef(fit)/sqrt(diag(V))
  write.table(data.frame(beta=coef(fit),se=sqrt(diag(V)),stat=tstat,
    p=2*pt(-abs(tstat),df),df,V),
    paste0("wage_",mode,"_fit.csv"),sep=",",quote=FALSE,row.names=FALSE)
  score <- function(A,level) {
    point <- drop(A %*% coef(fit))
    se <- sqrt(rowSums((A %*% V)*A))
    half <- qt((1+level)/2,df)*se
    data.frame(point=point,se=se,lo=point-half,hi=point+half)
  }
  if (mode=="group") {
    for (k in 0:1) {
      Z <- model.matrix(delete.response(terms(fit)),transform(x,partner=k))
      y[paste0("partner",k,c("","_se","_lower","_upper"))] <- score(Z,.90)
    }
  } else {
    a <- score(X,.95)
    if (mode=="classic") {
      b <- predict(fit,se.fit=TRUE,interval="confidence")
      stopifnot(max(abs(a$se-b$se.fit))<1e-12, max(abs(a$lo-b$fit[,2]))<1e-12)
    }
    y[paste0(mode,c("","_se","_lower","_upper"))] <- a
  }
}
# Keep all binary64 input digits for the independent log-wage check.
export <- y
export[] <- lapply(y, function(column) sprintf("%.17g", column))
write.table(export,"wage_ref.csv",sep=",",quote=FALSE,row.names=FALSE)
print(range(y$cluster_upper-y$cluster_lower))
print(cbind(tapply(y$robust,y$educatn,mean),tapply(y$robust_se,y$educatn,mean))[c("3","12","17"),])

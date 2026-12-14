#!/usr/bin/env Rscript
# Independent reference for the article program's four columns, first
# stages and manual residualization. Only the original fixed-width inputs
# and dictionary enter the R fits.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2L, !file.exists(args[2]))
dir.create(args[2])
save <- function(x,name) write.csv(x,file.path(args[2],paste0(name,".csv")),row.names=FALSE,na="")
single <- function(x) readBin(writeBin(as.double(x),raw(),size=4L),"double",length(x),size=4L)

endog <- c("grade76","exp76","expsq76")
instruments <- c("col4","age76","agesq76")
exog <- c("black","south76","smsa76",paste0("reg",2:9),"smsa66","momdad14","sinmom14",
          "nodaded","nomomed","daded","momed",paste0("famed",1:8))
fields <- c("wage76",endog,instruments,exog,"nlsflt")
dictionary <- readLines(file.path(args[1],"DATA66.dct"),warn=FALSE)
spec <- regmatches(dictionary,regexec("_column\\(([0-9]+)\\)\\s+(\\w+)\\s+%([0-9]+)f",dictionary))
spec <- do.call(rbind,spec[lengths(spec)>0])
lines <- readLines(file.path(args[1],"DATA66.dat"),warn=FALSE)
# The pinned file ends with a second CRLF after the 5,225th record.
stopifnot(length(lines)==5226L, lines[5226]=="", all(nchar(lines[1:5225])==907L))
lines <- lines[1:5225]
data <- data.frame(source_position=seq_along(lines))
for (name in fields) {
  row <- spec[spec[,3]==name,,drop=FALSE]
  stopifnot(nrow(row)==1L)
  start <- as.integer(row[,2])
  tokens <- trimws(substr(lines,start,start+as.integer(row[,4])-1L))
  tokens[tokens %in% c("",".")] <- NA
  data[[name]] <- as.numeric(tokens)
  stopifnot(identical(is.na(tokens),is.na(data[[name]])))
}
save(data,"extracted")
for (name in fields) data[[name]] <- single(data[[name]])
d <- subset(data,nlsflt==1 & !is.na(wage76) & !is.na(grade76))
n <- nrow(d)
stopifnot(n==3010L, sum(data$nlsflt==1)==5139L, all(complete.cases(d)))
design <- function(terms) cbind(intercept=1,as.matrix(d[terms]))
W <- design(exog)
X <- design(c(exog,endog))
Z <- design(c(exog,instruments))
y <- d$wage76
k <- ncol(X)
stopifnot(k==30,qr(X)$rank==k,qr(Z)$rank==k)

# Exact identification permits a direct moment solution. Precondition the
# two sides separately, then transform back to the structural coefficient units.
sx <- sqrt(colSums(X^2))
sz <- sqrt(colSums(Z^2))
scaled_z <- sweep(Z,2,sz,"/")
inverse <- solve(crossprod(scaled_z,sweep(X,2,sx,"/")),t(scaled_z))
A <- sweep(inverse,1,sx,"/")
stopifnot(max(abs(A%*%X-diag(k))) < 1e-8)

save_fit <- function(key,terms,dependent,robust=FALSE,iv=FALSE){
  M <- design(terms)
  response <- d[[dependent]]
  p <- ncol(M)
  if (iv) {
    stopifnot(identical(M,X))
    B <- A
    b <- drop(B%*%response)
    u <- response-drop(M%*%b)
    stopifnot(max(abs(crossprod(scaled_z,u))) < 1e-8)
  } else {
    fit <- lm.fit(M,response)
    stopifnot(fit$rank==p)
    b <- fit$coefficients
    u <- fit$residuals
    B <- backsolve(qr.R(fit$qr),t(qr.Q(fit$qr)))
    stopifnot(identical(fit$qr$pivot,seq_len(p)))
  }
  rss <- sum(u^2)
  tss <- sum((response-mean(response))^2)
  df <- n-p
  V <- if (robust) tcrossprod(sweep(B,2,u,"*"))*n/df else tcrossprod(B)*rss/df
  se <- sqrt(diag(V))
  stat <- b/se
  save(data.frame(name=colnames(M),value=b,standard_error=se,statistic=stat,
      p_value=2*pt(-abs(stat),df)),paste0(key,"-b"))
  colnames(V) <- colnames(M)
  save(V,paste0(key,"-V"))
  ll <- if (iv) NA else -n/2*(log(2*pi*rss/n)+1)
  save(data.frame(observation_count=n,df_residual=df,log_likelihood=ll,r_squared=1-rss/tss,
      total=tss,residual=rss,model=tss-rss,root_mse=sqrt(rss/df)),paste0(key,"-stats"))
  list(fitted=response-u,residuals=u,rss=rss)
}

ols <- save_fit("ols",c(endog,exog),"wage76")
invisible(save_fit("olshet",c(endog,exog),"wage76",TRUE))
invisible(save_fit("iv",c(exog,endog),"wage76",iv=TRUE))
invisible(save_fit("ivhet",c(exog,endog),"wage76",TRUE,TRUE))
score <- ols$residuals^2/mean(ols$residuals^2)
bp <- sum((fitted(lm(score~ols$fitted))-1)^2)/2
save(data.frame(statistic=bp,p_value=pchisq(bp,1,lower.tail=FALSE)),"variance")

restricted <- save_fit("restricted",exog,"grade76")
xhat <- lm.fit(Z,X)$fitted.values
# Partial out all the other structural columns in each space, then
# square the correlation. This differs from the native residual SS ratio.
first <- list()
for (j in seq_along(endog)) {
  name <- endog[j]
  stage <- save_fit(name,c(instruments,exog),name)
  restricted_rss <- sum(lm.fit(W,d[[name]])$residuals^2)
  partial <- 1-stage$rss/restricted_rss
  f <- (restricted_rss-stage$rss)/3/(stage$rss/(n-k))
  col <- match(name,colnames(X))
  shea <- cor(lm.fit(X[,-col],X[,col])$residuals,
              lm.fit(xhat[,-col],xhat[,col])$residuals)^2
  first[[j]] <- data.frame(endogenous=name,partial_r_squared=partial,
                           shea_partial_r_squared=shea,f_statistic=f,
                           p_value=pf(f,3,n-k,lower.tail=FALSE))
  d[[c("grade_full","exp_full","expsq_full")[j]]] <- stage$fitted
  d[[paste0(name,"hat")]] <- single(stage$fitted)
}
save(do.call(rbind,first),"first")
d$raw_partial <- save_fit("raw",c("exp76","expsq76",exog),"grade76")$residuals
d$x1minusx1tilda <- single(d$raw_partial)
d$projected_partial <- save_fit("projected",c("exp76hat","expsq76hat",exog),"grade76hat")$residuals
d$x1hatminusx1hattilda <- single(d$projected_partial)
rho <- cor(d$x1minusx1tilda,d$x1hatminusx1hattilda)
save(data.frame(correlation=rho,squared=rho^2),"manual")
save(d,"stages")

summarize <- function(fields,key) {
  stats <- lapply(fields,function(name){
    x <- d[[name]]
    data.frame(variable=name,count=length(x),mean=mean(x),std_dev=sd(x),minimum=min(x),maximum=max(x))
  })
  save(do.call(rbind,stats),key)
}
summarize(setdiff(fields,"nlsflt"),"summary")
summarize(c("grade76","grade76hat","exp76","exp76hat","expsq76","expsq76hat",
            "x1minusx1tilda","x1hatminusx1hattilda"),"stage-summary")

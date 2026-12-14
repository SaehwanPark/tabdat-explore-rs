#!/usr/bin/env Rscript
# Independent base R calculation from the DTA extraction and R probit fit.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==3L, !file.exists(args[3]))
dir.create(args[3])
save_table <- function(x, name) {
  write.csv(x, file.path(args[3],paste0(name,".csv")), row.names=FALSE, na="")
}
X <- c("LC","IDP","LPI","FMDE","PHYSLIM","NDISEASE","HLTHG","HLTHF","HLTHP",
       "LINC","LFAM","EDUCDEC","AGE","FEMALE","CHILD","FEMCHILD","BLACK")
source <- read.table(args[1],na.strings=".",col.names=c("DMED","MED","LNMED",X))
d <- read.csv(args[2])
stopifnot(nrow(d)==5574L, all(d$source_row==seq_len(nrow(d))),
          isTRUE(all.equal(d$MED,source$MED,tolerance=1e-14)))
d[X] <- source[X]
d$LNMED <- source$LNMED
keep <- d$MED > 0
stopifnot(sum(keep)==4281L, all(keep==!is.na(d$LNMED)))
single <- function(x) readBin(writeBin(as.double(x),raw(),size=4L),"double",length(x),size=4L)
d$zprimea <- single(qnorm(single(d$probselh2s)))
d$zprimeasq <- single(d$zprimea^2)
d$pselmanual <- single(d$part_probability)
d$xbmanual <- single(d$xbprobit)
d$invmillsmanual <- single(dnorm(d$xbmanual)/d$pselmanual)
d$invmillssq <- single(d$invmillsmanual^2)

ols <- function(key, y, terms, rows) {
  model <- lm(reformulate(terms,response=y),data=d[rows,],na.action=na.fail)
  s <- summary(model)
  df <- df.residual(model)
  p <- length(terms)+1L
  stopifnot(model$rank==p, nobs(model)==sum(rows))
  table <- data.frame(name=c("intercept",terms),value=coef(model),
                      standard_error=s$coefficients[,2],statistic=s$coefficients[,3],
                      p_value=s$coefficients[,4],lower=confint(model)[,1],upper=confint(model)[,2])
  save_table(table,paste0(key,"-b"))
  V <- vcov(model)
  colnames(V) <- table$name
  save_table(V,paste0(key,"-V"))
  save_table(data.frame(observation_count=nobs(model),df_residual=df,
      log_likelihood=as.numeric(logLik(model)),root_mse=s$sigma,r_squared=s$r.squared,
      adjusted_r_squared=s$adj.r.squared),paste0(key,"-fit"))
  unname(predict(model,newdata=d))
}

all_rows <- rep(TRUE,nrow(d))
invisible(ols("first","invmillh2s","zprimea",all_rows))
invisible(ols("second","invmillh2s",c("zprimea","zprimeasq"),all_rows))
invisible(ols("baseline","invmillh2s",X,all_rows))
manual <- c(X,"invmillsmanual")
quadratic <- c(manual,"invmillssq")
d$manual_full <- ols("manual","LNMED",manual,keep)
d$yposmanual <- single(d$manual_full)
invisible(ols("quadratic","LNMED",quadratic,keep))
save_table(d[,c("source_row","zprimea","pselmanual","xbmanual","zprimeasq","invmillsmanual",
                "invmillssq","manual_full","yposmanual")],"generated")

diagnose <- function(key, terms, rows) {
  M <- cbind(intercept=1,as.matrix(d[rows,terms,drop=FALSE]))
  Z <- sweep(M,2,sqrt(colSums(M^2)),"/")
  sv <- svd(Z,nu=0)
  e <- eigen(crossprod(Z),symmetric=TRUE)
  # Inverse cross-product diagonal decomposed along each eigenvector.
  variance <- sweep(e$vectors^2,2,e$values,"/")
  fractions <- variance/rowSums(variance)
  k <- ncol(M)
  stopifnot(qr(M)$rank==k, max(abs(e$values-sv$d^2)) < 1e-12,
            max(abs(rowSums(variance)-diag(solve(crossprod(Z))))/rowSums(variance))<1e-10)
  save_table(data.frame(s=sv$d,eigenvalue=e$values,index=sv$d[1]/sv$d,
                        eigen_index=sqrt(e$values[1]/e$values)),paste0(key,"-spectrum"))
  save_table(data.frame(name=colnames(M),fractions),paste0(key,"-shares"))
}
diagnose("baseline",X,all_rows)
diagnose("with",c("invmillh2s",X),all_rows)
diagnose("spenders",c("invmillh2s",X),keep)
diagnose("manual",manual,keep)
diagnose("quadratic",quadratic,keep)

detail <- c("invmillh2s","probselh2s","zprimea","ystarh2s")
summary_terms <- c("yposh2s","yposmanual","invmillh2s","invmillsmanual","probselh2s","pselmanual")
save_table(do.call(rbind,lapply(unique(c(detail,summary_terms)),function(name){
  x <- d[[name]]
  data.frame(name=name,count=length(x),mean=mean(x),std_dev=sd(x),minimum=min(x),maximum=max(x))
})),"summary")
save_table(do.call(rbind,lapply(sort(detail),function(name){
  x <- d[[name]]
  pct <- c(1,5,10,25,50,75,90,95,99)
  z <- (x-mean(x))/sqrt(mean((x-mean(x))^2))
  data.frame(term=name,pct=pct,type7=quantile(x,pct/100,type=7),
             percentile_value=quantile(x,pct/100,type=2),
             tail_value=c(head(sort(x),4),NA,tail(sort(x),4)),
             variance=ifelse(pct==50,var(x),NA),skewness=ifelse(pct==50,mean(z^3),NA),
             kurtosis=ifelse(pct==50,mean(z^4),NA))
})),"detail")

#!/usr/bin/env Rscript
# Independent checks for the Table 16.1 reports, using only output from
# reference_selection.R. No application values enter these calculations.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2,!file.exists(args[2]))
dir.create(args[2])
raw <- read.csv(args[1])
getq <- function(name,i=0L,j=0L) {
  x <- raw$value[raw$quantity==name & raw$i==i & raw$j==j]
  stopifnot(length(x)==1,is.finite(x))
  x
}
emit <- function(x,name) write.csv(x,file.path(args[2],name),row.names=FALSE,quote=FALSE,na="")
n <- getq("n")
selected <- getq("selected_count")
p <- 18L
stopifnot(n==5574L,selected==4281L)
models <- c("twoparta","twopartb","heck2step","heckmle")
LL <- c(getq("probit_loglikelihood"),getq("twopart_ols_loglikelihood"),NA_real_,
        getq("heckman_ml_loglikelihood"))
k <- c(p,p,p+p+1L,p+p+2L)
N <- c(n,selected,n,n)
emit(data.frame(name=models,parameter_count=k,observation_count=N,log_likelihood=LL,
  aic=-2*LL+2*k,bic=-2*LL+log(N)*k),"criteria.csv")
inference <- function(model,block,names,values,se,df=Inf) {
  stat <- values/se
  out <- data.frame(model=model,block=block,term=names,value=values,standard_error=se,
    statistic=stat,p_value=2*pt(abs(stat),df,lower.tail=FALSE))
  stopifnot(all(is.finite(out$statistic)),all(se>0),all(out$p_value>0))
  out
}
terms <- c("intercept","LC","IDP","LPI","FMDE","PHYSLIM","NDISEASE","HLTHG","HLTHF",
  "HLTHP","LINC","LFAM","EDUCDEC","AGE","FEMALE","CHILD","FEMCHILD","BLACK")
load_block <- function(model,block,prefix,names=terms,df=Inf) {
  extract <- function(field) vapply(seq_along(names),function(i)
    getq(paste0(prefix,"_",field),i),0.0)
  inference(model,block,names,extract("value"),extract("standard_error"),df)
}
V <- matrix(vapply(1:4,function(i)
  getq("heckman_ml_covariance",37L+(i-1L)%%2L,37L+(i-1L)%/%2L),0.0),2L)
anc <- c(getq("heckman_ml_lnsigma"),getq("heckman_ml_athrho"))
out <- rbind(
  load_block("twoparta","coefficients","probit"),
  load_block("twopartb","coefficients","twopart_ols",df=selected-p),
  load_block("heck2step","coefficients","heckman_twostep_outcome",c(terms,"mills_coefficient")),
  load_block("heck2step","selection_coefficients","heckman_twostep_selection"),
  load_block("heckmle","coefficients","heckman_ml_outcome"),
  load_block("heckmle","selection_coefficients","heckman_ml_selection"),
  inference("heckmle","ancillary_coefficients",c("lnsigma","athrho"),anc,sqrt(diag(V))))
stopifnot(nrow(out)==sum(k))
emit(out,"coefficients.csv")

# Centered numerical derivatives of the natural scale transformations.
transform <- function(b) c(sigma=exp(b[1]),rho=tanh(b[2]),lambda=exp(b[1])*tanh(b[2]))
h <- 1e-5
J <- vapply(1:2,function(i) (transform(anc+h*diag(2)[,i])-transform(anc-h*diag(2)[,i]))/(2*h),numeric(3))
se <- sqrt(diag(J%*%V%*%t(J)))
quantile <- qnorm(c(.025,.975))
limits <- rbind(exp(anc[1]+quantile*sqrt(V[1,1])),tanh(anc[2]+quantile*sqrt(V[2,2])),
                transform(anc)[3]+quantile*se[3])
emit(data.frame(name=names(transform(anc)),value=transform(anc),standard_error=se,
                lower=limits[,1],upper=limits[,2]),"parameters.csv")
lr <- 2*(LL[4]-sum(LL[1:2]))
stopifnot(abs(lr-getq("heckman_ml_independence_lr"))<1e-7)
emit(data.frame(independent=sum(LL[1:2]),lr=lr,p_value=pchisq(lr,1,lower.tail=FALSE)),
     "independence.csv")

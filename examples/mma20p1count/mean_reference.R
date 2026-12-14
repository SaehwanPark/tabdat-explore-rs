# Use the independent R fit and joint-covariance references. The mean
# derivative with respect to log(alpha) in NB2 is exactly zero.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(!length(args) || identical(args,"--fixture"))
fixture <- length(args)>0
predict_fields <- function(reference,key,X,fixed,level) {
  ref <- reference[reference$case==key,]
  term <- ref[ref$quantity=="coefficient_value",]
  k <- ncol(X)
  stopifnot(nrow(term)==k,all(sort(term$i)==0:(k-1)))
  b <- term$value[order(term$i)]
  cov <- ref[ref$quantity=="covariance" & ref$i<k & ref$j<k,]
  stopifnot(nrow(cov)==k*k,!anyDuplicated(cov[c("i","j")]))
  V <- matrix(NA_real_,k,k)
  V[cbind(cov$i+1,cov$j+1)] <- cov$value
  stopifnot(all(is.finite(V)),max(abs(V-t(V)))<1e-10)
  eta <- drop(X%*%b) + fixed
  se <- sqrt(rowSums((X%*%V)*X))
  half <- qnorm(.5+level/200)*se
  data.frame(xb=eta,xb_lo=eta-half,xb_hi=eta+half,xb_se=se,
             mu=exp(eta),mu_lo=exp(eta-half),mu_hi=exp(eta+half),mu_se=exp(eta)*se)
}

write_numbers <- function(d,filename){
  stopifnot(!anyNA(d))
  for(j in which(vapply(d,is.double,logical(1)))) d[[j]] <- sprintf("%.17g",d[[j]])
  write.table(d,filename,quote=FALSE,row.names=FALSE,sep=",")
}

if(fixture) {
  # Run from the repository root. The selected rows include both ends
  # of x, three offset values and all three values of z.
  src <- "crates/tabdat-stats/tests/fixtures/"
  d <- read.csv("examples/poisson-offset/poisson_offset.csv")
  selected <- c(1,14,36)
  out <- list()
  for(family in c("poisson","nb2")){
    ref <- read.csv(paste0(src,family,"_offset_reference.csv"))
    for(key in unique(ref$case)){
      X <- if(startsWith(key,"intercept")) matrix(1,nrow(d),1) else if(startsWith(key,"noconstant")) {
        model.matrix(~x+z-1,d)
      } else model.matrix(~x+z,d)
      fixed <- if(grepl("_exposure_",key)) log(exp(d$log_time)) else d$log_time
      p <- predict_fields(ref,key,X,fixed,90)
      out[[length(out)+1]] <- data.frame(family,key,id=d$id[selected],p[selected,])
    }
  }
  write_numbers(do.call(rbind,out),paste0(src,"count_mean.csv"))
} else {
  for(family in c("poisson","nb2")){
    ref <- read.csv(paste0(family,"_ref.csv"))
    d <- read.csv(paste0(family,"_predictions.csv"))
    X <- model.matrix(~ LC + IDP + LPI + FMDE + PHYSLIM + NDISEASE + HLTHG + HLTHF +
                       HLTHP + LINC + LFAM + EDUCDEC + AGE + FEMALE + CHILD + FEMCHILD + BLACK,d)
    stopifnot(nrow(X)==20186,ncol(X)==18,length(unique(d$person_id))==5908)
    p <- predict_fields(ref,"mma20p1count_person",X,0,95)
    stopifnot(max(abs(p$xb-d$xb))<1e-11,max(abs(p$mu-d$mu)/(1+d$mu))<1e-11)
    write_numbers(cbind(d[,1:4],p),paste0(family,"_mean_ref.csv"))
  }
}

# Recompute on the original DTA with independent data ingestion and estimation.
suppressPackageStartupMessages(library(survey))
d <- readstata13::read.dta13("nhanes2d.dta",convert.factors=FALSE)
stopifnot(nrow(d)==10351,sum(is.na(d$heartatk))==2,sum(d$finalwgt)==117157513)
design <- function(data) svydesign(ids=~psu,strata=~strata,weights=~finalwgt,nest=TRUE,data=data)
write.table(data.frame(d[c("strata","psu","female","finalwgt")],missing=as.integer(is.na(d$heartatk))),
  "design_ref.csv",quote=FALSE,sep=",",row.names=FALSE)
original <- design(d)
# Omit records with missing measurements in the target population only.
available <- design(subset(d, female==0 | !is.na(heartatk)))
women <- subset(original,female==1)
respondents <- subset(available,female==1)
stopifnot(degf(original)==31,degf(available)==31,nrow(respondents)==5434)
report <- function(label,source,target,fit) {
  df <- degf(source)
  ci <- confint(fit,df=df)
  results <- data.frame(name=names(coef(fit)),n=nrow(source),population=sum(weights(source)),
    domain_n=nrow(target),domain_size=sum(weights(target)),df=df,
    estimate=coef(fit),se=as.numeric(SE(fit)),lower=ci[,1],upper=ci[,2],unname(vcov(fit)),check.names=FALSE)
  print(results[,1:10],digits=10)
  for(j in 2:ncol(results)) results[[j]] <- sprintf("%.17g",results[[j]])
  write.table(results,paste0(label,"_ref.csv"),sep=",",quote=FALSE,row.names=FALSE)
}
report("means",original,original,svymean(~age+height+weight+female,original))
report("totals",original,original,svytotal(~female+rural,original))
report("women",original,women,svymean(~age+height+weight,women))
report("rate",available,respondents,svymean(~heartatk,respondents))
report("number",available,respondents,svytotal(~heartatk,respondents))

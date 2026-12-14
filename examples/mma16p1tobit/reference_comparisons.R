#!/usr/bin/env Rscript
# Development-only. Use the binary32 simulation from reference_figure.R.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==3,!file.exists(args[3]))
ref <- args[3]
dir.create(ref)
script <- sub("^--file=","",commandArgs()[grepl("^--file=",commandArgs())])
emit <- function(x,name) write.csv(x,file.path(ref,name),row.names=FALSE,quote=FALSE,na="")
f32 <- function(x) readBin(writeBin(as.numeric(x),raw(),size=4),"double",length(x),size=4)
d <- read.csv(args[1])
d <- d[order(d$lnwage,d$source_row),1:7]
stopifnot(nrow(d)==200,all(diff(d$lnwage)>0),sum(d$dy==1)==130)
d[2:6] <- lapply(d[2:6],f32)

# Reuse the independent full-likelihood and generated-regressor references
# on exactly these rows. Each writes predictions and numerical quantities.
raw_file <- tempfile()
values <- apply(d[-1],2,function(x) ifelse(is.na(x),".",sprintf("%.17g",x)))
write.table(values,raw_file,row.names=FALSE,col.names=FALSE,quote=FALSE)
run_reference <- function(label,other=character()) {
  code <- file.path(dirname(script),paste0("reference_",label,".R"))
  output <- file.path(ref,paste0(label,"_predictions.csv"))
  result <- system2("Rscript",c("--vanilla",shQuote(c(code,raw_file,output,other))),
                    stdout=file.path(ref,paste0(label,".csv")))
  stopifnot(result==0)
  predictions <- read.csv(output)
  stopifnot(nrow(predictions)==200,all.equal(d$lnwage,predictions$lnwage))
  predictions
}
tobit <- run_reference("tobit")
heck <- run_reference("heckman_two_step",args[2])
unlink(raw_file)
d$ystarols <- predict(lm(ystar~lnwage,data=d),newdata=d)
d$ycensols <- predict(lm(ycens~lnwage,data=d),newdata=d)
d$ytrunols <- predict(lm(ytrunc~lnwage,data=d),newdata=d)
d$ycenstob <- tobit$latent
d$yprobit <- heck$selection_probability
d$probit_index <- heck$selection_index
d$probity <- f32(d$probit_index)
d$invmills <- f32(dnorm(d$probity)/pnorm(d$probity))
d$ystarhec <- heck$latent_mean
d$ytrunhec <- heck$conditional_selected_mean
d$ycenshec <- heck$observed_contribution_mean
d$yinvmill <- heck$mills
d$yprobsel <- heck$selection_probability
emit(d,"predictions.csv")
summaries <- t(vapply(d[c("dy","probity","invmills")],function(x)
  c(count=length(x),mean=mean(x),std_dev=sd(x),minimum=min(x),maximum=max(x)),numeric(5)))
emit(data.frame(variable=rownames(summaries),summaries),"summaries.csv")
emit(data.frame(variable=c("invmills","yinvmill"),
  correlation=c(cor(d$lnwage,d$invmills),cor(d$lnwage,d$yinvmill))),"correlations.csv")

inference <- function(model,b,V,df=Inf) {
  s <- sqrt(diag(V))
  t <- b/s
  p <- 2*pt(abs(t),df,lower.tail=FALSE)
  w <- qt(.975,df)*s
  data.frame(model=model,i=seq_along(b),value=b,standard_error=s,
             statistic=t,p_value=p,confidence_lower=b-w,confidence_upper=b+w)
}
linear <- function(name,formula,data,hc1=TRUE) {
  f <- lm(formula,data=data)
  V <- if(hc1) sandwich::vcovHC(f,type="HC1") else vcov(f)
  k <- length(coef(f))
  list(coefficients=inference(name,coef(f),V,df.residual(f)),
    covariance=data.frame(model=name,i=rep(seq_len(k),k),j=rep(seq_len(k),each=k),value=c(V)),
    statistics=data.frame(model=name,observation_count=nobs(f),df_residual=df.residual(f),
      root_mse=sigma(f),log_likelihood=as.numeric(logLik(f)),r_squared=summary(f)$r.squared))
}
ols <- list(linear("ols",ystar~lnwage,d),linear("censols",ycens~lnwage,d),
  linear("truncols",ytrunc~lnwage,d),linear("heck2step",ytrunc~lnwage+invmills,d,FALSE),
  linear("heck2srobust",ytrunc~lnwage+invmills,d))
for(label in names(ols[[1]]))
  emit(do.call(rbind,lapply(ols,"[[",label)),paste0("linear_",label,".csv"))

# Historical stopping probe. Start at the constant probit, stop at the last
# printed iteration and take one additional coefficient step. Do not feed
# this stale-information calculation into the native estimates above.
stopifnot(unname(tools::md5sum(args[2]))=="40b68e067652a7419fd68541a197eeb6")
external <- new.env(parent=baseenv())
sys.source(args[2],envir=external)
z <- cbind(1,d$lnwage)
s <- 2*d$dy-1
gamma <- c(qnorm(mean(d$dy)),0)
ll <- numeric()
for(i in 0:3) {
  a <- s*drop(z%*%gamma)
  lambda <- dnorm(a)/pnorm(a)
  V <- solve(crossprod(z,z*(lambda*(a+lambda))))
  ll <- c(ll,sum(pnorm(a,log.p=TRUE)))
  gamma <- gamma+drop(V%*%crossprod(z,s*lambda))
}
emit(data.frame(iteration=0:3,log_likelihood=ll),"probe_ll.csv")
u <- drop(z%*%gamma)
p <- pnorm(u)
m <- dnorm(u)/p
sel <- s==1
delta <- m*(m+u)
w <- cbind(z,m)[sel,]
second <- lm.fit(w,d$ytrunc[sel])
b <- second$coefficients
sigma_hat <- sqrt(mean(second$residuals^2)+b[3]^2*mean(delta[sel]))
rho_hat <- b[3]/sigma_hat
corrected <- external$heckitVcov(w,z[sel,],V,rho_hat,delta[sel],sigma_hat)
stage <- transform(d,probity=f32(u))
stage$invmills <- f32(dnorm(stage$probity)/pnorm(stage$probity))
probe <- rbind(inference("probit",gamma,V),inference("heckman",b,corrected),
  linear("heck2step",ytrunc~lnwage+invmills,stage,FALSE)$coefficients,
  linear("heck2srobust",ytrunc~lnwage+invmills,stage)$coefficients)
emit(probe,"probe_coefficients.csv")
emit(data.frame(sigma=sigma_hat,rho=rho_hat,mills=b[3]),"probe_scale.csv")
# Compare the printed Tobit intervals with adjacent t reference laws.
emit(data.frame(df=c(198,199,200,Inf),critical=qt(.975,c(198,199,200,Inf))),
     "critical_values.csv")
cat(R.version.string,"sandwich",as.character(packageVersion("sandwich")),"\n")

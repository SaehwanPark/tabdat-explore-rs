#!/usr/bin/env Rscript
# Development only. Read the author data independently of the CSV converter.
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args)==2, !file.exists(args[2]))
here <- dirname(normalizePath(sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE))))
out <- args[2]
dir.create(out)
options(digits=17)
# Audit the mean-regression block executed by the same script.
stopifnot(system2(file.path(R.home("bin"),"Rscript"), c("--vanilla",
  shQuote(file.path(here,"native_between_reference.R")),shQuote(args[1]),
  shQuote(file.path(out,"between"))))==0)
n <- 5320
g <- 532

# Independent stationary ML root, full observed curvature and nlme cross-check.
probe <- function(storage) {
  env <- new.env()
  env$commandArgs <- function(...) c(args[1], storage)
  invisible(capture.output(sys.source(file.path(here,"random_effects_ml_probe.R"), envir=env)))
  env
}
summaries <- function(block, d) {
  do.call(rbind, lapply(names(d),function(key) {
    v <- d[[key]]
    data.frame(block,variable=key,count=length(v),mean=mean(v),std_dev=sd(v),
               minimum=min(v),maximum=max(v))
  }))
}
prepare <- function(storage) {
  ml <- probe(storage)
  cast <- if (storage=="float64") identity else ml$f32
  d <- ml$d
  names(d)[c(1,2,8)] <- c("lnhr","lnwg","year")
  gls <- plm::plm(lnhr~lnwg,data=d,index=c("id","year"),model="random",random.method="swar")
  wg <- as.numeric(gls$ercomp$theta)
  wm <- 1-exp(-ml$eta/2)
  stopifnot(length(wg)==1, length(wm)==1, 0<wg, wg<wm, wm<1)
  wide <- reshape(d[c("id","year","lnhr","lnwg")],direction="wide",
                  timevar="year",idvar="id",sep="")
  means <- function(key) {
    m <- rowMeans(wide[paste0(key,1979:1988)])
    cast(m[match(d$id,wide$id)])
  }
  z <- data.frame(source_row=seq_len(n), d[c("id","year","lnhr","lnwg")],
                  avelnhr=means("lnhr"),avelnwg=means("lnwg"),
                  lamdaregls=wg,lamdaremle=wm)
  eligible <- complete.cases(z[c("avelnhr","avelnwg")])
  z[["_est_bebyols"]] <- as.integer(eligible)
  z[["_est_behet"]] <- as.integer(eligible)
  z <- z[c("source_row","id","year","lnhr","lnwg","avelnhr","avelnwg",
           "_est_bebyols","_est_behet","lamdaregls","lamdaremle")]
  for (prefix in c("md","reglsd","remled")) {
    theta <- switch(prefix,md=1,reglsd=wg,remled=wm)
    for (k in c("lnhr","lnwg")) {
      z[[paste0(prefix,k)]] <- cast(z[[k]]-theta*z[[paste0("ave",k)]])
    }
  }
  variables <- setdiff(names(z),c("source_row","lamdaregls","lamdaremle"))
  s <- rbind(summaries("source",d), summaries("wide",wide), summaries("long",z[variables]))
  stopifnot(nrow(s)==43)
  write.csv(s,file.path(out,paste0("summary_",storage,".csv")),row.names=FALSE)
  h <- lm(reglsdlnhr~reglsdlnwg+mdlnwg,z)
  cl <- sandwich::vcovCL(h,cluster=z$id,type="HC1")
  H <- unname(coef(h)[3]^2/c(vcov(h)[3,3],cl[3,3]))
  list(z=z,gls=gls,ml=ml,h=h,cl=cl,diagnostic=c(lamdaregls=wg,lamdaremle=wm,
       Hnonrobust=H[1],Hrobust=H[2],ml_ll=ml$r$ll))
}

full <- prepare("float64")
single <- prepare("float32")
z <- full$z
write.csv(z,file.path(out,"rows.csv"),row.names=FALSE)
write.csv(single$z,file.path(out,"rows_float32.csv"),row.names=FALSE)
write.csv(rbind(full$diagnostic,single$diagnostic),file.path(out,"diagnostics.csv"),row.names=FALSE)

rows <- list()
put <- function(name,path,value) {
  stopifnot(is.finite(value),length(value)==1)
  rows[[length(rows)+1]] <<- data.frame(name,path,value=unname(value))
}
check <- function(name,b,V,df=Inf,centered=FALSE) {
  for (i in seq_along(b)) {
    for (j in seq_along(b)) put(name,paste("covariance_matrix",i-1,j-1,sep="/"),V[i,j])
    root <- paste0("coefficients/",i-1,"/")
    se <- sqrt(V[i,i])
    put(name,paste0(root,"value"),b[i])
    put(name,paste0(root,"standard_error"),se)
    # The centered intercept vanishes by construction, including its
    # person-cluster score. Ignore unstable ratios on that row.
    if (centered && i==1) next
    t <- b[i]/se
    put(name,paste0(root,"statistic"),t)
    put(name,paste0(root,"p_value"),2*pt(-abs(t),df))
  }
}
fe <- lm(lnhr~lnwg+factor(id),z,contrasts=list("factor(id)"="contr.sum"))
check("fextreg",coef(fe)[1:2],vcov(fe)[1:2,1:2],df.residual(fe))
check("reglsxtreg",coef(full$gls),vcov(full$gls))
ml <- full$ml
check("remlextreg",ml$r$beta,ml$V[1:2,1:2])
put("remlextreg","log_likelihood",ml$r$ll)
for (key in c("sigma_u","sigma_e")) {
  sd <- if (key=="sigma_u") ml$su else sqrt(ml$r$a)
  gradient <- if (key=="sigma_u") ml$gu else ml$ge
  se <- sqrt(drop(t(gradient)%*%ml$V%*%gradient))
  v <- c(estimate=sd,standard_error=se,estimate_se_ratio=sd/se)
  for (k in names(v)) put("remlextreg",paste("linear_panel_statistics",key,k,sep="/"),v[k])
}
put("fextreg","linear_panel_statistics/root_mse",sigma(fe))
put("fextreg","linear_panel_statistics/residual_sum_of_squares",deviance(fe))
within <- sum(z$mdlnhr^2)
put("fextreg","linear_panel_statistics/total_sum_of_squares",within)
put("fextreg","linear_panel_statistics/r_squared",1-deviance(fe)/within)

specs <- list(fe=lm(mdlnhr~mdlnwg,z),regls=lm(reglsdlnhr~reglsdlnwg,z),
              remle=lm(remledlnhr~remledlnwg,z))
for (basis in names(specs)) {
  for (suffix in c("byols","het","panel")) {
    name <- paste0(basis,suffix)
    # Lines 302–303 explicitly fit the GLS transform under this ML label.
    fit <- if (name=="remlehet") specs$regls else specs[[basis]]
    V <- switch(suffix,byols=vcov(fit),het=sandwich::vcovHC(fit,type="HC1"),
                panel=sandwich::vcovCL(fit,cluster=z$id,type="HC1"))
    check(name,coef(fit),V,if (suffix=="panel") g-1 else n-2,basis=="fe")
    put(name,"r_squared",summary(fit)$r.squared)
    put(name,"root_mse",sigma(fit))
    put(name,"log_likelihood",as.numeric(logLik(fit)))
  }
}
for (basis in names(specs)) {
  fit <- specs[[basis]]
  total <- var(model.response(model.frame(fit)))*(n-1)
  rss <- deviance(fit)
  v <- c(tss=total,rss=rss,mss=total-rss,auxiliary_rmse=sigma(fit),
         auxiliary_log_likelihood=as.numeric(logLik(fit)))
  for (k in names(v)) put(basis,k,v[k])
}
put("fe","overall_tss",var(z$lnhr)*(n-1))
check("iid",coef(full$h),vcov(full$h),n-3)
check("cluster",coef(full$h),full$cl,g-1)
for (i in 1:2) {
  df <- c(n-3,g-1)[i]
  put(c("iid_test","cluster_test")[i],"p_value",pf(full$diagnostic[2+i],1,df,lower.tail=FALSE))
}
fields <- do.call(rbind,rows)
stopifnot(!anyDuplicated(fields[c("name","path")]))
write.csv(fields,file.path(out,"fields.csv"),row.names=FALSE)
stopifnot(nrow(fields)==236)
cat(nrow(fields),"fit and test fields,",nrow(z),"ordered person-years and three summary blocks\n")

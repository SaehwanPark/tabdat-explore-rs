#!/usr/bin/env Rscript
# The three independent reference fits read only the original DTA via R.
args <- commandArgs(TRUE)
if (length(args)!=1) stop("expected visit_models.jsonl")
self <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE))
here <- dirname(normalizePath(self))
src <- c("vietnam_ex2.dta","mma24p2poiscluster.txt")
stopifnot(identical(unname(as.character(tools::sha256sum(src))),c(
  "284a5dd732926fe6ee02157012b17d8751523b89f1dd2f652a6f4dd021f3dac3",
  "b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e")))
raw <- foreign::read.dta(src[1],convert.factors=FALSE)
row <- seq_len(nrow(raw))
blank <- which(!complete.cases(raw))
stopifnot(identical(blank,27734L),all(is.na(raw[blank,])),length(row)==27766)
people <- with(raw,data.frame(source_row=row,pharvis=PHARVIS,lnhhexp=lnhhinc,
  age=AGE,sex=SEX,married=MARRIED,educ=COMPED98,illness=ILLDUM,injury=INJDUM,
  illdays=ILLDAYS,actdays=ACTDAYS,insurance=HLTHINS,commune))
sample_rows <- list(first=row[row<blank],all=row[-blank])

reference <- function(s) {
  folder <- tempfile()
  dir.create(folder)
  csv <- file.path(folder,"input.csv")
  d <- people[sample_rows[[s]],]
  write.csv(d,csv,row.names=FALSE,quote=FALSE)
  for (program in c("reference","conditional_fe_reference","gamma_re_reference")) {
    script <- file.path(here,paste0(program,".R"))
    dest <- file.path(folder,program)
    stopifnot(system2(file.path(R.home("bin"),"Rscript"),
      c(shQuote(script),shQuote(csv),shQuote(dest),"--csv"))==0)
  }
  folder
}
folders <- setNames(lapply(names(sample_rows),reference),names(sample_rows))

res <- lapply(readLines(args[1]),jsonlite::fromJSON,simplifyDataFrame=FALSE)
types <- vapply(res,"[[","","result_type")
stopifnot(length(res)==39,all(vapply(res,function(z)
  identical(z$schema_version,1L) && is.null(z$error),logical(1))),
  identical(which(types=="EstimateTableResult"),c(20L,38L)),
  identical(which(types=="EstimateDropResult"),22L),
  identical(which(types=="ExportResult"),c(21L,39L)))
terms <- c("intercept","lnhhexp","insurance","sex","age","married","illdays",
  "actdays","injury","illness","educ")
labels <- c("iid","robust","cluster","conditional","gamma")
laws <- c(rep("poisson_count_pmf",3),"conditional_multinomial_given_selected_group_totals",
  "integrated_shared_mean_one_gamma_poisson")
covs <- c("model_based_poisson_information","robust_sandwich_n_over_n_minus_1",
  "cluster_sandwich_g_over_g_minus_1","inverse_conditional_information",
  "inverse_full_joint_observed_information")
near <- function(a,b,tol=1e-9) {
  stopifnot(length(a)>0,is.numeric(a),is.numeric(b),length(a)==length(b),
    identical(dim(a),dim(b)),all(is.na(a)==is.na(b)),!any(is.nan(a)))
  i <- !is.na(a)
  stopifnot(all(is.finite(a[i])),all(is.finite(b[i])),
    all(abs(a[i]-b[i])<=rep_len(tol,length(a))[i]))
}
field <- function(m,name) vapply(m$coefficients,"[[",0,name)
run <- function(s,end) {
  d <- people[sample_rows[[s]],]
  n <- nrow(d)
  total <- ave(d$pharvis,d$commune,FUN=sum)
  stopifnot(length(unique(d$commune))==194,sum(total==0)==94)
  models <- res[[end]]$data$models
  stopifnot(identical(vapply(models,"[[","","name"),labels),
    identical(vapply(models,"[[","","covariance"),covs),
    identical(vapply(models,"[[","","log_likelihood_convention"),laws),
    identical(models[[3]]$cluster_variable,"commune"),
    identical(models[[3]]$cluster_count,194L),
    identical(models[[4]]$panel_poisson$zero_total_observation_count,94L),
    identical(res[[end+1]]$data$path,paste0(s,"_fitted.csv")),
    identical(res[[end+1]]$data$dataset$row_count,n))
  near(vapply(models,"[[",0,"poisson_covariance_correction"),c(1,n/(n-1),194/193,1,1),1e-14)
  read <- function(program,file="reference") {
    read.csv(file.path(folders[[s]],program,paste0(file,".csv")),na.strings=c("","NA"))
  }
  pooled <- read("reference")
  for (j in 1:5) {
    m <- models[[j]]
    fit <- res[[end-c(13,11,9,6,3)[j]]]$data
    keep <- if (j==4) which(total>0) else seq_len(n)
    vars <- switch(as.character(j),"4"=terms[-1],"5"=c(terms,"lnalpha"),terms)
    k <- length(vars)
    stopifnot(isTRUE(fit$converged),identical(m$predictors,terms[-1]),
      identical(m$covariance_parameter_names,vars),identical(vapply(m$coefficients,"[[","","name"),vars),
      identical(m$sample[names(fit$sample)],fit$sample),identical(m$sample$total_observations,n),
      identical(m$sample$retained_indices,keep-1L),identical(m$observation_count,length(keep)),
      identical(m$sample$dropped_observations,n-length(keep)),
      identical(m$sample$cluster_groups,if (j>2) as.character(d$commune[keep]) else NULL))
    if (j<=3) {
      ref <- pooled[pooled$mode==c("classical","robust","cluster")[j],]
      ll <- ref$value[ref$quantity=="log_likelihood"]
      V <- matrix(ref$value[ref$quantity=="covariance"],k,k,byrow=TRUE)
      coef_ref <- function(f) ref$value[ref$quantity==paste0("coefficient_",f)]
    } else {
      ref <- read(if (j==4) "conditional_fe_reference" else "gamma_re_reference")
      key <- sub("^/","",ref$path)
      stopifnot(!anyDuplicated(key))
      values <- setNames(ref$value,key)
      ll <- values[if (j==4) "conditional_log_likelihood" else "log_likelihood"]
      ix <- seq_len(k)-1L
      V <- matrix(values[as.vector(outer(ix,ix,function(a,b)
        paste(if (j==4) "covariance_matrix" else "covariance",a,b,sep="/")))],k,k)
      prefix <- paste0("coefficients/",ix,"/")
      if (j==5) prefix[k] <- "ln_alpha/"
      coef_ref <- function(f) values[paste0(prefix,f)]
    }
    near(m$log_likelihood,ll,1e-8)
    near(if (j==4) fit$conditional_log_likelihood else fit$log_likelihood,ll,1e-8)
    near(m$covariance_matrix,V)
    near(fit$covariance_matrix,V)
    if (j==5) fit$coefficients[[k]] <- fit$ln_alpha
    for (f in c("value","standard_error","statistic","p_value")) {
      b <- coef_ref(f)
      tol <- if (f=="p_value") abs(b)*1e-8 else 1e-9
      near(field(m,f),b,tol)
      near(field(fit,f),b,tol)
    }
  }
  file <- read.csv(paste0(s,"_fitted.csv"),na.strings="")
  stopifnot(identical(names(file),c("source_row","segment",names(d)[-1],
    "pooled_mean","fe_mean","re_mean")),identical(file$segment,ifelse(d$source_row<blank,"before","after")))
  for (f in names(d)) {
    tol <- if (f %in% c("lnhhexp","age")) 4e-16*pmax(1,abs(d[[f]])) else 0
    near(file[[f]],d[[f]],tol)
  }
  near(file$pooled_mean,read("reference","predictions")$pooled_mu)
  near(file$fe_mean,read("conditional_fe_reference","predictions")$fe_mean)
  near(file$re_mean,read("gamma_re_reference","predictions")$re_mean)
  stopifnot(identical(is.na(file$fe_mean),total==0))
  cat(s,n,"positions, three predictions per person and five model tables checked\n")
  models
}
first <- run("first",20)
all_rows <- run("all",38)

# Published coefficient and absolute test-statistic targets, Table 24.6 p. 852.
book_b <- list(c(-1637,78,-245,84,24,124,42,8,171,562,-52),
  c(-114,-163,98,3,164,46,25,144,584,-24),c(1318,-95,-178,99,5,158,46,24,143,585,-26))
book_z <- list(c(3578,568,957,496,238,592,4000,171,230,8715,1110),
  c(1881,308,568,276,127,296,1491,43,84,2460,647),
  c(1225,190,429,273,106,278,1291,45,85,2181,392),
  c(601,617,575,32,759,4014,453,180,7345,418),
  c(1941,495,644,571,55,738,4018,435,180,7416,461))
check_book <- function(models) {
  b <- lapply(models[c(1,4,5)],field,"value")
  b[[3]] <- head(b[[3]],-1)
  z <- lapply(models,function(m) abs(field(m,"statistic")))
  z[[5]] <- head(z[[5]],-1)
  n <- vapply(models[c(1,4,5)],"[[",0,"observation_count")
  dev <- -vapply(models[c(1,4,5)],"[[",0,"log_likelihood")
  count <- function(a,b,fn) unname(mapply(function(x,y) sum(fn(x)==y),a,b))
  plain <- z[[3]]*sqrt(194/193)
  # A common change of scale would have to satisfy all rounding bands.
  lo <- max((book_z[[3]]-.5)/(100*z[[3]]))
  hi <- min((book_z[[3]]+.5)/(100*z[[3]]))
  stopifnot(lo>hi)
  list(nearest=count(lapply(b,"*",1000),book_b,round),
    truncated=count(lapply(b,"*",1000),book_b,trunc),
    stats=count(lapply(z,"*",100),book_z,round),uncorrected=sum(round(100*plain)==book_z[[3]]),
    n=n,dev=dev,scale=c(lo,hi))
}
a <- check_book(first)
b <- check_book(all_rows)
stopifnot(all(a$nearest==c(3,2,2)),all(a$truncated==c(11,2,2)),
  all(b$nearest==c(3,2,4)),all(b$truncated==c(6,4,2)),
  all(a$stats==c(2,2,0,0,0)),all(b$stats==c(10,11,0,0,0)),
  which(round(100*abs(field(all_rows[[1]],"statistic")))!=book_z[[1]])==11,
  a$uncorrected==0,b$uncorrected==0,all(a$n==c(27733,27639,27733)),
  all(b$n==c(27765,27671,27765)),all(trunc(b$dev)==c(25281,22446,23419)),
  all(round(b$dev)==c(25282,22446,23419)),all(trunc(a$dev)!=trunc(b$dev)))
cat("First segment and full data, respectively. Count matches in Table 24.6.\n")
for (v in list(a,b)) {
  cat("Nearest coefficients",v$nearest,"and truncated",v$truncated,
    "absolute z ratios",v$stats,"\n")
  cat("A single scale would need to be at least",v$scale[1],"and at most",v$scale[2],"\n")
}
# Match the signed statistics directly in all five blocks of the companion log.
log <- readLines(src[2],warn=FALSE,encoding="latin1")
for (j in 1:5) {
  start <- c(230,264,298,448,349)[j]
  ix <- if (j==4) 0:9 else c(10,0:9)
  published <- read.table(text=gsub("[|]","",log[start+ix]))
  m <- all_rows[[j]]
  labels_in_log <- tolower(as.character(published[[1]]))
  labels_in_log[labels_in_log=="_cons"] <- "intercept"
  stopifnot(identical(labels_in_log,head(m$covariance_parameter_names,length(ix))))
  stat <- head(field(m,"statistic"),length(ix))
  near(stat,published[[4]],.005)
}
cat("All 54 signed z ratios agree with the companion log.\n")

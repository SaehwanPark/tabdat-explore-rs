#!/usr/bin/env Rscript
args <- commandArgs(TRUE)
if (length(args)!=1) stop("expected fitted.jsonl")
self <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE))
source(file.path(dirname(normalizePath(self)),"duration_reference.R"))
d <- read_durations()
file <- read.csv("duration_models.csv")
check_positions(d,file)
r <- lapply(readLines(args[1]),jsonlite::fromJSON,simplifyDataFrame=FALSE)
stopifnot(length(r)==21,all(vapply(r,function(x)
  identical(x$schema_version,1L) && is.null(x$error),logical(1))),
  identical(vapply(r[c(6,9,11,13,18,19,21)],"[[","","result_type"),
    c("NbregResult","WeibullResult","WeibullResult","ExponentialResult",
      "HazardContrastResult","TestResult","ExportResult")))
a <- lapply(r,"[[","data")
check_close(as.vector(a[[4]]$rows),c(3343,1073,339,574,1255,102,20887),0)
gamma <- check_fit(a[[6]],d,"censor1","gamma")
w <- check_fit(a[[9]],d,"censor1","plain",TRUE)
wi <- check_fit(a[[11]],d,"censor1","ig",TRUE)
ig <- check_fit(a[[13]],d,"censor1")
check_close(file$gamma_survival,gamma$pred$survival)
check_close(file$weibull_survival,w$pred$survival)
check_close(file$weibull_ig_survival,wi$pred$survival)
for (f in c("xb","hazard","cumulative","survival"))
  check_close(file[[paste0("ig_",f)]],ig$pred[[f]])
stopifnot(isTRUE(a[[18]]$conditional_on_frailty),isTRUE(a[[19]]$is_chi2),
  identical(a[[19]]$df,1L),identical(a[[21]]$path,"duration_models.csv"))
ix <- c("reprate","rr_ui")
L <- 0.1*sum(ig$b[ix])
j <- match(ix,names(ig$b))
se <- 0.1*sqrt(sum(ig$V[j,j]))
ratio <- a[[18]]$hazard_ratio
check_close(c(ratio$value,ratio$standard_error,ratio$confidence_lower,ratio$confidence_upper),
  exp(L)*c(1,se,exp(c(-1,1)*qnorm(.975)*se)))
check_close(ratio$statistic,L/se)
check_close(ratio$p_value,2*pnorm(-abs(L/se)))
check_close(a[[19]]$statistic,(L/se)^2)
check_close(a[[19]]$p_value,2*pnorm(-abs(L/se)))


# Keep the authors' Stata run separate from the two printed tables.
log_file <- "mma18p1heterogeneity.txt"
stopifnot(unname(tools::sha256sum(log_file))==
  "4f0d6d79ed91065e61313ee2e5dd262f7df0d6af7d82689e0b24eb6cd54a9d7b")
log_lines <- readLines(log_file,warn=FALSE)
cols <- c(2:7,1)
selected <- function(f) c(rbind(f$b[cols],f$b[cols]/f$se[cols]))
log_comparison <- function(f,line,col) {
  entries <- log_lines[line+c(0:13,15:16)]
  expected <- vapply(strsplit(trimws(sub("^.*[|]","",entries))," +"),
    function(x) as.numeric(x[col]),0)
  check_close(c(selected(f),nrow(d),f$ll),expected,0.0005)
}
log_comparison(gamma,438,2)
log_comparison(wi,722,1)
log_comparison(w,722,2)

# Compare each cell at its own displayed precision, including signed ratios.
# A natural-scale ancillary estimate divided by its delta SE is descriptive.
printed <- function(label,f,values,exceptions) {
  j <- 42:length(f$b)
  actual <- c(selected(f),rbind(exp(f$b[j]),1/f$se[j]),-f$ll)
  names(actual) <- c(as.vector(rbind(names(f$b)[c(cols,j)],
    paste0(names(f$b)[c(cols,j)],".ratio"))),"minus_loglik")
  expected <- strsplit(values," ")[[1]]
  places <- nchar(sub("^[^.]*[.]","",expected))
  stopifnot(length(actual)==length(expected),all(places>0))
  misses <- which(abs(as.numeric(expected)-actual)>0.5*10^(-places))
  stopifnot(identical(names(actual)[misses],exceptions))
  cat(label,length(actual)-length(misses),"of",length(actual),"within rounding. Exceptions",
    paste(names(actual)[misses],expected[misses],"vs",round(actual[misses],6),collapse=", "),"\n")
}
printed("18.1 Gamma",gamma,paste("0.501 0.817 -0.882 -1.118 -1.585 -6.043 1.091 1.725",
  "0.057 0.055 0.379 3.184 -4.095 -4.507 0.232 3.178 2695.35"),
  c("reprate.ratio","lnalpha.ratio"))
printed("18.1 IG",ig,paste("0.504 0.821 -0.807 1.032 -1.545 -5.994 1.057 1.686",
  "-0.013 -0.012 0.373 3.156 -4.097 -4.545 0.207 2.925 2696.48"),
  c("disrate.ratio","minus_loglik"))
printed("18.2 IG",wi,paste("0.736 0.812 -1.073 -0.933 -2.575 -6.698 1.734 1.857",
  "-0.061 -0.039 0.576 3.259 -5.303 -3.953 1.753 44.19 6.377 11.149 2616.6"),
  c("intercept.ratio","lnshape.ratio","lnfrailty.ratio","minus_loglik"))
printed("18.2 Weibull",w,paste("0.448 0.70 -0.427 -0.53 -1.496 -5.67 1.105 1.57",
  "-0.299 -0.28 0.37 2.99 -4.358 -4.74 1.129 51.44 2687.6"),
  c("rr_ui","lnshape.ratio"))
cat("48 author log entries checked. Conditional HR",ratio$value,"Wald p",a[[19]]$p_value,"\n")

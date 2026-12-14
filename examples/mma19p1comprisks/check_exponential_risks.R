#!/usr/bin/env Rscript
args <- commandArgs(TRUE)
if (length(args)!=1) stop("expected fitted.jsonl")
self <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE))
source(file.path(dirname(normalizePath(self)),"../mma18p1heterogeneity/duration_reference.R"))
d <- read_durations()
file <- read.csv("exponential_risks.csv")
check_positions(d,file)
r <- lapply(readLines(args[1]),jsonlite::fromJSON,simplifyDataFrame=FALSE)
ix <- c(8,19,30,13,24,35)
stopifnot(length(r)==42,ncol(file)==75,all(vapply(r,function(x)
  identical(x$schema_version,1L) && is.null(x$error),logical(1))),
  all(vapply(r[ix],"[[","","result_type")=="ExponentialResult"),
  identical(r[[42]]$result_type,"ExportResult"))
a <- lapply(r,"[[","data")
check_close(as.vector(a[[4]]$rows),c(3343,1073,339,574,1255,102,20887),0)
check_close(as.vector(a[[6]]$rows),1986,0)
stopifnot(identical(a[[42]]$path,"exponential_risks.csv"))
fits <- vector("list",6)
for (j in seq_along(ix)) {
  i <- (j-1)%%3+1
  law <- if (j<=3) "plain" else "ig"
  f <- check_fit(a[[ix[j]]],d,paste0("censor",i),law)
  fits[[j]] <- f
  for (name in c("xb","hazard","cumhaz","net")) {
    target <- paste0(law,"_",name,i)
    ref <- switch(name,cumhaz="cumulative",net="survival",name)
    check_close(file[[target]],f$pred[[ref]])
  }
}

for (law in c("plain","ig")) {
  group <- fits[if (law=="plain") 1:3 else 4:6]
  h <- Reduce("+",lapply(group,function(f) f$pred$hazard))
  H <- Reduce("+",lapply(group,function(f) f$pred$cumulative))
  check_close(file[[paste0(law,"_survival")]],exp(-H))
  check_close(file[[paste0(law,"_hazard")]],h)
  S <- file[[paste0(law,"_survival")]]
  stopifnot(all(S>=0 & S<=1),all(h>0))
  # Reconstruct the log-time likelihood directly from the observed cause
  # and the survival contribution from every risk on every spell.
  lv <- -H
  for (i in 1:3) {
    which_event <- d[[paste0("censor",i)]]==1
    lv[which_event] <- lv[which_event]+
      log(d$spell[which_event]*file[[paste0(law,"_hazard",i)]][which_event])
  }
  ll <- sum(vapply(group,"[[",0,"ll"))
  check_close(sum(lv),ll)
  check_close(-ll,if (law=="plain") 5693.63 else 5687.64,0.005)
  cat(law,"joint normalized log likelihood",sprintf("%.9f",ll),"\n")
}

# The authors only log the ordinary exponential results.
log_file <- "mma19p1comprisks.txt"
stopifnot(unname(tools::sha256sum(log_file))==
  "a6cfe35125adab448d90c4a3ec623a3544e618ac62cf303a924f35669770362a")
lines <- readLines(log_file,warn=FALSE)
compact <- lines[c(406:419,421:422)]
expected <- t(vapply(strsplit(trimws(sub("^.*[|]","",compact))," +"),as.numeric,numeric(3)))
cells <- function(f) c(rbind(f$b[2:8],f$se[2:8]))
found <- vapply(fits[1:3],function(f) c(cells(f),nrow(d),f$ll),numeric(16))
check_close(unname(found),unname(expected),0.0005)
cat("All 48 compact author log cells matched.\n")

# Printed entries on p. 659. Use each cell's precision. The first-column
# tenure zero is compared at the three decimals used in the Stata table.
display <- matrix(c(
   .472, -.092, -.600,  .504, -.185, -.562,
   .601,  .976,  .725,  .614, 1.025,  .744,
  -.575, -.959, 1.122, -.806,-1.051, 1.078,
   .762, 1.247,  .901,  .781, 1.295,  .921,
 -1.424,-1.047, -.966,-1.544,-1.092, -.963,
   .249,  .524,  .449,  .258,  .544,  .456,
   .966, -.669, -.432, 1.057, -.742, -.482,
   .612, 1.192, 1.014,  .627,  1.23, 1.033,
  -.198, 1.987, 2.102, -.012,  2.18, 2.158,
  1.019, 1.727, 1.303, 1.041, 1.788, 1.323,
   .351, -.257,  .003,  .373, -.321, -.007,
   .116,  .179,  .145,  .118,  .191,  .147,
      0,  .005, -.047, .0006,  .007, -.047,
   .006,  .013,  .012,  .007,  .014,  .012),ncol=6,byrow=TRUE)
scale <- matrix(1e3,14,6)
scale[8:9,5] <- 1e2
scale[13,4] <- 1e4
table <- vapply(fits,cells,numeric(14))
rownames(table) <- c(rbind(vars[1:7],paste0(vars[1:7],".se")))
colnames(table) <- c(paste0("ordinary",1:3),paste0("IG",1:3))
rounded <- abs(table-display)*scale<=.5
chopped <- !rounded & trunc(table*scale)==round(display*scale)
delta <- !rounded & !chopped
cat(sum(rounded),"within rounding,",sum(chopped),"more agree with truncation.\n")
positions <- which(delta,arr.ind=TRUE)
exceptions <- paste(colnames(table)[positions[,2]],rownames(table)[positions[,1]])
stopifnot(sum(rounded)==59,sum(chopped)==17,all(rounded[seq(2,14,2),]),
  identical(exceptions,c("ordinary1 dr_ui","ordinary2 disrate","ordinary3 reprate",
    "ordinary3 ui","IG1 ui","IG2 ui","IG2 logwage","IG3 tenure")))
print(data.frame(parameter=exceptions,book=display[delta],refit=table[delta]))
check_close(vapply(a[ix],"[[",0,"failure_count"),rep(c(1073,339,574),2),0)

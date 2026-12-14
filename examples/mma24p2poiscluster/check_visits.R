#!/usr/bin/env Rscript
# Compare the actual positions, the printed grouping and the unrestricted log.
args <- commandArgs(TRUE)
if (length(args)!=3) stop("expected vietnam_ex2.dta mma24p2poiscluster.txt visits.jsonl")
stopifnot(unname(tools::sha256sum(args[1:2]))==c(
  "284a5dd732926fe6ee02157012b17d8751523b89f1dd2f652a6f4dd021f3dac3",
  "b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e"))
d <- foreign::read.dta(args[1],convert.factors=FALSE)
k <- unname(which(rowSums(is.na(d))==ncol(d)))
stopifnot(nrow(d)==27766,identical(k,27734L),all(complete.cases(d[-k,])))
v <- d$PHARVIS
i <- seq_along(v)
segment <- ifelse(i<k,"before",ifelse(i>k,"after","blank"))
y <- pmin(v,10)
people <- read.csv("visit_positions.csv",na.strings="",check.names=FALSE)
stopifnot(identical(names(people),c("source_row","segment","pharvis","visit_group")),
  identical(people$source_row,i),identical(people$segment,segment),
  identical(people$pharvis,as.integer(v)),identical(people$visit_group,as.integer(y)))

# Read the actual 22 visits rows before combining the upper tail.
log <- readLines(args[2],warn=FALSE,encoding="latin1")
start <- grep("PHARVIS +[|] +Freq[.] +Percent",log)
stopifnot(length(start)==1)
tab <- read.table(text=gsub("[,|]","",log[start+2:23]))
observed <- table(v)
stopifnot(length(observed)==22,nrow(tab)==22,all(tab[[1]]==as.integer(names(observed))),all(tab[[2]]==as.integer(observed)),
  all(abs(tab[[3]]-100*prop.table(observed))<=0.005),
  all(abs(tab[[4]]-100*cumsum(prop.table(observed)))<=0.005))
count <- function(x) tabulate(as.integer(x)+1L,nbins=11)
a <- count(y[i<k])
b <- count(y[i>k])
n <- count(y)
stopifnot(all(a+b==n),all(c(tab[1:10,2],sum(tab[11:22,2]))==n))
printed <- c(20639,3827,1716,776,359,174,64,43,16,4,115)
shares <- c(744,137,62,28,13,6,2,1,0,0,4)
stopifnot(all(a==printed),sum(a)==27733,sum(b)==32,sum(n)==27765)
disagree <- which(round(1000*a/sum(a))!=shares)
stopifnot(identical(disagree-1L,c(1L,7L,8L)),
  all(trunc(1000*a[disagree]/sum(a))==shares[disagree]),sum(shares)==997)
expected <- data.frame(visit_group=0:10,before_n=a,after_n=b,full_n=n,
  before_share=a/sum(a),after_share=b/sum(b),full_share=n/sum(n),
  before_cumulative=cumsum(a)/sum(a),full_cumulative=cumsum(n)/sum(n))

r <- lapply(readLines(args[3]),jsonlite::fromJSON,simplifyVector=FALSE)
stopifnot(all(vapply(r,function(z) z$schema_version==1 && is.null(z$error),logical(1))),
  identical(vapply(r,"[[","","result_type"),c("LoadResult","SqlCreateResult","TableResult",
  "SqlCreateResult","IsidResult","SqlCreateResult","ExportResult","TableResult",
  "SqlCreateResult","PreviewResult","ExportResult","ActivateResult")))
x <- lapply(r,"[[","data")
stopifnot(identical(unlist(x[[3]]$rows),c(length(i),k)),
  identical(x[[5]]$unique_groups,length(i)),identical(x[[7]]$path,"visit_positions.csv"),
  identical(x[[11]]$path,"visit_groups.csv"),identical(x[[12]]$table_name,"individuals"),
  identical(x[[12]]$dataset$row_count,length(i)))
stats <- x[[8]]
stopifnot(identical(unlist(stats$headers),c("segment","records","observed","visitors",
  "visitor_share","at_most_three")),length(stats$rows)==3)
for (j in 1:3) {
  row <- stats$rows[[j]]
  part <- c("before","blank","after")[j]
  z <- v[segment==part]
  ok <- z[!is.na(z)]
  stopifnot(length(row)==6,identical(row[[1]],part),length(unlist(row[2:4]))==3,
    all(unlist(row[2:4])==c(length(z),length(ok),sum(ok>0))))
  if (length(ok)) {
    stopifnot(length(unlist(row[5:6]))==2,all(abs(unlist(row[5:6])-c(mean(ok>0),mean(ok<=3)))<1e-14))
  } else stopifnot(is.null(row[[5]]),is.null(row[[6]]))
}
file <- read.csv("visit_groups.csv",check.names=FALSE)
preview <- x[[10]]
stopifnot(identical(names(file),names(expected)),identical(unlist(preview$columns),names(expected)),
  length(preview$rows)==11,all(lengths(preview$rows)==9),
  all(vapply(preview$rows,function(z) length(unlist(z))==9,logical(1))))
for (m in list(as.matrix(file),do.call(rbind,lapply(preview$rows,unlist)))) {
  stopifnot(identical(dim(m),dim(expected)),all(m[,1:4]==as.matrix(expected[,1:4])),
    all(abs(m[,5:9]-as.matrix(expected[,5:9]))<1e-14))
}
cat("Verified 27,766 ordered records, 22 logged frequencies and both 11-row reports.\n")
cat("All printed frequencies match before the blank row. Printed shares differ at 1, 7 and 8.\n")

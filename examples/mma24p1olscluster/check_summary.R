#!/usr/bin/env Rscript
# Run in the report directory. R reads all three Stata files independently.
args <- commandArgs(TRUE)
if (length(args)!=1) stop("expected summary.jsonl")
files <- c("vietnam_ex1.dta","qreg0902.dta","vietnam_ex2.dta")
stopifnot(identical(unname(as.character(tools::sha256sum(files))),c(
  "0ea6639f93a5bc3f53bcbd26b6865ad6908a04f41ab04d90e7c9aa4b7e9787bf",
  "dde11a4259bca28c44a3d193b36672a256c169ccb1a387ff80f58bb151a8415a",
  "284a5dd732926fe6ee02157012b17d8751523b89f1dd2f652a6f4dd021f3dac3")))
read <- function(f) foreign::read.dta(f,convert.factors=FALSE)
h <- read(files[1])
q <- read(files[2])
p <- read(files[3])
shared <- intersect(names(h),names(q))
stopifnot(length(shared)==6,nrow(h)==5999,identical(h[shared],q[shared]),
  !anyDuplicated(h[shared]),sum(is.na(h$lhhex12m))==993,
  sum(h$lhhex12m==0,na.rm=TRUE)==2,sum(h$farm==1 & q$urban98==1)==190,
  sum(q$educyr98%%1!=0)==2,grepl("1:M;2:F",attr(h,"var.labels")[1],fixed=TRUE),
  grepl("schooling year",attr(q,"var.labels")[3]),grepl("1:urban",attr(q,"var.labels")[5]))
i <- seq_len(nrow(p))
k <- which(!complete.cases(p))
stopifnot(nrow(p)==27766,identical(k,27734L),all(is.na(p[k,])),
  !any(grepl("medexp",names(p),ignore.case=TRUE)))
hh <- with(h,data.frame(source_row=seq_len(nrow(h)),commune,lnexp12m=lhhex12m,
  lnhhexp=lhhexp1,age,sex,female=as.integer(sex==2),hhsize,farm,educ=comped98,
  urban=q$urban98,educ_years=q$educyr98,hhexp=exp(lhhexp1)))
people <- with(p,data.frame(source_row=i,segment=ifelse(i<k,"before",ifelse(i>k,"after","blank")),
  pharvis=PHARVIS,lnhhexp=lnhhinc,age=AGE,sex=SEX,married=MARRIED,educ=COMPED98,
  illness=ILLDUM,injury=INJDUM,illdays=ILLDAYS,actdays=ACTDAYS,insurance=HLTHINS,
  commune,age_exp=exp(AGE)))
close <- function(x,y,tol=0) {
  stopifnot(is.numeric(x),is.numeric(y),length(x)==length(y),!any(is.nan(x)),all(is.na(x)==is.na(y)))
  ok <- !is.na(y)
  stopifnot(all(is.finite(x[ok])),all(is.finite(y[ok])),
    all(abs(x[ok]-y[ok])<=tol*pmax(1,abs(y[ok]))))
}
check <- function(a,b) {
  stopifnot(identical(names(a),names(b)),identical(dim(a),dim(b)))
  for (f in names(b)) {
    if (is.character(b[[f]])) stopifnot(identical(a[[f]],b[[f]]))
    else close(a[[f]],b[[f]],if (f %in% c("mean","sd")) 1e-12 else
      if (f %in% c("age_exp","hhexp","minimum","maximum")) 4e-15 else
      if (f %in% c("lnexp12m","lnhhexp","age","educ_years")) 4e-16 else 0)
  }
}
csv <- function(f) read.csv(paste0(f,".csv"),na.strings="",check.names=FALSE)
check(csv("household_positions"),hh)
check(csv("individual_positions"),people)
moments <- function(d,unit,cohort) {
  fields <- sort(setdiff(names(d),c("source_row","segment","commune")),method="radix")
  do.call(rbind,lapply(fields,function(f) {
    x <- na.omit(d[[f]])
    data.frame(unit,cohort,variable=f,n=length(x),mean=mean(x),sd=sd(x),
      minimum=min(x),maximum=max(x))
  }))
}
expected <- rbind(moments(hh,"household","available"),
  moments(hh[!is.na(hh$lnexp12m),],"household","observed_log"),
  moments(people,"individual","available"),
  moments(people[i<k,],"individual","before_blank"))
check(csv("source_moments"),expected)

results <- lapply(readLines(args[1]),jsonlite::fromJSON,simplifyVector=FALSE)
types <- vapply(results,"[[","","result_type")
stopifnot(all(vapply(results,function(r) is.null(r$error) && identical(r$schema_version,1L),logical(1))),
  length(results)==29,sum(types=="TableResult")==4,sum(types=="ExportResult")==3,
  identical(types[27:29],c("IsidResult","PreviewResult","ExportResult")))
data <- lapply(results,"[[","data")
reports <- data[types=="TableResult"]
age_dist <- max(abs(people$age_exp-round(people$age_exp)),na.rm=TRUE)
stopifnot(identical(unlist(reports[[1]]$rows),c(5999L,5006L,2L,194L)),
  identical(unlist(reports[[2]]$rows),c(5999L,190L,2L)),
  identical(unlist(reports[[3]]$rows),c(27766L,27734L)),
  identical(data[[27]]$unique_groups,46L),age_dist<2e-5)
close(unlist(reports[[4]]$rows),c(27765,age_dist),4e-14)
exports <- data[types=="ExportResult"]
stopifnot(identical(vapply(exports,"[[","","path"),
  c("individual_positions.csv","household_positions.csv","source_moments.csv")),
  identical(vapply(exports,function(z) z$dataset$row_count,integer(1)),c(27766L,5999L,46L)))
preview <- data[[28]]
stopifnot(identical(unlist(preview$columns),names(expected)),length(preview$rows)==46,
  all(lengths(preview$rows)==8))
copy <- as.data.frame(lapply(seq_along(expected),function(j)
  vapply(preview$rows,"[[",if (j<=3) "" else 0,j)))
names(copy) <- names(expected)
check(copy,expected)

# The printed individual age is in years. Neither the stored values nor
# exponentiating them gives both reported moments. Never replace the input.
compare <- function(unit,fields,book_mean,book_sd,digits,match_mean,match_sd) {
  for (sample in unique(expected$cohort[expected$unit==unit])) {
    rows <- expected[expected$unit==unit & expected$cohort==sample,]
    rows <- rows[match(fields,rows$variable),]
    same_mean <- abs(rows$mean-book_mean)<=0.5*10^(-digits)
    same_sd <- abs(rows$sd-book_sd)<=0.5*10^(-digits)
    if (sample=="observed_log") match_mean <- match_sd <- c("lnexp12m","female","urban")
    stopifnot(identical(fields[same_mean],match_mean),identical(fields[same_sd],match_sd))
    cat(unit,sample,"matching means",paste(fields[same_mean],collapse=" "),"\n")
    cat(unit,sample,"matching SDs",paste(fields[same_sd],collapse=" "),"\n")
  }
}
compare("household",c("lnexp12m","age","female","hhsize","urban","educ_years","hhexp"),
  c(6.31,48.01,.27,4.73,.29,7.09,15273),c(1.59,13.77,.44,1.96,.45,4.41,13020),
  c(rep(2,6),0),c("lnexp12m","age","female","urban","educ_years"),c("lnexp12m","age","female","urban"))
compare("individual",c("pharvis","age","age_exp","sex","married","educ","illness",
  "injury","illdays","actdays","insurance"),c(.51,29.7,29.7,.51,.40,3.38,.62,.62,2.80,.06,.16),
  c(1.31,9.67,9.67,.49,.49,1.94,.90,.90,5.45,1.11,.37),c(2,1,1,rep(2,8)),
  c("pharvis","sex","married","illness","illdays","insurance"),c("pharvis","married","illness","insurance"))
stopifnot(all(na.omit(p$INJDUM) %in% 0:1),sqrt(27765/27764)/2<.895)
cat("Verified 5,999 households, 27,766 individual positions and all 46 rows of both reports.\n")

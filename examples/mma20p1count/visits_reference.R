# Optional audit of the original DTA and the separate rounded ASCII design.
args <- commandArgs(TRUE)
stopifnot(length(args)==2L)
file <- function(name) file.path(args[1], name)
x <- foreign::read.dta(file("randdata.dta"),convert.factors=FALSE)
except <- which(is.na(x$educdec))
stopifnot(nrow(x)==20190L,identical(except,c(9746L,10153L,10400L,10859L)),
          !anyDuplicated(x[c("zper","year")]))
x$source_row <- seq_len(nrow(x))
x <- x[-except,]
fields <- c(MDU="mdvis",LC="logc",IDP="idp",LPI="lpi",FMDE="fmde",LINC="linc",
  LFAM="lfam",AGE="xage",FEMALE="female",CHILD="child",FEMCHILD="fchild",BLACK="black",
  EDUCDEC="educdec",PHYSLIM="physlm",NDISEASE="disea",HLTHG="hlthg",HLTHF="hlthf",HLTHP="hlthp")
d <- x[unname(fields)]
names(d) <- names(fields)
stopifnot(!anyNA(d),nrow(d)==20186L,length(unique(x$zper))==5908L,
  all(table(x$year)==c(5638,5574,5545,1715,1714)),
  all(d$FEMCHILD==d$FEMALE*d$CHILD),all(d$CHILD==(d$AGE<18)),sum(d$CHILD)==8103,
  sum(abs(d$LC-log1p(x$coins))>1e-6)==4854,
  sum(d$IDP==1 & d$FMDE!=0)==3779)
v <- data.frame(source_row=x$source_row,person=x$zper,study_year=x$year,d)
# Preserve all input bits through the independent reader.
writeBin(as.double(t(as.matrix(v))),file.path(args[2],"raw.bin"),endian="little",size=8)

tokens <- scan(file("mma20p1count.asc"),quiet=TRUE)
stopifnot(length(tokens)==18L*nrow(d))
a <- as.data.frame(matrix(tokens,ncol=18,byrow=TRUE))
names(a) <- c("MDU","LC","IDP","LPI","FMDE","PHYSLIM","NDISEASE","HLTHG","HLTHF",
              "HLTHP","LINC","LFAM","EDUCDEC","AGE","FEMALE","CHILD","FEMCHILD","BLACK")
stopifnot(all(a$MDU==d$MDU),max(abs(as.matrix(d-a[names(d)])))<5e-6,
          round(mean(a$NDISEASE),3)==11.245,round(mean(d$NDISEASE),3)==11.244)

stats <- t(vapply(d,function(y)
  c(n=length(y),mean=mean(y),sd=sd(y),minimum=min(y),maximum=max(y),
    fractional=sum(y!=floor(y))),numeric(6)))
tab <- table(d$MDU)
freq <- data.frame(MDU=as.numeric(names(tab)),n=as.numeric(tab),
  pct=100*as.numeric(prop.table(tab)),cumulative_pct=100*cumsum(as.numeric(tab))/sum(tab))
y <- d$MDU
tail <- data.frame(contacts=sum(y),maximum=max(y),at_21=sum(y==21),
  above_21=sum(y>21),pct_above_21=100*mean(y>21),from_21=sum(y>=21),pct_from_21=100*mean(y>=21))
save_ref <- function(x,name) write.csv(x,file.path(args[2],name),row.names=FALSE,quote=FALSE)
save_ref(data.frame(variable=names(d),stats),"statistics.csv")
save_ref(freq,"frequencies.csv")
save_ref(tail,"tail.csv")

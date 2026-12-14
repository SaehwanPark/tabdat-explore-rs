# Re-read the original DTA. The method reference uses independent
# constrained optimization followed by a direct active-set solve.
args <- commandArgs(TRUE)
stopifnot(length(args)==3L)
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
source(file.path(dirname(script),"../../crates/tabdat-stats/tests/fixtures/regularized/reference.R"))
source(file.path(dirname(script),"../../crates/tabdat-stats/tests/fixtures/regularized_cv/reference.R"))
order <- scan(args[3],integer(),quiet=TRUE)
d <- foreign::read.dta(args[1],convert.factors=FALSE)
out <- args[2]
dir.create(out,recursive=TRUE,showWarnings=FALSE)
id <- which(d$year==2 & !is.na(d$educdec))
vars <- c("logc","idp","lpi","fmde","physlm","disea","hlthg","hlthf","hlthp",
          "linc","lfam","educdec","xage","female","child","fchild","black")
x <- d[id,vars]
y <- d$lnmeddol[id]
stopifnot(length(id)==5574,!anyNA(x),sum(is.finite(y))==4281,
          all(is.finite(y)==(d$meddol[id]>0)))
zper <- d$zper[id]
site <- d$site[id]
train <- site!=6 & is.finite(y)
test <- site==6 & is.finite(y)
stopifnot(!anyNA(zper),!anyDuplicated(zper),all(site%in%1:6),
          sum(train)==3586,sum(test)==695,sum(site==6)==1021,
          length(order)==sum(train),sum(as.double(order)*seq_along(order))==11463326784)
train_y <- ifelse(site!=6,y,NA_real_)
rows <- data.frame(source_position=id,zper,site,actual=y,train_y=train_y,x)
evaluate <- function(kind,xb){
  e <- y[test]-xb[test]
  data.frame(model=kind,n_test=length(e),rmse=sqrt(mean(e^2)),mae=mean(abs(e)))
}
evaluation <- evaluate("mean",rep(mean(y[train]),length(y)))
for (kind in c("lasso","ridge","elasticnet")){
  ratios <- if (kind=="elasticnet") c(0.1,0.5,0.7,0.9,0.95,0.99,1) else NULL
  cv <- cv_reference(y[train],x[train,],kind,5,order,ratios)
  write_grid(cv,file.path(out,paste0(kind,"_grid.csv")))
  write_stats(cv$refit,file.path(out,paste0(kind,"_fit.csv")))
  b <- cv$refit$values
  xb <- b[["screen_intercept"]]+drop(as.matrix(x)%*%b[paste0("screen_",vars)])
  stopifnot(max(abs(xb[train]-cv$refit$xb))<1e-12)
  rows[[paste0(kind,"_xb")]] <- xb
  rows[[paste0(kind,"_e")]] <- train_y-xb
  evaluation <- rbind(evaluation,evaluate(kind,xb))
  print(cv$grid[cv$best,])
}
print(evaluation)
exact <- function(x) ifelse(is.na(x),"",sprintf("%.17g",x))
write.csv(as.data.frame(lapply(rows,exact)),file.path(out,"rows.csv"),
          row.names=FALSE,quote=FALSE)
evaluation$rmse <- exact(evaluation$rmse)
evaluation$mae <- exact(evaluation$mae)
write.csv(evaluation,file.path(out,"evaluation.csv"),row.names=FALSE,quote=FALSE)

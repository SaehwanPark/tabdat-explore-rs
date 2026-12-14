# Run after prepare.sh. Parse the original file separately using the
# fixed source order documented in mom_to_csv.awk.
options(digits=17)
source <- commandArgs(trailingOnly=TRUE)[1]
d <- read.table(source,col.names=c("lnhr","lnwg","kids","ageh","agesq","disab","id","year"))
stopifnot(nrow(d)==5320L,ncol(d)==8L,all(complete.cases(d)),
          all(table(d$id)==10L),all(table(d$year)==532L),
          !anyDuplicated(d[c("id","year")]))
variables <- c("lnhr","lnwg")
group_mean <- as.data.frame(lapply(d[variables],function(v) ave(v,d$id,FUN=mean)))
within <- d[variables]-group_mean
by_person <- unique(cbind(id=d$id,group_mean))
stopifnot(nrow(by_person)==532L)
fe <- lm(lnhr ~ lnwg + factor(id),data=d)
be <- lm(lnhr ~ lnwg,data=by_person)
demeaned <- lm(lnhr ~ 0+lnwg, data=within)
stopifnot(abs(coef(fe)[["lnwg"]]-coef(demeaned)[["lnwg"]]) < 1e-11)
report <- data.frame(estimator=c("fe","be"),
  slope=c(coef(fe)[["lnwg"]],coef(be)[["lnwg"]]),
  standard_error=c(summary(fe)$coef["lnwg",2],summary(be)$coef["lnwg",2]))
print(report)
write.csv(report,"panel_fit_reference.csv",row.names=FALSE,quote=FALSE)
names(group_mean) <- paste0(variables,"_between")
names(within) <- paste0(variables,"_within")
write.csv(cbind(source_row=seq_len(nrow(d)),d,within,group_mean),
          "panel_reference.csv",row.names=FALSE,quote=FALSE)

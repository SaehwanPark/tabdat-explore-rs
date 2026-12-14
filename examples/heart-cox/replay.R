source(file.path(dirname(sub("^--file=", "", grep("^--file=",commandArgs(),value=TRUE)[1])), "reference.R"))
d <- survival::heart
d$transplant <- as.integer(as.character(d$transplant))
stopifnot(nrow(d)==172, length(unique(d$id))==103, sum(d$event)==75,
  sum(d$stop-d$start)==31954,all(d$transplant %in% 0:1))
for(g in split(d,d$id)) {
  stopifnot(g$start[1]==0,all(head(g$stop,-1)==tail(g$start,-1)),
    all(head(g$event,-1)==0))
}
reference(d,c("age","year","surgery","transplant"))

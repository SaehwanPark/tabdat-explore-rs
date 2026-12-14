# Development check. Reconstruct the two assignment models from raw records.
args <- commandArgs(TRUE)
stopifnot(length(args)==2)
out <- args[2]
options(digits=17)
x <- read.table(args[1],col.names=c("treat","age","educ","black","hisp","marr",
                                   "re74","re75","re78","u74_source","u75_source"))
x <- transform(x, source_row=seq_len(nrow(x)),u74=as.integer(re74==0),u75=as.integer(re75==0),
  nodegree=as.integer(educ<12),assigned=treat,age_s=age/10,educ_s=educ/10,
  re74_s=re74/10000,re75_s=re75/10000,printed_u74=u74_source,printed_u75=u75_source,
  corrected_u74=as.integer(re74==0),corrected_u75=as.integer(re75==0))
stopifnot(nrow(x)==2675,sum(x$treat)==185,x$u74==x$u75_source,x$u75==x$u74_source)
x <- transform(x,age_s2=age_s^2,educ_s2=educ_s^2,re74_s2=re74_s^2,re75_s2=re75_s^2)
save_csv <- function(data,name) {
  write.csv(data,file.path(out,paste0(name,".csv")),quote=FALSE,row.names=FALSE,na="")
}
vars <- c("age","educ","nodegree","black","hisp","marr","printed_u74","printed_u75",
          "corrected_u74","corrected_u75","re74","re75","re78","assigned")
means <- lapply(1:0,function(g) {
  a <- x[x$treat==g,vars]
  data.frame(treat=g,people=nrow(a),as.list(colMeans(a)))
})
save_csv(do.call(rbind,means),"group_means")

# Reproduce the specified centered rank windows with weighted QR.
smooth <- function(s,y) {
  ord <- order(s,seq_along(s))
  n <- length(s)
  k <- floor((n*0.5-0.5)/2)
  vapply(seq_along(s),function(i) {
    r <- match(i,ord)
    a <- ord[max(1,r-k):min(n,r+k)]
    dx <- s[a]-s[i]
    if (max(abs(dx))==0) return(mean(y[a]))
    z <- dx/max(abs(dx))
    weights <- (1-(abs(z)/1.0001)^3)^3
    lm.wfit(cbind(1,z),y[a],weights)$coefficients[1]
  },numeric(1))
}
for (model in c("original","corrected")) {
  x$interaction <- x$black * if(model=="original") x$u74_source else x$u74
  fit <- glm(treat~age_s+age_s2+educ_s+educ_s2+marr+nodegree+black+hisp+
             re74_s+re75_s+re74_s2+re75_s2+interaction,data=x,family=binomial(),
             control=glm.control(epsilon=1e-13,maxit=100))
  stopifnot(fit$converged,fit$rank==14)
  p <- fitted(fit)
  X <- model.matrix(fit)
  V <- solve(crossprod(X,X*(p*(1-p))))
  est <- coef(fit)
  se <- sqrt(diag(V))
  tab <- data.frame(term=names(est),value=est,standard_error=se,statistic=est/se,
    p_value=2*pnorm(-abs(est/se)),confidence_lower=est-qnorm(.975)*se,
    confidence_upper=est+qnorm(.975)*se)
  save_csv(tab,paste0(model,"_fit"))
  save_csv(V,paste0(model,"_cov"))
  low <- max(tapply(p,x$treat,min))
  high <- min(tapply(p,x$treat,max))
  o <- p >= low & p <= high
  save_csv(data.frame(source_row=x$source_row,score=p,in_overlap=o,lower=low,upper=high),
           paste0(model,"_scores"))
  for (g in 0:1) {
    i <- o & x$treat==g
    y <- x$re78[i]
    d <- data.frame(source_row=x$source_row[i],score=p[i],re78=y,
                    visible=ifelse(y<20000,y,NA),trend=smooth(p[i],y))
    save_csv(d,paste0(model,if (g==0) "_comparison" else "_treated"))
  }
}

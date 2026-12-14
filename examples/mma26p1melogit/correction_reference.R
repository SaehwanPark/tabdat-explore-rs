args <- commandArgs(TRUE)
stopifnot(length(args)==2)
script <- sub("^--file=","",grep("^--file=",commandArgs(),value=TRUE)[1])
source(file.path(dirname(script),"../../crates/tabdat-stats/tests/fixtures/eiv_logit/reference.R"))
draws <- read.csv(gzfile(args[1]))
stopifnot(nrow(draws)==1000)
out <- args[2]
dir.create(out,recursive=TRUE,showWarnings=FALSE)
z <- qnorm(draws$noise_u)
u <- draws$response_u
y <- as.integer(1+2*draws$latent+qlogis(u)>0)
sample <- data.frame(id=draws$row,event=y)
ratio <- c(0,0.04,0.25,1,4,9)
keys <- c("w0","w004","w025","w1","w4","w9")
# Direct truncated Gaussian probabilities. Optimize the two limiting
# threshold models separately in R, without the native log subtraction.
limit <- function(w,sd){
  if (sd==0) return(NA_real_)
  bounds <- pnorm(1,w,sd)-pnorm(0,w,sd)
  log_mass <- function(t,up){
    high <- (pnorm(t,w,sd,lower.tail=FALSE)-pnorm(1,w,sd,lower.tail=FALSE))/bounds
    low <- (pnorm(t,w,sd)-pnorm(0,w,sd))/bounds
    log_event <- if (up) log(high) else log(low)
    log_nonevent <- if (up) log(low) else log(high)
    sum(ifelse(y==1,log_event,log_nonevent))
  }
  max(sapply(c(TRUE,FALSE),function(up) optimize(log_mass,c(0,1),up=up,maximum=TRUE,tol=1e-10)$objective))
}
ordinary_stats <- list()
for (j in seq_along(ratio)){
  k <- keys[j]
  w <- draws$latent+sqrt(ratio[j]/12)*z
  sample[[k]] <- w
  ordinary <- glm(y~w,family=binomial(),control=glm.control(epsilon=1e-13))
  ordinary_stats[[k]] <- c(ratio=ratio[j],intercept=unname(coef(ordinary)[1]),slope=unname(coef(ordinary)[2]),
                          ll=as.numeric(logLik(ordinary)),limit=limit(w,sqrt(ratio[j]/12)))
  if (j==4) sample$naive_pr <- fitted(ordinary)
  fit <- reference_me(y,w,ratio[j],panels=2048L)
  save_reference(fit,file.path(out,k))
  cat(k,sum(y),sprintf("%.8f",c(coef(ordinary)[2],fit$fit[c("b","se1","ll")])),"\n")
  if (j==4){
    robust <- reference_me(y,w,ratio[j],TRUE,panels=2048L)
    save_reference(robust,file.path(out,"robust"))
  }
}
stats <- do.call(rbind,ordinary_stats)
write.csv(as.data.frame(lapply(as.data.frame(stats),function(v)sprintf("%.17g",v))),
          file.path(out,"ordinary.csv"),row.names=FALSE,quote=FALSE)
write.csv(as.data.frame(lapply(sample,function(v)sprintf("%.17g",v))),file.path(out,"rows.csv"),row.names=FALSE,quote=FALSE)

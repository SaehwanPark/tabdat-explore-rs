# Independent fits on the validated simulated data. Reconstruct the
# published logit iterations separately from final Fisher inference.
args <- commandArgs(TRUE)
stopifnot(length(args)==2)
d <- read.csv(args[1])
stopifnot(nrow(d)==4000)
out <- args[2]
stats <- list()
predictions <- list()
traces <- list()
for (id in 1:4) {
  a <- d[d$case_id==id,]
  stopifnot(all(a$source_row==1:1000))
  for (method in c("linear","logit")) for (design in c("full","observed","filled")) {
    binary <- method=="logit"
    cols <- switch(design,full=c("x1","x2"),observed=paste0(method,"_x",1:2),
                   filled=paste0(method,"_fill",1:2))
    case <- paste(id,method,design,sep="_")
    data <- data.frame(y=if(binary) a$event else a$y,x1=a[[cols[1]]],x2=a[[cols[2]]])
    i <- which(complete.cases(data))
    sample <- data[i,]
    if (binary) {
      fit <- glm(y~x1+x2,family=binomial(),data=sample,
                 control=glm.control(epsilon=1e-13,maxit=100))
      stopifnot(fit$converged)
      X <- model.matrix(fit)
      y <- sample$y
      p <- fitted(fit)
      V <- solve(crossprod(X,X*(p*(1-p))))
      quality <- 1-fit$deviance/fit$null.deviance
      crit <- qnorm(.975)
      # Start at the constant-only fit. For each update retain both the
      # information used to take it and the coefficient vector it produces.
      b <- c(qlogis(mean(y)),0,0)
      for (iteration in 0:5) {
        p0 <- plogis(drop(X%*%b))
        W <- solve(crossprod(X,X*(p0*(1-p0))))
        ll <- sum(dbinom(y,1,p0,log=TRUE))
        b <- b+drop(W%*%crossprod(X,y-p0))
        s <- sqrt(diag(W))
        traces[[paste(case,iteration)]] <- data.frame(case,iteration,ll,term=0:2,
          value=b,standard_error=s,statistic=b/s,p_value=2*pnorm(-abs(b/s)),
          lower=b-crit*s,upper=b+crit*s)
      }
    } else {
      fit <- lm(y~x1+x2,data=sample)
      V <- vcov(fit)
      quality <- summary(fit)$r.squared
      crit <- qt(.975,fit$df.residual)
    }
    stopifnot(fit$rank==3)
    b <- coef(fit)
    s <- sqrt(diag(V))
    z <- b/s
    pvalue <- if(binary) 2*pnorm(-abs(z)) else 2*pt(-abs(z),df=fit$df.residual)
    stats[[case]] <- data.frame(case,term=0:2,n=length(i),quality=quality,ll=as.numeric(logLik(fit)),
      value=b,standard_error=s,statistic=z,p_value=pvalue,lower=b-crit*s,upper=b+crit*s,
      v1=V[,1],v2=V[,2],v3=V[,3])
    predictions[[case]] <- data.frame(case,source_row=i,mu=fitted(fit))
  }
}
save_ref <- function(items,name) {
  write.csv(do.call(rbind,items),file.path(out,name),quote=FALSE,row.names=FALSE)
}
save_ref(stats,"fits.csv")
save_ref(predictions,"predictions.csv")
save_ref(traces,"traces.csv")

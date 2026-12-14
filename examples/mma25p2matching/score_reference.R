#!/usr/bin/env Rscript
# Independent, development-only reference. Read raw author data rather than the
# prepared CSV or fitted scores. Require a fresh output directory.
score_design <- function(path) {
  d <- read.table(path, col.names=c("treat", "age", "educ", "black", "hisp",
    "marr", "re74", "re75", "re78", "u74_source", "u75_source"))
  stopifnot(nrow(d)==2675, sum(d$treat)==185, all(is.finite(as.matrix(d))))
  transform(d, source_row=seq_len(nrow(d)),
    age_s=age/10, age_s2=age^2/100, educ_s=educ/10, educ_s2=educ^2/100,
    nodegree=as.integer(educ<12), re74_s=re74/1e4, re75_s=re75/1e4,
    re74_s2=re74^2/1e8, re75_s2=re75^2/1e8, u74=as.integer(re74==0),
    u75=as.integer(re75==0), u74hisp=(re74==0)*hisp, u74black=(re74==0)*black)
}

base_terms <- c("age_s","age_s2","educ_s","educ_s2","marr","nodegree","black",
  "hisp","re74_s","re75_s","re74_s2")
terms_by_model <- list(p02=c(base_terms,"u74","u75","u74hisp"),
  p99=c(base_terms,"re75_s2","u74black"))

fit_assignment <- function(d, vars, intercept=TRUE) {
  X <- as.matrix(d[vars])
  if (intercept) X <- cbind(intercept=1,X)
  t <- d$treat
  fit <- glm.fit(X, t, family=binomial(), intercept=intercept, control=glm.control(epsilon=1e-13, maxit=100))
  stopifnot(fit$converged, fit$rank==ncol(X))
  b <- fit$coefficients
  p <- plogis(drop(X %*% b))
  V <- solve(crossprod(X, X * (p*(1-p))))
  se <- sqrt(diag(V))
  z <- b/se
  ll <- sum(dbinom(t, 1, p, log=TRUE))
  ll0 <- sum(dbinom(t, 1, if (intercept) mean(t) else 0.5, log=TRUE))
  lr <- 2*(ll-ll0)
  list(p=p, fit=data.frame(observation_count=nrow(X), event_count=sum(t),
    log_likelihood=ll, null_log_likelihood=ll0, mcfadden_r_squared=1-ll/ll0,
    likelihood_ratio=lr, likelihood_ratio_df=length(vars),
    likelihood_ratio_p_value=pchisq(lr,length(vars),lower.tail=FALSE)),
    coefficients=data.frame(name=names(b), value=b, standard_error=se, statistic=z,
      p_value=2*pnorm(-abs(z)), confidence_lower=b-qnorm(0.975)*se,
      confidence_upper=b+qnorm(0.975)*se),
    covariance=data.frame(term=rownames(V),V))
}

comparison <- function(x,t,alpha) {
  c0 <- x[t==0]
  t1 <- x[t==1]
  ans <- data.frame(control_mean=mean(c0),treated_mean=mean(t1),
    difference=mean(t1)-mean(c0),status="missing_arm",standard_error=NA_real_,
    statistic=NA_real_,df=NA_integer_,p_value=NA_real_,rejected=NA_integer_)
  if (!length(c0) || !length(t1)) return(ans)
  if (min(length(c0),length(t1)) < 2) {
    ans$status <- "insufficient"
  } else if (var(c0)+var(t1)==0) {
    ans$status <- "no_within_variation"
  } else {
    test <- t.test(t1,c0,var.equal=TRUE)
    ans$status <- "tested"
    ans$standard_error <- test$stderr
    ans$statistic <- test$statistic
    ans$df <- test$parameter
    ans$p_value <- test$p.value
    ans$rejected <- as.integer(test$p.value < alpha)
  }
  ans
}

# Recompute all memberships with findInterval whenever a score split is needed.
stratify <- function(p,t,initial,common,alpha=0.005) {
  limits <- range(p[t==1])
  selected <- !common | (p>=limits[1] & p<=limits[2])
  edges <- (0:initial)/initial
  splits <- data.frame(lower=numeric(),upper=numeric(),midpoint=numeric(),p_value=numeric())
  repeat {
    id <- findInterval(p,edges,rightmost.closed=TRUE)
    id[!selected] <- NA_integer_
    groups <- split(seq_along(id),id)
    pv <- vapply(groups,function(i) comparison(p[i],t[i],alpha)$p_value,numeric(1))
    failures <- which(pv < alpha)
    if (!length(failures)) break
    j <- as.integer(names(failures)[1])
    mid <- mean(edges[j:(j+1)])
    splits <- rbind(splits,data.frame(lower=edges[j],upper=edges[j+1],
      midpoint=mid,p_value=pv[failures[1]]))
    edges <- sort(c(edges,mid))
    stopifnot(length(edges)<=513)
  }
  list(id=id,groups=groups,edges=edges,splits=splits)
}

write_balance <- function(d,out,specs,initial) {
  stopifnot(!file.exists(out),dir.create(out))
  save_table <- function(x,file) write.csv(x,file.path(out,paste0(file,".csv")),row.names=FALSE,na="")
  for (name in names(specs)) {
    vars <- specs[[name]]
    model <- fit_assignment(d,vars)
    p <- model$p
    t <- d$treat
    d[[name]] <- p
    for (part in c("fit","coefficients","covariance")) {
      save_table(model[[part]],paste(name,part,sep="_"))
    }
    for (common in c(TRUE,FALSE)) {
      prefix <- paste0(name,if(common) "_support_" else "_full_")
      groups <- stratify(p,t,initial[[name]],common)
      d[[paste0(prefix,"block")]] <- groups$id
      q <- sort(p[!is.na(groups$id)])
      z <- (q-mean(q))/sqrt(mean((q-mean(q))^2))
      pct <- c(1,5,10,25,50,75,90,95,99)
      summary <- c(treated_minimum=min(p[t==1]),treated_maximum=max(p[t==1]),
        final_intervals=length(groups$edges)-1,mean=mean(q),variance=var(q),
        standard_deviation=sd(q),skewness=mean(z^3),kurtosis=mean(z^4),
        setNames(quantile(q,pct/100,type=2),paste0("p",pct)),
        setNames(head(q,4),paste0("smallest",1:4)),setNames(tail(q,4),paste0("largest",1:4)))
      save_table(data.frame(field=names(summary),value=summary),paste0(prefix,"summary"))
      save_table(groups$splits,paste0(prefix,"splits"))
      tests <- lapply(groups$groups,function(i) {
        j <- groups$id[i[1]]
        measurements <- cbind(score=p[i],d[i,vars])
        rows <- do.call(rbind, lapply(measurements,comparison,t=t[i],alpha=0.005))
        data.frame(index=j,lower=max(groups$edges[j],if(common) min(q) else 0),
          upper=groups$edges[j+1],controls=sum(1-t[i]),treated=sum(t[i]),
          variable=names(measurements),rows,row.names=NULL)
      })
      save_table(do.call(rbind,tests),paste0(prefix,"tests"))
    }
  }
  save_table(d,"rows")
  invisible(d)
}

write_reference <- function(source,out) {
  write_balance(score_design(source),out,terms_by_model,c(p02=5,p99=200))
}

if (sys.nframe()==0) {
  args <- commandArgs(TRUE)
  if (length(args)!=2) stop("usage: Rscript score_reference.R nswpsid.da1 new-reference-directory")
  write_reference(args[1],args[2])
}

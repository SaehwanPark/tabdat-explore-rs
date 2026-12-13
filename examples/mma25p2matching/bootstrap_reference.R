#!/usr/bin/env Rscript
# Independent base-R reference for a supplied matrix of ordered IID row draws.
# Fisher steps with an explicit likelihood line search and final score check.
checked_logit <- function(X,y) {
  unit <- sqrt(colSums(X^2))
  Q <- sweep(X,2,unit,"/")
  b <- rep(0,ncol(Q))
  b[1] <- qlogis(mean(y))*unit[1]
  loglik <- function(b) {
    sign <- (1-2*y)*drop(Q%*%b)
    -sum(pmax(sign,0)+log1p(exp(-abs(sign))))
  }
  for (i in seq_len(160)) {
    eta <- drop(Q%*%b)
    p <- plogis(eta)
    v <- p*plogis(-eta)
    g <- crossprod(Q,y-p)
    step <- drop(solve(crossprod(Q,Q*v),g))
    if(max(abs(step))<1e-8 && max(abs(g))<1e-10) break
    h <- min(1, 10/max(abs(Q%*%step)))
    base <- loglik(b)
    while (loglik(b+h*step)<base-1e-11 && h>1e-12) h <- h/2
    if(h<=1e-12) break
    b <- b+h*step
  }
  stopifnot(max(abs(step))<1e-8,max(abs(g))<1e-10,qr(X)$rank==ncol(X))
  list(coefficients=b/unit,p=p,ll=loglik(b))
}

# Dense matrix operations for every treated-control candidate. Each position in
# a draw is a new person even when the underlying source person repeats.
compare_draw <- function(t,y,p,original,blocks,radii) {
  tr <- which(t==1)
  eligible <- function(score) {
    which(t==0 & score>=min(score[tr]) & score<=max(score[tr]))
  }
  co <- eligible(p)
  distance <- abs(outer(p[tr],p[co],"-"))
  summarize <- function(m,controls,raw=FALSE) {
    rows <- rowSums(m)>0
    links <- m[rows,,drop=FALSE]
    stopifnot(nrow(links)>0)
    individual <- drop((links/rowSums(links)) %*% y[controls])
    mt <- mean(y[tr[rows]])
    c(selected_treated=length(tr),selected_controls=length(controls),
      matched_treated=sum(rows),matched_controls=sum(colSums(links)>0),
      pairs=sum(links>0),equal_treated=mt-mean(individual),
      pair_frequency=if (raw) mt-weighted.mean(y[controls],colSums(links)) else NA_real_)
  }
  methods <- list(nearest=summarize(distance==apply(distance,1,min),co))
  for (j in radii) {
    methods[[paste0("r",j)]] <- summarize(distance < 10^(-j),co,TRUE)
  }
  methods$kernel <- summarize(dnorm(distance,sd=0.06),co)
  if (!is.null(blocks)) {
    # Recompute the treated limits on the sampled original probabilities.
    # Carry the original grid assignment on each sampled copy.
    eligible_fixed <- eligible(original)
    M <- outer(blocks[tr],blocks[eligible_fixed],"==")
    methods$strata <- summarize(M,eligible_fixed)
  }
  do.call(rbind,methods)
}

reference_draws <- function(model,d,vars,draws,out,initial,radii) {
  X <- cbind(intercept=1,as.matrix(d[vars]))
  baseline <- fit_assignment(d,vars)
  blocks <- if (!is.null(initial)) stratify(baseline$p,d$treat,initial,FALSE)$id else NULL
  write.csv(data.frame(source_row=seq_len(nrow(d)),probability=baseline$p,
    block=if(is.null(blocks)) NA_integer_ else blocks),
    file.path(out,paste0(model,"_original.csv")),row.names=FALSE,na="")
  estimates <- list()
  comparisons <- list()
  for (j in seq_len(ncol(draws))) {
    i <- draws[,j]
    t <- d$treat[i]
    fit <- checked_logit(X[i,,drop=FALSE],t)
    measurements <- compare_draw(t,d$re78[i],fit$p,baseline$p[i],blocks[i],radii)
    estimates[[j]] <- c(replicate=j-1,log_likelihood=fit$ll,fit$coefficients)
    comparisons[[j]] <- data.frame(replicate=j-1,method=rownames(measurements),measurements,row.names=NULL)
  }
  summary <- do.call(rbind,comparisons)
  write.csv(do.call(rbind,estimates),file.path(out,paste0(model,"_fits.csv")),row.names=FALSE)
  write.csv(summary,file.path(out,paste0(model,"_matches.csv")),row.names=FALSE,na="")
  print(model)
  print(aggregate(equal_treated~method,summary[summary$replicate>0,],sd))
}

ordered_draws <- function(d,path,out) {
  draws <- scan(path,quiet=TRUE,what=integer())
  stopifnot(length(draws)==200*nrow(d),min(draws)>=1,max(draws)<=nrow(d))
  draws <- cbind(seq_len(nrow(d)),matrix(draws,nrow=nrow(d)))
  stopifnot(!file.exists(out),dir.create(out))
  draws
}

if (sys.nframe()==0) {
  args <- commandArgs(TRUE)
  if (length(args)!=3) stop("usage: Rscript bootstrap_reference.R nswpsid.da1 draws.txt reference")
  file <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE)[1])
  source(file.path(dirname(normalizePath(file)),"score_reference.R"))
  d <- score_design(args[1])
  out <- args[3]
  draws <- ordered_draws(d,args[2],out)
  terms_by_model$p02extra <- c(terms_by_model$p02,"re75_s2")
  for (name in c("p02","p02extra","p99")) {
    initial <- switch(name,p02=5,p99=200,NULL)
    reference_draws(name,d,terms_by_model[[name]],draws,out,initial,3:5)
  }
}

#!/usr/bin/env Rscript
# Base R reference from source data. Construct dense treated-control weight
# matrices independently of the native row traversal and accumulation.
binary32 <- function(x) readBin(writeBin(x,raw(),size=4),"numeric",length(x),size=4)

check_method <- function(d,p,model,method,save_table,radius=NA_real_,grid=5,
    common=TRUE,fallback=FALSE,first=FALSE,prefix=NULL) {
  y <- d$re78
  t <- d$treat
  tr <- which(t==1)
  limits <- range(p[tr])
  co <- which(t==0 & (!common | (p>=limits[1] & p<=limits[2])))
  delta <- abs(outer(p[tr],p[co],"-"))
  distance <- apply(delta,1,min)
  raw <- method=="radius"
  stratified <- method=="strata"
  if (is.null(prefix)) prefix <- paste(model,if(raw) paste0("r",round(-log10(radius))) else method,sep="_")
  ids <- rep(NA_integer_,nrow(d))
  if (stratified) {
    full <- stratify(p,t,grid,FALSE)
    ids <- full$id
    save_table(full$splits,paste0(prefix,"_splits"))
    cells <- lapply(names(full$groups),function(key) {
      k <- as.integer(key)
      a <- y[tr[ids[tr]==k]]
      b <- y[co[ids[co]==k]]
      data.frame(index=k,lower=full$edges[k],upper=full$edges[k+1],
        treated=length(a),controls=length(b),treated_mean=mean(a),control_mean=mean(b),
        difference=mean(a)-mean(b),fixed_weight_se=sqrt(var(a)/length(a)+var(b)/length(b)))
    })
    cells <- do.call(rbind,cells)
    save_table(cells,paste0(prefix,"_blocks"))
  }
  A <- switch(method, nearest=delta==distance, radius=delta<radius,
    kernel=dnorm(delta,sd=0.06), strata=outer(ids[tr],ids[co],"=="))
  empty <- rowSums(A)==0
  choose <- if (method=="nearest") rep(TRUE,length(tr)) else fallback & empty
  if (fallback || first) {
    # Use the full distance matrix. Replace empty rows only, leaving all
    # partners of a nonempty radius intact, even if their scores are tied.
    minima <- delta==distance
    stopifnot(!fallback || raw, !first || fallback || method=="nearest")
    if (first) {
      winner <- apply(delta,1,which.min)
      A[choose,] <- FALSE
      A[cbind(which(choose),winner[choose])] <- TRUE
    } else {
      A[choose,] <- minima[choose,,drop=FALSE]
    }
  }
  participated <- rowSums(A)>0
  J <- colSums(A)>0
  u <- tr[participated]
  v <- co[J]
  nt <- length(u)
  nc <- length(v)
  stopifnot(nt>0,nc>0)
  A <- A[participated,,drop=FALSE]
  W <- A/rowSums(A)
  w <- colMeans(W)
  stopifnot(abs(sum(w)-1)<1e-12,all(abs(rowSums(W)-1)<1e-12))
  people <- data.frame(treated=t,status="outside_support",partners=0,weight=0,
    frequency_weight=if(raw) 0 else NA_real_,block=ids,nearest_gap=NA_real_,
    control_mean=NA_real_,control_indices="")
  if (fallback) {
    people$nearest_fallback <- NA_integer_
    people$nearest_fallback[tr] <- as.integer(empty)
  }
  if (fallback || first) {
    people$nearest_candidates <- NA_integer_
    people$nearest_candidates[tr[choose]] <- rowSums(minima)[choose]
  }
  people$status[c(tr,co)] <- "unmatched"
  people$status[c(u,v)] <- "matched"
  people$partners[u] <- rowSums(A>0)
  people$partners[co] <- colSums(A>0)
  people$weight[u] <- 1/nt
  people$weight[co] <- w
  if (!stratified) people$nearest_gap[tr] <- distance
  people$control_mean[u] <- drop(W %*% y[co])
  if (raw || method=="nearest") {
    people$control_indices[u] <- apply(A,1,function(a) paste(co[a>0]-1,collapse=" "))
  }
  # Diagnostic only. A true two-sided nearest tie could depend on the
  # historical random choice. Check for this separately from same-score ties.
  if (method=="nearest") {
    stopifnot(all(apply(A,1,function(a) length(unique(p[co[a>0]]))==1)))
  }
  if (raw) {
    frequency <- colSums(A)
    people$frequency_weight[u] <- 1/nt
    people$frequency_weight[co] <- frequency/sum(frequency)
  }
  save_table(people,paste0(prefix,"_units"))
  contrast <- function(w,law) {
    control <- if(law=="equal_treated") mean(people$control_mean[u]) else weighted.mean(y[co],w)
    difference <- mean(y[u])-control
    variance <- switch(method,
      kernel=NA_real_,
      strata=with(subset(cells,treated>0 & controls>0),sum((treated/nt*fixed_weight_se)^2)),
      var(y[u])/nt + sum(w^2)*var(y[v]))
    se <- sqrt(variance)
    result <- data.frame(model=model,method=method,radius=radius,prefix=prefix,law=law,
      treated_minimum=limits[1],treated_maximum=limits[2],
      selected_treated=length(tr),selected_controls=length(co),matched_treated=nt,
      matched_controls=nc,pairs=sum(A>0),treated_mean=mean(y[u]),control_mean=control,
      difference=difference,effective_controls=1/sum(w^2),largest_control_share=max(w),
      fixed_weight_se=se,difference_over_se=difference/se,
      float_difference=NA_real_,float_se=NA_real_)
    if (law=="pair_frequency") {
      # Storage precision diagnostic only. Do not change scores, memberships
      # or the reference target to fit the logged display.
      f <- binary32(nt*frequency/sum(frequency))
      result$float_difference <- mean(binary32(y[u]))-weighted.mean(binary32(y[co]),f)
      result$float_se <- sqrt(var(binary32(y[u]))/nt+var(binary32(y[v]))*sum(binary32(f^2))/nt^2)
    }
    result
  }
  result <- contrast(w,"equal_treated")
  if (raw) result <- rbind(result,contrast(frequency/sum(frequency),"pair_frequency"))
  result
}

matching_reference <- function(d,out) {
  stopifnot(!file.exists(out),dir.create(out))
  save_table <- function(x,file) write.csv(x,file.path(out,paste0(file,".csv")),row.names=FALSE,na="")
  terms_by_model$p02extra <- c(terms_by_model$p02,"re75_s2")
  results <- list()
  for (model in c("p02","p02extra","p99")) {
    fit <- fit_assignment(d,terms_by_model[[model]])
    for (part in c("fit","coefficients","covariance")) {
      save_table(fit[[part]],paste(model,part,sep="_"))
    }
    p <- d[[model]] <- fit$p
    results[[length(results)+1]] <- check_method(d,p,model,"nearest",save_table)
    for (r in c(0.001,0.0001,0.00001)) results[[length(results)+1]] <- check_method(d,p,model,"radius",save_table,r)
    if (model!="p02extra") results[[length(results)+1]] <- check_method(d,p,model,"strata",save_table,grid=if(model=="p02") 5 else 200)
    results[[length(results)+1]] <- check_method(d,p,model,"kernel",save_table)
  }
  save_table(d,"rows")
  save_table(do.call(rbind,results),"contrasts")
  invisible(d)
}

if (sys.nframe()==0) {
  file <- sub("^--file=","",grep("^--file=",commandArgs(FALSE),value=TRUE)[1])
  source(file.path(dirname(normalizePath(file)),"score_reference.R"))
  args <- commandArgs(TRUE)
  if (length(args)!=2) stop("usage: Rscript matching_reference.R nswpsid.da1 new-reference-directory")
  matching_reference(score_design(args[1]),args[2])
}

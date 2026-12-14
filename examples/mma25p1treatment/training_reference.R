#!/usr/bin/env Rscript
# Independent QR fits, score sandwiches and saturated within-cell regressions.
args <- commandArgs(TRUE)
stopifnot(length(args) == 2)
raw <- file.path(args[1], "nswpsid.da1")
read <- function(name) read.csv(file.path(args[2], paste0(name, ".csv")), stringsAsFactors = FALSE)
d <- read.table(raw, col.names=c("treat","age","educ","black","hisp","marr","re74","re75","re78",
                                "u74_source","u75_source"))
d <- transform(d, source_row=seq_len(nrow(d)), nodegree=as.integer(educ<12), age_sq=age^2)
stopifnot(nrow(d) == 2675, sum(d$treat) == 185,
          d$u74_source == (d$re75 == 0), d$u75_source == (d$re74 == 0))
events <- lapply(readLines(file.path(args[2], "results.jsonl")), jsonlite::fromJSON, simplifyVector=FALSE)
get_results <- function(key) {
  lapply(Filter(function(e) e$result_type == key && e$schema_version == 1, events), "[[", "data")
}
fits <- get_results("RegressionResult")
logits <- get_results("BinaryLogitResult")
contrasts <- get_results("LincomResult")
models <- Filter(function(x) length(x$models) == 6L, get_results("EstimateTableResult"))
stopifnot(length(fits) == 25, length(logits) == 2, length(contrasts) == 6, length(models) == 1)
models <- models[[1]]$models
errors <- c()
near <- function(x, y, tol = 1e-9, relative = FALSE) {
  stopifnot(length(x) == length(y), all(is.finite(x)), all(is.finite(y)))
  delta <- abs(as.numeric(x) - as.numeric(y))
  scale <- if (relative) pmax(abs(as.numeric(y)), .Machine$double.xmin) else pmax(abs(as.numeric(y)), 1)
  if (any(delta > tol*scale)) {
    j <- which.max(delta/scale)
    stop(sprintf("%s differs at %d, %.17g vs %.17g, scaled error %g",
                 deparse(substitute(x))[1], j, x[j], y[j], delta[j]/scale[j]))
  }
  errors <<- c(errors, delta/scale)
}
get_column <- function(rows, name) vapply(rows, "[[", numeric(1), name)
cov_matrix <- function(model) do.call(rbind, lapply(model$covariance_matrix, unlist))

wide <- read("treatment_predictions")
long <- read("paired_predictions")
stopifnot(nrow(wide)==2675, nrow(long)==5350, wide$source_row==d$source_row,
          long$source_row==rep(d$source_row, each=2), long$post==rep(0:1,nrow(d)),
          long$treat==rep(d$treat, each=2), long$interaction==long$treat*long$post,
          long$earnings==as.vector(t(cbind(d$re75,d$re78))))
for (s in setdiff(names(wide), c("unadjusted_mean", "adjusted_mean"))) stopifnot(wide[[s]]==d[[s]])

a <- lm(re78~treat, d)
b <- lm(re78~treat+age+age_sq+educ+nodegree+black+hisp+re74+re75, d)
before <- lm(earnings~post, subset(long,treat==1))
did <- lm(earnings~interaction+treat+post, long)
near(wide$unadjusted_mean, fitted(a))
near(wide$adjusted_mean, fitted(b))
near(long$fitted_earnings, fitted(did))
targets <- list(a,b,before,did,before,did)
names(targets) <- c("unadjusted","adjusted","before_after","diff_in_diff","before_hc1","did_hc1")
for (i in seq_along(targets)) {
  reg <- targets[[i]]
  native <- fits[[i]]
  stored <- models[[c(1,2,5,6,3,4)[i]]]
  contrast <- contrasts[[i]]
  X <- model.matrix(reg)
  n <- nrow(X)
  p <- ncol(X)
  coef_names <- c("intercept", colnames(X)[-1])
  is_cluster <- i %in% c(3,4)
  df <- n-p
  # QR influence for the full-rank model, then sandwich over independent units.
  influence <- qr.Q(reg$qr) %*% t(solve(qr.R(reg$qr))) * residuals(reg)
  correction <- n/df
  if (is_cluster) {
    id <- if (i==3) long$source_row[long$treat==1] else long$source_row
    influence <- rowsum(influence, id)
    g <- nrow(influence)
    correction <- g/(g-1)*(n-1)/df
    df <- g-1
    stopifnot(stored$cluster_variable == "source_row", stored$cluster_count == g)
  }
  V <- correction * crossprod(influence)
  se <- sqrt(diag(V))
  stat <- coef(reg)/se
  prob <- 2*pt(-abs(stat), df)
  stopifnot(reg$rank == p, identical(reg$qr$pivot,seq_len(p)), native$observation_count==n,
            native$df_residual==n-p, native$sample$dropped_observations==if (i==3||i==5) 4980 else 0,
            native$covariance==if (is_cluster) "cluster(source_row)" else "robust",
            identical(unlist(native$covariance_parameter_names),coef_names),
            stored$name==names(targets)[i], stored$reference_distribution=="student_t",
            stored$inference_degrees_of_freedom==df, identical(native$coefficients,stored$coefficients),
            identical(native$covariance_matrix,stored$covariance_matrix))
  near(get_column(native$coefficients,"value"),coef(reg))
  near(cov_matrix(native),V)
  near(get_column(native$coefficients,"standard_error"),se)
  near(get_column(native$coefficients,"statistic"),stat)
  near(get_column(native$coefficients,"p_value"),prob,1e-7,TRUE)
  stopifnot(contrast$df_residual==df,contrast$ci_level==95,contrast$label==coef_names[2])
  near(c(contrast$estimate,contrast$standard_error,contrast$statistic,contrast$ci_lower,contrast$ci_upper),
       c(coef(reg)[2],se[2],stat[2],coef(reg)[2]+c(-1,1)*qt(.975,df)*se[2]))
  near(contrast$p_value,prob[2],1e-7,TRUE)
}
# Table 25.4 rounds the first three contrasts and all four row-HC1 SEs.
published <- contrasts[c(1,2,5,6)]
stopifnot(round(get_column(published,"estimate")) == c(-15205,218,4817,2327),
          round(get_column(published,"standard_error")) == c(656,768,625,749))

members <- read("training_members")
cells <- read("training_bins")
totals <- read("training_totals")
designs <- c("original","corrected")
stopifnot(nrow(members)==5350, members$coding==rep(designs,each=2675),
          nrow(cells)==20, cells$coding==rep(designs,each=10), cells$stratum==rep(1:10,2),
          identical(totals$coding, designs), all(is.na(totals$standard_error)))
control <- c("age","age_sq","educ","nodegree","black","hisp","re74","re75")
index <- 6
for (h in 1:2) {
  name <- designs[h]
  person <- subset(members,coding==name)
  strata <- subset(cells,coding==name)
  stopifnot(person$source_row==d$source_row, person$treat==d$treat, person$re78==d$re78)
  u74 <- if (h==1) d$u74_source else as.integer(d$re74==0)
  ds <- transform(d, A=age/10, E=educ/10, a74=re74/10000, a75=re75/10000, product=u74*black)
  assignment <- glm(treat~A+I(A^2)+E+I(E^2)+marr+nodegree+black+hisp+a74+a75+
                    I(a74^2)+I(a75^2)+product, data=ds, family=binomial(),
                    control=glm.control(epsilon=1e-13,maxit=100))
  ps <- fitted(assignment)
  X <- model.matrix(assignment)
  native <- logits[[h]]
  stopifnot(assignment$converged, assignment$rank==14, native$converged, native$event_count==185,
            identical(unlist(native$sample$retained_indices), 0:2674))
  near(person$score,ps,1e-7,TRUE)
  near(get_column(native$coefficients,"value"),coef(assignment))
  near(cov_matrix(native),solve(crossprod(X,X*(ps*(1-ps)))))
  bounds <- tapply(ps,d$treat,range)
  kept <- ps>=max(bounds[[1]][1],bounds[[2]][1]) & ps<=min(bounds[[1]][2],bounds[[2]][2])
  bin <- as.integer(cut(ps,breaks=0:10/10,right=TRUE))
  bin[!kept] <- NA_integer_
  stopifnot(as.logical(person$kept)==kept, identical(person$stratum,bin))
  g <- totals[h,]
  stopifnot(g$in_range_treated==sum(kept & d$treat==1), g$in_range_controls==sum(kept & d$treat==0))
  shocks <- rep(NA_real_,nrow(d))
  counts <- numeric(10)
  basic <- adjusted <- rep(NA_real_,10)
  for (j in 1:10) {
    ids <- which(bin==j)
    z <- d[ids,]
    s <- strata[j,]
    nt <- sum(z$treat)
    nc <- nrow(z)-nt
    mt <- mean(z$re78[z$treat==1])
    stopifnot(s$trainees==nt,s$comparisons==nc,nt>0)
    near(s$treated_mean,mt)
    if (nc==0) {
      stopifnot(h==2,j==9,s$status=="no_control",s$used==0,s$weight==0,
                is.na(s$control_mean),is.na(s$unadjusted),is.na(s$adjusted),is.na(s$residual_ss))
      next
    }
    index <- index+1
    # Include every requested control even when redundant. Require a rank
    # increase when treatment is added last, then fit the outcome directly.
    aux <- lm(reformulate(control,"treat"),z)
    outcome <- lm(reformulate(c(control,"treat"),"re78"),z)
    plain <- lm(re78~treat,z)
    stopifnot(outcome$rank==aux$rank+1, s$status=="supported", s$used==nt,
              fits[[index]]$df_residual==nrow(z)-aux$rank,
              fits[[index]]$observation_count==nrow(z))
    counts[j] <- nt
    shocks[ids] <- residuals(aux)
    basic[j] <- coef(plain)["treat"]
    adjusted[j] <- coef(outcome)["treat"]
    near(c(s$control_mean,s$unadjusted,s$adjusted,s$residual_ss),
         c(coef(plain)[1],basic[j],adjusted[j],deviance(aux)))
  }
  stopifnot(identical(is.na(person$residual_treat),is.na(shocks)),
            g$used_treated==sum(counts),g$unsupported_treated==g$in_range_treated-g$used_treated,
            g$supported_bins==sum(counts>0))
  near(na.omit(person$residual_treat),na.omit(shocks))
  near(strata$weight, counts/sum(counts))
  near(c(g$unadjusted,g$adjusted), c(weighted.mean(basic,counts,na.rm=TRUE),
                                     weighted.mean(adjusted,counts,na.rm=TRUE)))
}
stopifnot(index==25, round(totals$adjusted[1])==995, round(totals$unadjusted[2],4)==1562.7274)
# Re-read the companion log's ten printed within-bin estimates. Its earnings
# were stored as floats, so round the input to binary32 before comparing.
lines <- readLines(file.path(args[1],"mma25p1treatment.txt"))
record <- grep("^[0-9]+ estimate = ",lines,value=TRUE)
stopifnot(length(record)==10)
legacy <- as.numeric(sub(".*estimate = ([^ ]+).*","\\1",record))
y <- readBin(writeBin(d$re78,raw(),size=4),"numeric",nrow(d),size=4)
old <- sapply(1:10,function(j) {
  z <- which(bin==j)
  if (!any(d$treat[z]==0)) return(0)
  mean(y[z][d$treat[z]==1])-mean(y[z][d$treat[z]==0])
})
near(legacy,old,1e-10)
cat(R.version.string, length(errors), "comparisons, maximum scaled error",max(errors),"\n")
print(totals)

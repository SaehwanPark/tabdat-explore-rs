# Refit with final IRLS working weights before computing the survey variance.
# The manual weighted score calculation below is an additional check.
suppressPackageStartupMessages(library(survey))
write_ref <- function(file, data) {
  v <- as.data.frame(data)
  for (j in seq_along(v)) if (is.numeric(v[[j]])) v[[j]] <- ifelse(is.na(v[[j]]), "", sprintf("%.17g", v[[j]]))
  write.table(v,paste0(file,".csv"),sep=",",quote=FALSE,row.names=FALSE,na="")
}

reference <- function(original, domain, formula, link, key, variables, contrast, restrictions) {
  counts <- link == "poisson"
  family_spec <- if (counts) quasipoisson("log") else quasibinomial(link)
  model <- if (is.null(domain)) original else original[domain,]
  refit <- function(start=NULL) {
    svyglm(formula, design=model, family=family_spec, start=start,
      control=glm.control(epsilon=1e-14,maxit=60))
  }
  fit <- refit()
  for (i in 1:5) fit <- refit(coef(fit))
  b <- coef(fit)
  V <- vcov(fit)
  df <- degf(original)
  x <- model.matrix(fit)
  y <- model.response(model.frame(fit))
  weight <- weights(model)
  eta <- as.numeric(predict(fit,type="link",se.fit=FALSE))
  mu <- fitted(fit)
  derivative <- family_spec$mu.eta(eta)
  variance <- family_spec$variance(mu)
  score <- x * (weight*(y-mu)*derivative/variance)
  info <- crossprod(x,x * (weight*derivative^2/variance))
  effects <- score %*% solve(info)
  check <- svyrecvar(effects,model$cluster,model$strata,model$fpc)
  gap <- max(abs(V-check)/(1+abs(V)))
  stopifnot(fit$converged, gap < 2e-11, max(abs(colSums(score)))/sum(weight) < 1e-9)
  co <- summary(fit,df.resid=df)$coefficients
  ci <- confint(fit,ddf=df)
  names <- c("intercept", names(b)[-1])
  terms <- data.frame(name=names, value=b, se=co[,2], t=co[,3], p=co[,4],
    lower=ci[,1],upper=ci[,2],unname(V))
  if (link=="logit") terms <- cbind(terms,
    odds=exp(b),odds_se=exp(b)*co[,2],odds_lower=exp(ci[,1]),odds_upper=exp(ci[,2]))
  write_ref(paste0(key,"_terms"),terms)
  slope <- svycontrast(fit,contrast)
  est <- unname(coef(slope))
  se <- unname(SE(slope))
  critical <- qt(.975,df)
  wald <- function(ix) {
    W <- drop(crossprod(b[ix],solve(V[ix,ix,drop=FALSE],b[ix])))
    q <- length(ix)
    denom <- df-q+1
    Fstat <- W*denom/(q*df)
    c(W=W,F=Fstat,p=pf(Fstat,q,denom,lower.tail=FALSE),q=q,denom=denom)
  }
  logs <- if (counts) dpois(y,mu,log=TRUE) else dbinom(y,1,mu,log=TRUE)
  tests <- data.frame(n=nrow(original),population=sum(weights(original)),
    members=nrow(model),size=sum(weight),df,estimate=est,standard_error=se,statistic=est/se,
    p_value=2*pt(-abs(est/se),df),ci_lower=est-critical*se,ci_upper=est+critical*se,
    logscore=weighted.mean(logs,weight),
    t(wald(seq_along(b)[-1])),t(setNames(wald(restrictions),paste0("test_",c("W","F","p","q","denom")))))
  if (counts) {
    tests$mean_deviance <- weighted.mean(family_spec$dev.resids(y,mu,rep(1,length(y))),weight)
    tests$mean_squared_pearson <- weighted.mean((y-mu)^2/mu,weight)
  }
  write_ref(paste0(key,"_tests"),tests)
  ok <- complete.cases(variables[all.vars(formula)[-1]])
  pr <- predict(fit, newdata=variables[ok,,drop=FALSE], type="link", se.fit=TRUE)
  linear <- as.numeric(pr)
  ss <- as.numeric(SE(pr))
  inv <- family(fit)$linkinv
  delta <- family(fit)$mu.eta
  predicted <- data.frame(xb=linear,xb_se=ss,xb_lower=linear-critical*ss,
    xb_upper=linear+critical*ss,pr=inv(linear),pr_se=delta(linear)*ss,
    pr_lower=inv(linear-critical*ss),pr_upper=inv(linear+critical*ss))
  if (counts) names(predicted) <- sub("^pr","mu",names(predicted))
  out <- predicted[rep(NA_integer_,nrow(variables)),]
  out[ok,] <- predicted
  names(out) <- paste0(key,"_",names(out))
  cat(key, nrow(model), "design df", df, "variance gap", gap, "joint F", tests$F,"\n")
  out
}

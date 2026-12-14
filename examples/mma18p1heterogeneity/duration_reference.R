# Independent duration likelihoods. The code uses a QR basis, BFGS
# and numerical derivatives of the summed score for joint uncertainty.
read_durations <- function() {
  file <- "ema1996.dta"
  stopifnot(unname(tools::sha256sum(file))==
    "98ba2e5e033b4d2423a5fe1c8c0218e3aaf1898c63c4ab5a89910edda5427a29")
  d <- foreign::read.dta(file,convert.factors=FALSE)
  flags <- d[paste0("censor",1:4)]
  stopifnot(nrow(d)==3343,ncol(d)==43,all(complete.cases(d)),all(d$spell>0),
    all(colSums(flags)==c(1073,339,574,1255)),sum(rowSums(flags)==0)==102,
    sum(d$spell)==20887)
  d <- data.frame(source_row=seq_len(nrow(d)),d)
  d$rr_ui <- d$ui*d$reprate
  d$dr_ui <- d$ui*d$disrate
  d$log_spell <- log(d$spell)
  d
}
vars <- strsplit(paste("reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose",
  "stateur houshead married female child ychild nonwhite age schlt12 schgt12 smsa",
  "bluecoll mining constr transp trade fire services pubadmin year85 year87 year89",
  "midatl encen wncen southatl escen wscen mountain pacific")," ")[[1]]

duration_fit <- function(d,event,law="ig",shape=FALSE,null=FALSE) {
  y <- d[[event]]
  t <- d$spell
  w <- log(t)
  n <- length(y)
  X <- if (null) matrix(1,n,1,dimnames=list(NULL,"intercept")) else
    cbind(intercept=1,as.matrix(d[vars]))
  k <- ncol(X)
  q <- qr(X)
  stopifnot(q$rank==k,all(q$pivot==seq_len(k)))
  Z <- sqrt(n)*qr.Q(q)
  mixed <- law!="plain"
  terms <- c(colnames(X),if (shape) "lnshape",if (mixed)
    if (law=="ig") "lnfrailty" else "lnalpha")
  p <- length(terms)
  transform <- diag(p)
  transform[1:k,1:k] <- sqrt(n)*solve(qr.R(q))
  eta <- function(b) drop(Z%*%b[1:k])
  evaluate <- function(b,detail=FALSE) {
    a <- if (shape) exp(b[k+1]) else 1
    u <- eta(b)+a*w
    H <- exp(u)
    if (mixed) {
      v <- exp(b[p])
      if (law=="ig") {
        B <- sqrt(1+2*v*H)
        A <- 2*H/(1+B)
        elasticity <- v*H/B^2
      } else {
        B <- 1+v*H
        A <- log1p(v*H)/v
        elasticity <- v*H/B
      }
      v_score <- A-H/B-y*elasticity
    } else {
      B <- 1
      A <- H
      elasticity <- 0
    }
    index <- y*(1-elasticity)-H/B
    val <- y*(log(a)+u-log(B))-A
    grad <- c(drop(crossprod(Z,index)),if (shape) sum(y+index*a*w),if (mixed) sum(v_score))
    if (!detail) return(list(value=-sum(val),gradient=-grad))
    scores <- cbind(Z*index,if (shape) y+index*a*w,if (mixed) v_score)
    list(loglik=sum(val),score=scores,xb=eta(b),hazard=a*H/(B*t),cumulative=A,survival=exp(-A))
  }
  obj <- function(b) evaluate(b)$value
  gradient <- function(b) evaluate(b)$gradient
  # Two centered stencils, Richardson extrapolation and independent checks
  # of the log likelihood gradient in every coordinate.
  differences <- function(b,h,fun) {
    step <- diag(h,p)
    vapply(seq_len(p),function(j) (fun(b+step[,j])-fun(b-step[,j]))/(2*h),
      numeric(length(fun(b))))
  }
  deriv <- function(b,fun) (4*differences(b,5e-5,fun)-differences(b,1e-4,fun))/3
  start <- coef(glm.fit(Z,y,family=poisson(),offset=w))
  initial <- c(start,if (shape) 0,if (mixed) log(.5))
  stopifnot(max(abs(deriv(initial,obj)-gradient(initial)))<2e-6)
  fit <- optim(initial,function(b) obj(b)/n,function(b) gradient(b)/n,
    method="BFGS",control=list(maxit=2000,reltol=1e-13))
  stopifnot(fit$convergence==0)
  b <- fit$par
  for (iteration in 1:4) {
    J <- deriv(b,gradient)
    step <- solve(J,gradient(b))
    b <- b-step
    if (max(abs(step))<1e-12) break
  }
  J <- deriv(b,gradient)
  stopifnot(max(abs(gradient(b)))<1e-7,max(abs(J-t(J)))<1e-5,
    min(eigen((J+t(J))/2,symmetric=TRUE)$values)>0)
  detail <- evaluate(b,TRUE)
  B <- solve((J+t(J))/2)
  infl <- detail$score%*%B%*%t(transform)
  V <- n/(n-1)*crossprod(infl)
  estimates <- setNames(drop(transform%*%b),terms)
  list(b=estimates,model=transform%*%B%*%t(transform),V=V,se=sqrt(diag(V)),
    pred=detail,ll=detail$loglik,density=detail$loglik-sum(y*w))
}
check_close <- function(a,b,tol=1e-8) {
  stopifnot(is.numeric(a),is.numeric(b),length(a)>0,length(a)==length(b),
    identical(dim(a),dim(b)),all(is.finite(a)),all(is.finite(b)))
  if (any(abs(a-b)>tol)) {
    stop("maximum absolute error ",max(abs(a-b))," comparing ",deparse(substitute(a)))
  }
}
check_positions <- function(d,file) {
  stopifnot(nrow(d)==nrow(file),identical(names(file)[seq_along(d)],names(d)))
  for (f in names(d)) {
    if (all(d[[f]]==floor(d[[f]]))) check_close(file[[f]],d[[f]],0)
    else check_close(file[[f]],d[[f]],5e-16*pmax(1,abs(d[[f]])))
  }
}
coef_field <- function(m,field) vapply(m$coefficients,"[[",0,field)
check_fit <- function(m,d,event,law="ig",shape=FALSE) {
  fit <- duration_fit(d,event,law,shape)
  null <- duration_fit(d,event,law,shape,TRUE)
  n <- nrow(d)
  ix <- seq_len(length(vars)+1)
  stopifnot(isTRUE(m$converged),identical(m$observation_count,n),isTRUE(m$include_intercept),
    identical(m$predictors,vars),identical(m$sample$retained_indices,seq_len(n)-1L),
    identical(m$sample$dropped_observations,0L),identical(m$sample$total_observations,n),
    identical(vapply(m$coefficients,"[[","","name"),names(fit$b)[ix]),
    identical(m$covariance_parameter_names,names(fit$b)),
    is.null(m$likelihood_ratio_p_value),identical(m$likelihood_ratio_df,40L),
    identical(m$omnibus_wald$degrees_of_freedom,40L))
  check_close(m$covariance_matrix,fit$V)
  check_close(coef_field(m,"value"),fit$b[ix])
  check_close(coef_field(m,"standard_error"),fit$se[ix])
  stat <- fit$b[ix]/fit$se[ix]
  check_close(coef_field(m,"statistic"),stat)
  tail_p <- 2*pnorm(-abs(stat))
  check_close(coef_field(m,"p_value"),tail_p,tail_p*1e-7)
  z <- qnorm(.975)
  check_close(coef_field(m,"confidence_lower"),fit$b[ix]-z*fit$se[ix])
  check_close(coef_field(m,"confidence_upper"),fit$b[ix]+z*fit$se[ix])
  slopes <- ix[-1]
  W <- drop(crossprod(fit$b[slopes],solve(fit$V[slopes,slopes],fit$b[slopes])))
  check_close(m$omnibus_wald$statistic,W,1e-6)
  pw <- pchisq(W,40,lower.tail=FALSE)
  check_close(m$omnibus_wald$p_value,pw,pw*1e-7)
  check_close(m$likelihood_ratio,2*(fit$ll-null$ll))
  if (law=="gamma") {
    stopifnot(identical(m$covariance,"robust_sandwich_n_over_n_minus_1"))
    check_close(m$log_likelihood,fit$ll)
    check_close(m$null_log_likelihood,null$ll)
    check_close(m$null_alpha,exp(null$b["lnalpha"]))
    a <- m$dispersion
    check_close(c(a$alpha,a$alpha_standard_error,a$alpha_confidence_lower,a$alpha_confidence_upper),
      exp(fit$b["lnalpha"])*c(1,fit$se[42],exp(c(-1,1)*z*fit$se[42])))
  } else {
    stopifnot(identical(m$failure_variable,event),identical(m$time_variable,"spell"),
      identical(m$failure_count,as.integer(sum(d[[event]]))),
      identical(m$censored_count,as.integer(n-sum(d[[event]]))),isTRUE(m$robust),
      identical(m$covariance,if (!shape && law=="plain")
        "robust_score_sandwich" else "robust_full_joint_observed_information_score_sandwich"))
    check_close(m$covariance_correction,n/(n-1),1e-14)
    check_close(m$log_likelihood,fit$density)
    check_close(m$null_log_likelihood,null$density)
    check_close(m$normalized_log_likelihood,fit$ll)
    check_close(m$null_normalized_log_likelihood,null$ll)
    if (shape) {
      a <- m$shape
      check_close(c(a$value,a$standard_error,a$confidence_lower,a$confidence_upper),
        exp(fit$b["lnshape"])*c(1,fit$se[42],exp(c(-1,1)*z*fit$se[42])))
      check_close(c(a$log_value,a$log_standard_error),c(fit$b["lnshape"],fit$se[42]))
    }
    if (law=="ig") {
      stopifnot(identical(m$frailty,"inverse_gaussian_unshared_mean_one"),
        identical(m$prediction_labels$hazard,"marginal_population_hazard"))
      v <- m$inverse_gaussian_frailty
      se <- tail(fit$se,1)
      check_close(c(v$variance,v$standard_error,v$confidence_lower,v$confidence_upper),
        exp(fit$b["lnfrailty"])*c(1,se,exp(c(-1,1)*z*se)))
      check_close(c(v$log_variance,v$log_standard_error),c(fit$b["lnfrailty"],se))
      check_close(v$null_variance,exp(null$b["lnfrailty"]))
    }
  }
  cat(event,law,if (shape) "Weibull" else "exponential","log-time likelihood",fit$ll,
    "maximum covariance error",max(abs(m$covariance_matrix-fit$V)),"\n")
  fit
}

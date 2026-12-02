# Independent exponential PH likelihood with mean-one gamma frailty.
# Usage: Rscript exponential_gamma_reference.R duration.csv NEW_DIRECTORY [DTA_or_-]
args <- commandArgs(TRUE)
stopifnot(length(args) %in% 2:3, !file.exists(args[2]))

library(survival)
if (length(args) == 3 && args[3] != "-") {
  library(foreign)
  raw <- read.dta(args[3], convert.factors = FALSE)
  raw <- data.frame(source_row = seq_len(nrow(raw)), raw, check.names = FALSE)
} else {
  raw <- read.csv(args[1], check.names = FALSE)
}

predictors <- strsplit(paste(
  "reprate disrate ui rr_ui dr_ui logwage tenure slack abolpos explose",
  "stateur houshead married female child ychild nonwhite age schlt12 schgt12",
  "smsa bluecoll mining constr transp trade fire services pubadmin year85",
  "year87 year89 midatl encen wncen southatl escen wscen mountain pacific"
), " ")[[1]]

d <- raw
d$rr_ui <- d$reprate * d$ui
d$dr_ui <- d$disrate * d$ui
D <- d$censor1
stopifnot(
  nrow(d) > 42,
  all(is.finite(as.matrix(d))),
  all(d$spell > 0),
  all(as.matrix(d[paste0("censor", 1:4)]) %in% c(0, 1)),
  all(rowSums(d[paste0("censor", 1:4)]) <= 1),
  sum(D) > 0,
  all(d$ui %in% c(0, 1)),
  !anyDuplicated(d$source_row)
)

response <- "Surv(spell,censor1)"
full_formula <- reformulate(predictors, response)
X <- model.matrix(full_formula, d)
lnt <- log(d$spell)
n <- nrow(X)
k <- ncol(X)

# If H=t*exp(x'b), the gamma Laplace transform gives
# S(t)=(1+alpha*H)^(-1/alpha), where alpha is the frailty variance.
# The likelihood here is normalized by adding event*log(t); this is the
# duration-density likelihood with its deterministic event-time term removed.
parts <- function(parameters, design) {
  k <- ncol(design)
  log_variance <- parameters[k + 1]
  variance <- exp(log_variance)
  eta <- drop(design %*% parameters[seq_len(k)])
  H <- exp(eta + lnt)
  z <- variance * H
  radius <- 1 + z
  log_radius <- log1p(z)
  marginal_cumhaz <- log_radius / variance
  log_likelihood <- D * (log(H) - log_radius) - marginal_cumhaz
  index_score <- (D - H) / radius
  variance_score <- (log_radius - z / radius) / variance - D * z / radius
  list(
    value = sum(log_likelihood),
    scores = cbind(design * index_score, variance_score),
    xb = eta,
    conditional_cumhaz = H,
    marginal_cumhaz = marginal_cumhaz,
    marginal_hazard = exp(eta) / radius
  )
}

parameter_scales <- function(design) {
  c(1 / sqrt(colMeans(design^2)), 1)
}

# Richardson extrapolation makes the numerical Jacobian stable enough for the
# 42-parameter joint information matrix while remaining independent of native
# derivatives.
jacobian <- function(fn, parameters, scales) {
  p <- length(parameters)
  jac <- matrix(0, length(fn(parameters)), p)
  for (j in seq_len(p)) {
    delta <- numeric(p)
    delta[j] <- 1e-3 * max(scales[j], abs(parameters[j]))
    central <- function(fraction) {
      step <- fraction * delta
      (fn(parameters + step) - fn(parameters - step)) / (2 * step[j])
    }
    coarse <- central(1)
    middle <- central(1 / 2)
    fine <- central(1 / 4)
    jac[, j] <- (16 * (4 * fine - middle) - (4 * middle - coarse)) / 45
  }
  jac
}

observed_information <- function(parameters, design, scales) {
  information <- -jacobian(
    function(z) colSums(parts(z, design)$scores), parameters, scales
  )
  (information + t(information)) / 2
}

fit_ml <- function(formula, design) {
  ordinary <- survreg(
    formula, d, dist = "exponential",
    control = survreg.control(maxiter = 100, rel.tolerance = 1e-12)
  )
  start <- c(-coef(ordinary), 0)
  scales <- parameter_scales(design)
  objective <- function(z) {
    value <- parts(z, design)$value
    if (is.finite(value)) -value else Inf
  }
  gradient <- function(z) -colSums(parts(z, design)$scores)
  initial <- optim(
    start, objective, gradient, method = "BFGS",
    control = list(maxit = 2500, reltol = 1e-13, parscale = scales)
  )
  stopifnot(initial$convergence == 0, all(is.finite(initial$par)))
  parameters <- unname(initial$par)

  # Polish the BFGS result with safeguarded Newton steps on the Richardson
  # observed information. This also resolves the last digits of alpha.
  for (iteration in seq_len(8)) {
    score <- -gradient(parameters)
    step <- solve(observed_information(parameters, design, scales), score)
    if (max(abs(step)) < 1e-12) {
      break
    }
    value <- objective(parameters)
    slack <- 64 * .Machine$double.eps * (1 + abs(value))
    fraction <- 1
    repeat {
      candidate <- parameters + fraction * step
      if (objective(candidate) <= value + slack) {
        break
      }
      fraction <- fraction / 2
      stopifnot(fraction >= 2^-20)
    }
    parameters <- candidate
  }
  stopifnot(max(abs(gradient(parameters) * scales)) < 1e-7)
  parameters
}

parameters <- fit_ml(full_formula, X)
null_design <- matrix(1, n, 1)
null_parameters <- fit_ml(as.formula(paste(response, "~ 1")), null_design)
fit <- parts(parameters, X)
null <- parts(null_parameters, null_design)
scales <- parameter_scales(X)
information <- observed_information(parameters, X, scales)
bread <- chol2inv(chol(information))
correction <- n / (n - 1)
sandwich <- crossprod(fit$scores %*% bread) * correction
score_error <- max(abs(
  (drop(jacobian(function(z) parts(z, X)$value, parameters, scales)) -
    colSums(fit$scores)) * scales
))
stopifnot(score_error < 1e-6)

normalization <- sum(D * lnt)
lr <- 2 * (fit$value - null$value)
beta <- parameters[seq_len(k)]
log_variance <- parameters[k + 1]
variance <- exp(log_variance)
null_variance <- exp(null_parameters[2])

gates_for <- function(covariance) {
  se <- sqrt(diag(covariance))
  q <- qnorm(.975)
  z <- beta / se[seq_len(k)]
  slopes <- 2:k
  wald <- drop(crossprod(beta[slopes], solve(covariance[slopes, slopes], beta[slopes])))
  fields <- c(
    observation_count = n,
    log_likelihood = fit$value,
    null_log_likelihood = null$value,
    null_alpha = null_variance,
    likelihood_ratio = lr,
    likelihood_ratio_df = k - 1,
    mcfadden_r_squared = 1 - fit$value / null$value,
    covariance_correction = correction,
    duration_density_log_likelihood = fit$value - normalization,
    null_duration_density_log_likelihood = null$value - normalization,
    cox_snell_max = max(fit$marginal_cumhaz)
  )
  omnibus <- c(
    statistic = wald,
    degrees_of_freedom = k - 1,
    p_value = pchisq(wald, k - 1, lower.tail = FALSE)
  )
  log_variance_se <- se[k + 1]
  dispersion <- c(
    alpha = variance,
    alpha_confidence_lower = exp(log_variance - q * log_variance_se),
    alpha_confidence_upper = exp(log_variance + q * log_variance_se),
    alpha_standard_error = variance * log_variance_se,
    log_alpha = log_variance,
    log_alpha_confidence_lower = log_variance - q * log_variance_se,
    log_alpha_confidence_upper = log_variance + q * log_variance_se,
    log_alpha_standard_error = log_variance_se
  )
  coefficient_fields <- data.frame(
    value = beta,
    standard_error = se[seq_len(k)],
    statistic = z,
    p_value = 2 * pnorm(-abs(z)),
    confidence_lower = beta - q * se[seq_len(k)],
    confidence_upper = beta + q * se[seq_len(k)]
  )
  output <- list(
    data.frame(path = paste0("/", names(fields)), value = fields),
    data.frame(path = paste0("/omnibus_wald/", names(omnibus)), value = omnibus),
    data.frame(path = paste0("/dispersion/", names(dispersion)), value = dispersion)
  )
  for (i in seq_len(k)) {
    output[[length(output) + 1]] <- data.frame(
      path = paste0("/coefficients/", i - 1, "/", names(coefficient_fields)),
      value = unlist(coefficient_fields[i, ], use.names = FALSE)
    )
  }
  indices <- seq_len(k + 1) - 1
  output[[length(output) + 1]] <- data.frame(
    path = paste0("/covariance_matrix/", rep(indices, each = k + 1), "/", indices),
    value = as.vector(t(covariance))
  )
  do.call(rbind, output)
}

predictions <- data.frame(
  source_row = raw$source_row,
  exponential_gamma = fit$marginal_cumhaz,
  survivor = exp(-fit$marginal_cumhaz),
  conditional_cumulative_hazard = fit$conditional_cumhaz
)

robust_gates <- gates_for(sandwich)
stopifnot(dir.create(args[2]))
write_numeric <- function(data, name) {
  text <- as.data.frame(lapply(
    data, function(x) if (is.numeric(x)) sprintf("%.17g", x) else x
  ))
  write.table(text, file.path(args[2], name), sep = ",", quote = FALSE, row.names = FALSE)
}
write_numeric(robust_gates, "robust.csv")
write_numeric(predictions, "predictions.csv")
write.table(
  as.data.frame(lapply(raw, function(x) sprintf("%a", x))),
  file.path(args[2], "source_hex.csv"), sep = ",", quote = FALSE, row.names = FALSE
)
writeLines(c("intercept", predictors, "lnalpha"), file.path(args[2], "parameter_names.txt"))
cat(
  R.version.string, "survival", as.character(packageVersion("survival")),
  "N", n, "fit alpha", variance, "null alpha", null_variance,
  "normalized LL", fit$value, "ordinary LL", fit$value - normalization,
  "score difference", score_error, "\n"
)

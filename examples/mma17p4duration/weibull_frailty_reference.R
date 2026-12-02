# Independent Weibull/IG likelihood and full finite-difference information in R.
# Usage: Rscript weibull_frailty_reference.R duration.csv NEW_DIRECTORY [DTA_or_-] [event]
args <- commandArgs(TRUE)
stopifnot(length(args) %in% 2:4, !file.exists(args[2]))
failure <- if (length(args) == 4) args[4] else "censor1"
stopifnot(failure %in% paste0("censor", 1:3))
library(survival)
if (length(args) >= 3 && args[3] != "-") {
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
D <- d[[failure]]
stopifnot(
  nrow(d) > 43, all(is.finite(as.matrix(d))), all(d$spell > 0),
  all(as.matrix(d[paste0("censor", 1:4)]) %in% c(0, 1)),
  all(rowSums(d[paste0("censor", 1:4)]) <= 1), sum(D) > 0,
  all(d$ui %in% c(0, 1)), !anyDuplicated(d$source_row)
)
response <- paste0("Surv(spell,", failure, ")")
full_formula <- reformulate(predictors, response)
X <- model.matrix(full_formula, d)
lnt <- log(d$spell)
n <- nrow(X)
k <- ncol(X)

# The mean-one IG Laplace transform gives marginal survival. Its derivative
# multiplies the conditional Weibull hazard in the marginal event density.
parts <- function(parameters, design) {
  k <- ncol(design)
  log_shape <- parameters[k + 1]
  shape <- exp(log_shape)
  variance <- exp(parameters[k + 2])
  eta <- drop(design %*% parameters[seq_len(k)])
  log_H <- eta + shape * lnt
  H <- exp(log_H)
  Q <- 1 + 2 * variance * H
  S_root <- sqrt(Q)
  marginal_H <- 2 * H / (S_root + 1)
  log_density <- log_shape + log_H - 0.5 * log(Q)
  log_likelihood <- D * log_density - marginal_H
  event_adjustment <- D * variance * H / Q
  index_score <- D - H / S_root - event_adjustment
  variance_score <- marginal_H - H / S_root - event_adjustment
  list(
    value = sum(log_likelihood),
    scores = cbind(design * index_score, D + index_score * shape * lnt, variance_score),
    xb = eta,
    marginal_cumhaz = marginal_H,
    marginal_hazard = shape * H / (d$spell * S_root)
  )
}

parameter_scales <- function(design) c(1 / sqrt(colMeans(design^2)), 1, 1)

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
    # Two Richardson steps remove the second- and fourth-order errors.
    jac[, j] <- (16 * (4 * fine - middle) - (4 * middle - coarse)) / 45
  }
  jac
}

observed_information <- function(parameters, design, scales) {
  information <- -jacobian(function(z) colSums(parts(z, design)$scores), parameters, scales)
  (information + t(information)) / 2
}

fit_ml <- function(formula, design) {
  ordinary <- survreg(
    formula, d, dist = "weibull",
    control = survreg.control(maxiter = 100, rel.tolerance = 1e-12)
  )
  shape <- 1 / ordinary$scale
  start <- c(-coef(ordinary) * shape, log(shape), 0)
  scales <- parameter_scales(design)
  objective <- function(z) {
    value <- parts(z, design)$value
    if (is.finite(value)) -value else Inf
  }
  gradient <- function(z) -colSums(parts(z, design)$scores)
  initial <- optim(start, objective, gradient, method = "BFGS",
    control = list(maxit = 2500, reltol = 1e-13, parscale = scales))
  stopifnot(initial$convergence == 0, all(is.finite(initial$par)))
  parameters <- unname(initial$par)
  # Polish the BFGS solution with derivatives of the score computed by
  # differences. Allow one last step on a machine-precision likelihood plateau.
  for (iteration in seq_len(8)) {
    score <- -gradient(parameters)
    step <- solve(observed_information(parameters, design, scales), score)
    if (max(abs(step)) < 1e-12) break
    value <- objective(parameters)
    slack <- 64 * .Machine$double.eps * (1 + abs(value))
    fraction <- 1
    repeat {
      candidate <- parameters + fraction * step
      if (objective(candidate) <= value + slack) break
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
  (drop(jacobian(function(z) parts(z, X)$value, parameters, scales)) - colSums(fit$scores)) * scales
))
stopifnot(score_error < 1e-6)

gates_for <- function(covariance, robust) {
  normalization <- sum(D * lnt)
  lr <- 2 * (fit$value - null$value)
  beta <- parameters[seq_len(k)]
  log_shape <- parameters[k + 1]
  log_variance <- parameters[k + 2]
  shape <- exp(log_shape)
  variance <- exp(log_variance)
  se <- sqrt(diag(covariance))
  q <- qnorm(.975)
  z <- beta / se[seq_len(k)]
  slopes <- 2:k
  wald <- drop(crossprod(beta[slopes], solve(covariance[slopes, slopes], beta[slopes])))
  fields <- c(
    observation_count = n,
    failure_count = sum(D),
    censored_count = n - sum(D),
    covariance_correction = if (robust) correction else 1,
    log_likelihood = fit$value - normalization,
    normalized_log_likelihood = fit$value,
    null_log_likelihood = null$value - normalization,
    null_normalized_log_likelihood = null$value,
    likelihood_ratio = lr,
    likelihood_ratio_df = k - 1
  )
  if (!robust) fields["likelihood_ratio_p_value"] <- pchisq(lr, k - 1, lower.tail = FALSE)
  omnibus <- c(statistic = wald, degrees_of_freedom = k - 1,
    p_value = pchisq(wald, k - 1, lower.tail = FALSE))
  log_shape_se <- se[k + 1]
  shape_fields <- c(
    value = shape, log_value = log_shape, standard_error = shape * log_shape_se,
    log_standard_error = log_shape_se, log_statistic = log_shape / log_shape_se,
    log_p_value = 2 * pnorm(-abs(log_shape / log_shape_se)),
    confidence_lower = exp(log_shape - q * log_shape_se),
    confidence_upper = exp(log_shape + q * log_shape_se)
  )
  log_variance_se <- se[k + 2]
  variance_fields <- c(
    variance = variance, log_variance = log_variance, standard_error = variance * log_variance_se,
    log_standard_error = log_variance_se, confidence_lower = exp(log_variance - q * log_variance_se),
    confidence_upper = exp(log_variance + q * log_variance_se), null_variance = exp(null_parameters[3])
  )
  coefficient_fields <- data.frame(
    value = beta, standard_error = se[seq_len(k)], statistic = z,
    p_value = 2 * pnorm(-abs(z)),
    confidence_lower = beta - q * se[seq_len(k)], confidence_upper = beta + q * se[seq_len(k)]
  )
  output <- list(
    data.frame(path = paste0("/", names(fields)), value = fields),
    data.frame(path = paste0("/omnibus_wald/", names(omnibus)), value = omnibus),
    data.frame(path = paste0("/shape/", names(shape_fields)), value = shape_fields),
    data.frame(path = paste0("/inverse_gaussian_frailty/", names(variance_fields)), value = variance_fields)
  )
  for (i in seq_len(k)) {
    output[[length(output) + 1]] <- data.frame(
      path = paste0("/coefficients/", i - 1, "/", names(coefficient_fields)),
      value = unlist(coefficient_fields[i, ], use.names = FALSE)
    )
  }
  indices <- seq_len(k + 2) - 1
  output[[length(output) + 1]] <- data.frame(
    path = paste0("/covariance_matrix/", rep(indices, each = k + 2), "/", indices),
    value = as.vector(t(covariance))
  )
  do.call(rbind, output)
}

predictions <- data.frame(
  source_row = raw$source_row, xb = fit$xb, marginal_hazard = fit$marginal_hazard,
  marginal_cumulative_hazard = fit$marginal_cumhaz, marginal_survival = exp(-fit$marginal_cumhaz)
)
model_gates <- gates_for(bread, FALSE)
robust_gates <- gates_for(sandwich, TRUE)
stopifnot(dir.create(args[2]))
write_numeric <- function(data, name) {
  text <- as.data.frame(lapply(data, function(x) if (is.numeric(x)) sprintf("%.17g", x) else x))
  write.table(text, file.path(args[2], name), sep = ",", quote = FALSE, row.names = FALSE)
}
write_numeric(model_gates, "model_based.csv")
write_numeric(robust_gates, "robust.csv")
write_numeric(predictions, "predictions.csv")
write.table(as.data.frame(lapply(raw, function(x) sprintf("%a", x))),
  file.path(args[2], "source_hex.csv"), sep = ",", quote = FALSE, row.names = FALSE)
writeLines(c("intercept", predictors, "lnshape", "lnfrailty"), file.path(args[2], "parameter_names.txt"))
cat(R.version.string, "survival", as.character(packageVersion("survival")),
  failure, "N", n, "fit gates", nrow(model_gates) + nrow(robust_gates),
  "score difference", score_error, "\n")

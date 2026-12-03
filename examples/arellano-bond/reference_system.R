# Reproduce a GI-weighted system GMM reference for the original EmplUK panel.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L, !file.exists(args[1L]))
library(plm)
data("EmplUK", package = "plm")
source <- with(EmplUK, data.frame(firm = as.integer(firm), year = as.integer(year),
  y = log(emp), wage = log(wage)))
options(digits = 17)
formula <- y ~ lag(y, 1) + wage | lag(y, 2:5) | wage
fit <- pgmm(formula, data = source, index = c("firm", "year"),
  effect = "individual", transformation = "ld", collapse = TRUE,
  model = "twosteps", fsm = "GI")
stopifnot(nrow(source) == 1031L, length(fit$model) == 140L,
  nobs(fit) == 1642L, ncol(fit$W[[1L]]) == 7L)
terms <- c("L1.y", "wage")
V <- vcovHC(fit)
estimates <- data.frame(term = terms, step_one = unname(fit$coefficients[[1L]]),
  step_two = unname(coef(fit)), se = unname(sqrt(diag(V))))
covariance <- data.frame(row_term = rep(terms, each = length(terms)),
  column_term = rep(terms, length(terms)), value = as.vector(t(V)))
J <- sargan(fit, weights = "twosteps")
overid <- data.frame(statistic = unname(J$statistic), df = unname(J$parameter),
  p_value = J$p.value)
years <- split(source$year, source$firm)
equations <- list()
instruments <- list()
first_metric <- matrix(0, 7L, 7L)
cross <- matrix(0, 7L, 2L)
projected_outcome <- numeric(7L)
for (firm in names(fit$model)) {
  model <- fit$model[[firm]]
  period <- as.integer(rownames(model))
  shift <- which(diff(period) <= 0L)
  stopifnot(length(shift) == 1L)
  available <- years[[firm]]
  difference <- seq_along(period) <= shift
  keep <- period %in% available & (period - 1L) %in% available &
    (!difference | (period - 2L) %in% available)
  kind <- ifelse(difference[keep], "difference", "level")
  X <- model[keep, -1L, drop = FALSE]
  full <- X %*% coef(fit)
  errors <- fit$residuals[[firm]][keep]
  stopifnot(max(abs(model[keep, 1L] - as.numeric(full) - errors)) < 1e-12)
  equations[[firm]] <- data.frame(firm = as.integer(firm), time = period[keep],
    kind = kind, outcome = as.numeric(model[keep, 1L]), lag_y = X[, 1L],
    wage = X[, 2L], fitted = as.numeric(full), residual = as.numeric(errors))
  Z <- fit$W[[firm]][keep, , drop = FALSE]
  retained_times <- period[keep]
  is_difference <- difference[keep]
  raw <- source[source$firm == as.integer(firm), , drop = FALSE]
  lookup <- function(variable, lag) {
    raw[[variable]][match(retained_times - lag, raw$year)]
  }
  observed_y <- lookup("y", 0L)
  previous_y <- lookup("y", 1L)
  observed_wage <- lookup("wage", 0L)
  previous_wage <- lookup("wage", 1L)
  expected_design <- cbind(
    ifelse(is_difference, observed_y - previous_y, observed_y),
    ifelse(is_difference, previous_y - lookup("y", 2L), previous_y),
    ifelse(is_difference, observed_wage - previous_wage, observed_wage)
  )
  expected_instruments <- cbind(
    sapply(2:5, function(lag) ifelse(is_difference, lookup("y", lag), 0)),
    ifelse(is_difference, 0, previous_y - lookup("y", 2L)),
    ifelse(is_difference, observed_wage - previous_wage, 0),
    ifelse(is_difference, 0, observed_wage)
  )
  expected_instruments[is.na(expected_instruments)] <- 0
  stopifnot(max(abs(model[keep, ] - expected_design)) < 1e-12,
    max(abs(Z - expected_instruments)) < 1e-12)
  H <- diag(ifelse(is_difference, 2, 1))
  for (index in seq_len(nrow(H) - 1L)) {
    if (is_difference[index] && is_difference[index + 1L] &&
        retained_times[index + 1L] == retained_times[index] + 1L) {
      H[index, index + 1L] <- H[index + 1L, index] <- -1
    }
  }
  first_metric <- first_metric + crossprod(Z, H %*% Z)
  cross <- cross + crossprod(Z, X)
  projected_outcome <- projected_outcome + crossprod(Z, model[keep, 1L])
  q <- ncol(Z)
  instruments[[firm]] <- data.frame(firm = as.integer(firm),
    time = rep(period[keep], each = q), kind = rep(kind, each = q),
    column = rep(seq_len(q), nrow(Z)), value = as.vector(t(Z)))
}
first_coefficients <- solve(crossprod(cross, solve(first_metric, cross)),
  crossprod(cross, solve(first_metric, projected_outcome)))
stopifnot(max(abs(first_coefficients - estimates$step_one)) < 1e-11)
equations <- do.call(rbind, equations)
instruments <- do.call(rbind, instruments)
stopifnot(sum(equations$kind == "difference") == 751L,
  sum(equations$kind == "level") == 891L,
  nrow(instruments) == 1642L * 7L)
dir.create(args[1L])
outputs <- list(empluk = source, system_fits = estimates, system_covariance = covariance,
  system_overid = overid, system_equations = equations, system_instruments = instruments)
for (name in names(outputs)) {
  write.csv(outputs[[name]], file.path(args[1L], paste0(name, ".csv")),
    row.names = FALSE, quote = FALSE)
}
cat("System reference: 751 differences, 891 levels, 7 instruments, plm ",
  as.character(packageVersion("plm")), "\n", sep = "")

#!/usr/bin/env Rscript
# Independent Base R references for the four Chapter 27.8.2 exports.
args <- commandArgs(trailingOnly = TRUE)
if (!(length(args) %in% c(2, 3)) || (length(args) == 3 && !(args[3] %in% c("3", "4")))) {
  stop("usage: Rscript baseline_reference.R missing.csv fresh_reference_directory [3|4]", call. = FALSE)
}
if (file.exists(args[2])) stop("reference directory already exists", call. = FALSE)
input <- read.csv(args[1], colClasses = c("integer", "numeric", "numeric", "numeric"))
stopifnot(
  identical(names(input), c("source_row", "y", "x1", "x2")),
  identical(input$source_row, seq_len(nrow(input))),
  all(input$y %in% c(0, 1)),
  all(is.finite(na.omit(input$x1))), all(is.finite(na.omit(input$x2))),
  any(!is.na(input$x1)), any(!is.na(input$x2))
)
parameters <- c("intercept", "x1", "x2")
critical <- qnorm(0.975)
information <- function(design, p) crossprod(design, design * (p * (1 - p)))

fit_logit <- function(label, x, y) {
  stopifnot(nrow(x) > ncol(x), length(unique(y)) == 2)
  fit <- glm.fit(x, y, family = binomial(), control = glm.control(epsilon = 1e-13, maxit = 100))
  b <- unname(fit$coefficients)
  p <- fit$fitted.values
  stopifnot(fit$converged, !fit$boundary, fit$rank == ncol(x), all(is.finite(b)), all(p > 0 & p < 1))
  covariance <- solve(information(x, p))
  se <- unname(sqrt(diag(covariance)))
  z <- b / se
  ll <- sum(dbinom(y, 1, p, log = TRUE))
  ll0 <- sum(dbinom(y, 1, mean(y), log = TRUE))
  lr <- 2 * (ll - ll0)
  df <- ncol(x) - 1
  list(
    probability = p,
    coefficients = data.frame(fit = label, parameter = parameters, estimate = b,
      standard_error = se, statistic = z, p_value = 2 * pnorm(-abs(z)),
      lower = b - critical * se, upper = b + critical * se),
    covariance = data.frame(fit = label, parameter_a = rep(parameters, each = length(parameters)),
      parameter_b = rep(parameters, times = length(parameters)), covariance = as.vector(t(covariance))),
    summary = data.frame(fit = label, observations = nrow(x), events = sum(y), log_likelihood = ll,
      null_log_likelihood = ll0, lr_statistic = lr, lr_df = df,
      lr_p_value = pchisq(lr, df, lower.tail = FALSE), mcfadden_r_squared = 1 - ll / ll0)
  )
}

historical_iteration <- function(label, x, y, steps) {
  b <- c(qlogis(mean(y)), 0, 0)
  # The author log matches the information at the last printed iterate and
  # the coefficients after one further update.
  for (i in seq_len(steps + 1)) {
    p <- plogis(drop(x %*% b))
    covariance <- solve(information(x, p))
    b <- b + drop(covariance %*% crossprod(x, y - p))
  }
  data.frame(fit = label, parameter = parameters, estimate = b,
    standard_error = unname(sqrt(diag(covariance))))
}

mean_fill <- function(x) replace(x, is.na(x), mean(x, na.rm = TRUE))
complete <- complete.cases(input[c("x1", "x2")])
filled_x <- cbind(1, mean_fill(input$x1), mean_fill(input$x2))
listwise_x <- cbind(1, input$x1[complete], input$x2[complete])
listwise <- fit_logit("listwise", listwise_x, input$y[complete])
filled <- fit_logit("filled", filled_x, input$y)
listwise_probability <- rep(NA_real_, nrow(input))
listwise_probability[complete] <- listwise$probability
predictions <- data.frame(input,
  x1_missing = as.integer(is.na(input$x1)), x2_missing = as.integer(is.na(input$x2)),
  x1_filled = filled_x[, 2], x2_filled = filled_x[, 3],
  listwise_probability = listwise_probability, filled_probability = filled$probability)

reports <- list(
  baseline_coefficients = rbind(listwise$coefficients, filled$coefficients),
  baseline_covariance = rbind(listwise$covariance, filled$covariance),
  baseline_summary = rbind(listwise$summary, filled$summary),
  logit_baseline_predictions = predictions
)
if (length(args) == 3) {
  steps <- as.integer(args[3])
  reports$baseline_author_iterations <- rbind(
    historical_iteration("listwise", listwise_x, input$y[complete], steps),
    historical_iteration("filled", filled_x, input$y, steps)
  )
}
if (!dir.create(args[2])) stop("cannot create fresh reference directory", call. = FALSE)
for (name in names(reports)) {
  write.csv(reports[[name]], file.path(args[2], paste0(name, ".csv")), row.names = FALSE, na = "")
}

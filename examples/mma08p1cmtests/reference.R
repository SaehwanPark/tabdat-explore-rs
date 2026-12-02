# Independent Base R reference for Chapter 8 conditional-moment tests.
# Usage: Rscript reference.R AUTHOR_ASC FRESH_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

raw <- read.table(args[1], header = FALSE, col.names = c("y", "x2"))
stopifnot(
  nrow(raw) == 200L,
  all(vapply(raw, is.numeric, logical(1))),
  all(is.finite(as.matrix(raw))),
  all(raw$y >= 0),
  all(raw$y == floor(raw$y))
)
source <- data.frame(source_row = seq_len(nrow(raw)), y = raw$y, x2 = raw$x2)
n <- nrow(source)

fit_poisson <- function(y, x) {
  design <- cbind(1, x)
  initial <- glm.fit(
    x = design, y = y, family = poisson(),
    control = glm.control(epsilon = 1e-12, maxit = 100)
  )
  stopifnot(isTRUE(initial$converged), identical(as.integer(initial$rank), 2L))
  parameters <- unname(initial$coefficients)
  for (iteration in seq_len(8)) {
    eta <- drop(design %*% parameters)
    mean <- exp(eta)
    score <- drop(crossprod(design, y - mean))
    information <- crossprod(design * sqrt(mean))
    step <- solve(information, score)
    parameters <- parameters + step
    if (max(abs(step)) < 1e-13) {
      break
    }
  }
  eta <- drop(design %*% parameters)
  mean <- exp(eta)
  information <- crossprod(design * sqrt(mean))
  score <- drop(crossprod(design, y - mean))
  stopifnot(max(abs(score)) < 1e-10, all(is.finite(mean)))
  list(
    intercept = parameters[1L],
    slope = parameters[2L],
    mean = mean,
    score = score,
    log_likelihood = sum(y * eta - mean - lgamma(y + 1))
  )
}

fit <- fit_poisson(source$y, source$x2)
score_intercept <- source$y - fit$mean
score_slope <- score_intercept * source$x2
fit_row <- data.frame(
  observations = n,
  intercept = fit$intercept,
  slope = fit$slope,
  log_likelihood = fit$log_likelihood,
  score_intercept_sum = sum(score_intercept),
  score_slope_sum = sum(score_slope)
)

moments <- data.frame(
  source_row = source$source_row,
  mean = fit$mean,
  score_intercept = score_intercept,
  score_slope = score_slope,
  mean_x2_squared = score_intercept * source$x2^2,
  variance_mean = score_intercept^2 - fit$mean,
  variance_mean_x2 = (score_intercept^2 - fit$mean) * source$x2,
  variance_y = score_intercept^2 - source$y,
  variance_y_x2 = (score_intercept^2 - source$y) * source$x2,
  information_x2_squared = (score_intercept^2 - source$y) * source$x2^2
)

one <- rep(1, n)
projected_sum_squares <- function(moment_columns) {
  design <- as.matrix(moment_columns)
  auxiliary <- lm.fit(x = design, y = one)
  stopifnot(all(is.finite(auxiliary$coefficients)))
  sum(auxiliary$fitted.values^2)
}

mA <- moments$mean_x2_squared
mB <- cbind(moments$variance_mean, moments$variance_mean_x2)
mC <- cbind(moments$variance_y, moments$variance_y_x2)
mD <- cbind(moments$variance_y, moments$variance_y_x2, moments$information_x2_squared)
p0 <- exp(-fit$mean)
p1 <- p0 * fit$mean
p2 <- p0 * fit$mean^2 / 2
mE <- cbind(
  as.numeric(source$y == 0) - p0,
  as.numeric(source$y == 1) - p1,
  as.numeric(source$y == 2) - p2
)
moments$cell0 <- mE[, 1L]
moments$cell1 <- mE[, 2L]
moments$cell2 <- mE[, 3L]
score_columns <- cbind(score_intercept, score_slope)
tests <- data.frame(
  case = c("A", "B", "C", "D", "E"),
  df = c(1L, 2L, 2L, 3L, 3L),
  with_scores = c(
    projected_sum_squares(cbind(mA, score_columns)),
    projected_sum_squares(cbind(mB, score_columns)),
    projected_sum_squares(cbind(mC, score_columns)),
    projected_sum_squares(cbind(mD, score_columns)),
    projected_sum_squares(cbind(mE, score_columns))
  ),
  without_scores = c(
    projected_sum_squares(mA),
    projected_sum_squares(mB),
    projected_sum_squares(mC),
    projected_sum_squares(mD),
    projected_sum_squares(mE)
  )
)
tests$with_scores_p <- pchisq(tests$with_scores, tests$df, lower.tail = FALSE)
tests$without_scores_p <- pchisq(tests$without_scores, tests$df, lower.tail = FALSE)
tests <- tests[, c("case", "df", "with_scores", "with_scores_p", "without_scores", "without_scores_p")]

observed <- c(
  sum(source$y == 0), sum(source$y == 1), sum(source$y == 2), sum(source$y >= 3)
)
expected <- c(sum(p0), sum(p1), sum(p2), sum(1 - p0 - p1 - p2))
cells <- data.frame(
  cell = c("0", "1", "2", "3plus"),
  observed = observed,
  expected = expected,
  pearson_contribution = (observed - expected)^2 / expected
)
corrected_statistic <- sum(cells$pearson_contribution)
author_observed3 <- 1 - sum(observed[1:3])
author_expected3 <- 1 - sum(expected[1:3])
author_statistic <- sum((observed[1:3] - expected[1:3])^2 / expected[1:3]) +
  (author_observed3 - author_expected3)^2 / author_expected3
pearson <- data.frame(
  corrected_statistic = corrected_statistic,
  author_statistic = author_statistic,
  author_p_value = pchisq(author_statistic, 3, lower.tail = FALSE),
  author_observed3 = author_observed3,
  author_expected3 = author_expected3
)

write_numeric <- function(data, path) {
  formatted <- as.data.frame(lapply(data, function(column) {
    if (!is.numeric(column)) {
      return(column)
    }
    text <- rep("", length(column))
    finite <- is.finite(column)
    text[finite] <- sprintf("%.17g", column[finite])
    text
  }))
  write.table(
    formatted, path, sep = ",", quote = FALSE, row.names = FALSE,
    col.names = TRUE, na = ""
  )
}

dir.create(args[2])
write_numeric(source, file.path(args[2], "source.csv"))
write_numeric(fit_row, file.path(args[2], "fit.csv"))
write_numeric(tests, file.path(args[2], "tests.csv"))
write_numeric(moments, file.path(args[2], "moments.csv"))
write_numeric(cells, file.path(args[2], "cells.csv"))
write_numeric(pearson, file.path(args[2], "pearson.csv"))
cat("observations", n, "log likelihood", fit$log_likelihood, "\n")

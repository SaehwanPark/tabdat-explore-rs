# Independent Base R reference for Chapter 8.3 Poisson diagnostics.
# Usage: Rscript reference.R AUTHOR_ASC FRESH_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

raw <- read.table(args[1], header = FALSE, col.names = c("y", "x2", "x3"))
stopifnot(
  nrow(raw) == 100L,
  all(vapply(raw, is.numeric, logical(1))),
  all(is.finite(as.matrix(raw))),
  all(raw$y >= 0),
  all(raw$y == floor(raw$y))
)
source <- data.frame(
  source_row = seq_len(nrow(raw)),
  y = raw$y,
  x2 = raw$x2,
  x3 = raw$x3
)
source$x3sq <- source$x3^2
n <- nrow(source)

fit_poisson <- function(design) {
  initial <- glm.fit(
    x = design, y = source$y, family = poisson(),
    control = glm.control(epsilon = 1e-12, maxit = 100)
  )
  stopifnot(isTRUE(initial$converged), identical(as.integer(initial$rank), ncol(design)))
  parameters <- unname(initial$coefficients)
  for (iteration in seq_len(8)) {
    eta <- drop(design %*% parameters)
    mean <- exp(eta)
    score <- drop(crossprod(design, source$y - mean))
    information <- crossprod(design * sqrt(mean))
    step <- solve(information, score)
    parameters <- parameters + step
    if (max(abs(step)) < 1e-13) {
      break
    }
  }
  eta <- drop(design %*% parameters)
  mean <- exp(eta)
  score <- drop(crossprod(design, source$y - mean))
  stopifnot(max(abs(score)) < 1e-10, all(is.finite(mean)))
  list(
    coefficients = parameters,
    mean = mean,
    log_likelihood = sum(source$y * eta - mean - lgamma(source$y + 1))
  )
}

fit_linear <- fit_poisson(cbind(1, source$x3))
fit_quadratic <- fit_poisson(cbind(1, source$x3, source$x3sq))
null_mean <- mean(source$y)
null_log_likelihood <- sum(source$y * log(null_mean) - null_mean - lgamma(source$y + 1))
saturated_log_likelihood <- sum(
  -source$y + ifelse(source$y > 0, source$y * log(source$y), 0) - lgamma(source$y + 1)
)

diagnostics <- function(fit, parameters, label) {
  y <- source$y
  mean_y <- mean(y)
  raw_residual <- y - fit$mean
  pearson_residual <- raw_residual / sqrt(fit$mean)
  y_log_y <- ifelse(y > 0, y * log(y), 0)
  deviance_residual <- sign(raw_residual) * sqrt(
    2 * (-y + y_log_y) - 2 * (-fit$mean + y * log(fit$mean))
  )
  total_ss <- mean((y - mean_y)^2)
  explained_ss <- mean((fit$mean - mean_y)^2)
  residual_ss <- mean(raw_residual^2)
  weighted_total_ss <- mean((y - mean_y)^2 / fit$mean)
  weighted_residual_ss <- mean(raw_residual^2 / fit$mean)
  residual_df <- n - parameters
  fit_row <- data.frame(
    model = label,
    observations = n,
    parameters = parameters,
    residual_df = residual_df,
    intercept = fit$coefficients[1L],
    slope = fit$coefficients[2L],
    quadratic = if (parameters == 3L) fit$coefficients[3L] else NA_real_,
    total_ss_mean = total_ss,
    explained_ss_mean = explained_ss,
    residual_ss_mean = residual_ss,
    weighted_total_ss_mean = weighted_total_ss,
    weighted_residual_ss_mean = weighted_residual_ss,
    author_regression_se = sqrt(residual_ss / residual_df),
    residual_rmse_df = sqrt(sum(raw_residual^2) / residual_df),
    null_log_likelihood = null_log_likelihood,
    fit_log_likelihood = fit$log_likelihood,
    saturated_log_likelihood = saturated_log_likelihood,
    r2_residual = 1 - residual_ss / total_ss,
    r2_explained = explained_ss / total_ss,
    r2_correlation = cor(y, fit$mean)^2,
    r2_weighted = 1 - weighted_residual_ss / weighted_total_ss,
    r2_deviance = (fit$log_likelihood - null_log_likelihood) /
      (saturated_log_likelihood - null_log_likelihood),
    r2_mcfadden = 1 - fit$log_likelihood / null_log_likelihood
  )
  residual_rows <- data.frame(
    model = label,
    source_row = source$source_row,
    mean = fit$mean,
    raw = raw_residual,
    pearson = pearson_residual,
    deviance = deviance_residual
  )
  summary_rows <- do.call(rbind, lapply(
    c("raw", "pearson", "deviance"),
    function(name) {
      values <- residual_rows[[name]]
      data.frame(
        model = label,
        residual = name,
        observations = n,
        mean = mean(values),
        sd = sd(values),
        min = min(values),
        max = max(values)
      )
    }
  ))
  correlation_rows <- data.frame(
    model = label,
    first = c("raw", "raw", "pearson"),
    second = c("pearson", "deviance", "deviance"),
    correlation = c(
      cor(raw_residual, pearson_residual),
      cor(raw_residual, deviance_residual),
      cor(pearson_residual, deviance_residual)
    )
  )
  list(
    fit = fit_row,
    residuals = residual_rows,
    summary = summary_rows,
    correlations = correlation_rows
  )
}

linear <- diagnostics(fit_linear, 2L, "linear")
quadratic <- diagnostics(fit_quadratic, 3L, "quadratic")
fits <- rbind(linear$fit, quadratic$fit)
residuals <- rbind(linear$residuals, quadratic$residuals)
residual_summary <- rbind(linear$summary, quadratic$summary)
residual_correlations <- rbind(linear$correlations, quadratic$correlations)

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
write_numeric(source[, c("source_row", "y", "x2", "x3")], file.path(args[2], "source.csv"))
write_numeric(fits, file.path(args[2], "fits.csv"))
write_numeric(residuals, file.path(args[2], "residuals.csv"))
write_numeric(residual_summary, file.path(args[2], "residual_summary.csv"))
write_numeric(residual_correlations, file.path(args[2], "residual_correlations.csv"))
cat("observations", n, "models", nrow(fits), "\n")

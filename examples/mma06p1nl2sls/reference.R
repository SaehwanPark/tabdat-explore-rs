# Independent Base R reference for the Chapter 6 NL2SLS illustration.
# Usage: Rscript reference.R INPUT_ASC FRESH_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

raw <- read.table(
  args[1], header = FALSE,
  col.names = c("y", "x", "xsq", "z", "zsq", "u", "v")
)
stopifnot(
  nrow(raw) == 200L,
  all(vapply(raw, is.numeric, logical(1))),
  all(is.finite(as.matrix(raw)))
)
source <- data.frame(
  source_row = seq_len(nrow(raw)),
  y = raw$y,
  x = raw$x,
  xsq = raw$xsq,
  z = raw$z,
  zsq = raw$zsq,
  u = raw$u,
  v = raw$v
)
n <- nrow(source)
df <- n - 1L

fit_origin <- function(outcome, regressor, case, covariance = "classical") {
  denominator <- sum(regressor^2)
  beta <- sum(regressor * outcome) / denominator
  fitted <- beta * regressor
  residual <- outcome - fitted
  rss <- sum(residual^2)
  scale <- rss / df
  if (covariance == "hc1") {
    variance <- n / (n - 1) * sum(regressor^2 * residual^2) / denominator^2
  } else {
    variance <- scale / denominator
  }
  se <- sqrt(variance)
  t_statistic <- beta / se
  list(
    case = case,
    outcome = outcome,
    regressor = regressor,
    fitted = fitted,
    residual = residual,
    beta = beta,
    se = se,
    rss = rss,
    r2_uncentered = 1 - rss / sum(outcome^2),
    r2_centered = 1 - rss / sum((outcome - mean(outcome))^2),
    t = t_statistic,
    p = 2 * pt(-abs(t_statistic), df = df),
    covariance = covariance,
    regressor_sum_squares = denominator
  )
}

first_x <- fit_origin(source$x, source$z, "first_x")
first_xsq <- fit_origin(source$xsq, source$z, "first_xsq")
xhat_sq <- first_x$fitted^2
xsqhat <- first_xsq$fitted
ols <- fit_origin(source$y, source$xsq, "ols")
ols_hc1 <- fit_origin(source$y, source$xsq, "ols_hc1", "hc1")
plugin_squared_fit <- fit_origin(source$y, xhat_sq, "plugin_squared_fit")
projected_xsq <- fit_origin(source$y, xsqhat, "projected_xsq")

iv_fit <- function(instrument, case) {
  projection <- instrument * sum(instrument * source$xsq) / sum(instrument^2)
  beta <- sum(projection * source$y) / sum(projection * source$xsq)
  fitted <- beta * source$xsq
  residual <- source$y - fitted
  rss <- sum(residual^2)
  se <- sqrt((rss / df) / sum(projection^2))
  t_statistic <- beta / se
  list(
    case = case,
    outcome = source$y,
    regressor = source$xsq,
    fitted = fitted,
    residual = residual,
    beta = beta,
    se = se,
    rss = rss,
    r2_uncentered = 1 - rss / sum(source$y^2),
    r2_centered = 1 - rss / sum((source$y - mean(source$y))^2),
    t = t_statistic,
    p = 2 * pt(-abs(t_statistic), df = df),
    covariance = "classical",
    regressor_sum_squares = sum(projection^2),
    projection = projection
  )
}

iv_z <- iv_fit(source$z, "iv_z")
iv_zsq <- iv_fit(source$zsq, "iv_zsq")
fits_list <- list(
  ols, ols_hc1, iv_z, iv_zsq, first_x, first_xsq,
  plugin_squared_fit, projected_xsq
)
fit_metadata <- data.frame(
  case = c(
    "ols", "ols_hc1", "iv_z", "iv_zsq", "first_x", "first_xsq",
    "plugin_squared_fit", "projected_xsq"
  ),
  outcome = c("y", "y", "y", "y", "x", "xsq", "y", "y"),
  regressor = c("xsq", "xsq", "xsq", "xsq", "z", "z", "xhat_sq", "xsqhat"),
  instrument = c("", "", "z", "zsq", "", "", "", ""),
  covariance = c("classical", "hc1", "classical", "classical", "classical", "classical", "classical", "classical"),
  stringsAsFactors = FALSE
)
fits <- do.call(rbind, lapply(seq_along(fits_list), function(index) {
  fit <- fits_list[[index]]
  metadata <- fit_metadata[index, ]
  data.frame(
    case = metadata$case,
    outcome = metadata$outcome,
    regressor = metadata$regressor,
    instrument = metadata$instrument,
    covariance = metadata$covariance,
    n = n,
    df = df,
    beta = fit$beta,
    se = fit$se,
    t = fit$t,
    p = fit$p,
    rss = fit$rss,
    r2_uncentered = fit$r2_uncentered,
    r2_centered = fit$r2_centered
  )
}))

fitted_rows <- do.call(rbind, lapply(fits_list, function(fit) {
  data.frame(
    case = fit$case,
    source_row = source$source_row,
    actual = fit$outcome,
    fitted = fit$fitted,
    residual = fit$residual
  )
}))

iv_z_limdep_se <- sqrt(iv_z$rss / n / iv_z$regressor_sum_squares)
iv_zsq_limdep_se <- sqrt(iv_zsq$rss / n / iv_zsq$regressor_sum_squares)
plugin_author_x_corr_sq <- cor(source$y, plugin_squared_fit$beta * source$x)^2
plugin_structural_xsq_corr_sq <- cor(source$y, plugin_squared_fit$beta * source$xsq)^2
diagnostics <- data.frame(
  metric = c(
    "iv_z_limdep_se", "iv_zsq_limdep_se", "plugin_author_x_corr_sq",
    "plugin_structural_xsq_corr_sq"
  ),
  value = c(
    iv_z_limdep_se, iv_zsq_limdep_se, plugin_author_x_corr_sq,
    plugin_structural_xsq_corr_sq
  )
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
write_numeric(fits, file.path(args[2], "fits.csv"))
write_numeric(fitted_rows, file.path(args[2], "fitted.csv"))
write_numeric(diagnostics, file.path(args[2], "diagnostics.csv"))
cat("observations", n, "cases", nrow(fits), "\n")

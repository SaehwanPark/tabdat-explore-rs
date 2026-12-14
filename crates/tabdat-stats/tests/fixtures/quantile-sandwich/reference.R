# Independent quantreg simplex fit with a direct R sandwich calculation.
# See Parente & Santos Silva, Essex DP 728, section 2.2.
# Rscript reference.R > reference.csv
compute <- function(x, y, tau, group = NULL) {
  n <- length(y)
  q <- quantreg::rq.fit.br(x, y, tau)
  u <- as.vector(q$residuals)
  h <- quantreg::bandwidth.rq(tau, n, hs = TRUE, alpha = .05)
  mad0 <- mad(u, constant = 1)
  stopifnot(h > 0, h < min(tau, 1 - tau), mad0 > 0)
  delta <- mad0 * diff(qnorm(tau + c(-h, h)))
  inside <- abs(u) <= delta
  tolerance <- sqrt(.Machine$double.eps) * mad0
  near <- abs(u) <= tolerance
  S <- x * (tau - as.numeric(u < -tolerance))
  if (!is.null(group)) S <- rowsum(S, group)
  B <- crossprod(x[inside, , drop = FALSE]) / (2 * delta)
  V <- solve(B) %*% crossprod(S) %*% solve(B)
  b <- as.vector(q$coefficients)
  se <- sqrt(diag(V))
  z <- b / se
  list(
    observation_count = n,
    bandwidth_probability = h,
    sparsity = n * 2 * delta / sum(inside),
    sparsity_observation_count = sum(inside),
    check_loss = sum(u * (tau - as.numeric(u < 0))),
    sandwich = list(
      median_absolute_deviation = mad0, residual_bandwidth = delta,
      zero_residual_count = sum(near), zero_residual_tolerance = tolerance,
      cluster_count = if (!is.null(group)) nrow(S),
      min_cluster_size = if (!is.null(group)) min(table(group)),
      max_cluster_size = if (!is.null(group)) max(table(group))
    ),
    coefficients = data.frame(
      value = b, standard_error = se, statistic = z, p_value = 2 * pnorm(-abs(z)),
      ci_lower = b - qnorm(.975) * se, ci_upper = b + qnorm(.975) * se
    ),
    covariance_matrix = V
  )
}

emit <- function(label, result) {
  field <- function(name, value) {
    if (length(value)) cat(sprintf("%s,/%s,%.17g\n", label, name, value))
  }
  for (name in names(result)[1:5]) field(name, result[[name]])
  for (name in names(result$sandwich)) {
    field(paste0("sandwich/", name), result$sandwich[[name]])
  }
  coefs <- result$coefficients
  for (i in seq_len(nrow(coefs))) {
    for (name in names(coefs)) {
      field(paste("coefficients", i - 1, name, sep = "/"), coefs[i, name])
    }
    for (j in seq_len(nrow(coefs))) {
      field(paste("covariance_matrix", i - 1, j - 1, sep = "/"), result$covariance_matrix[i, j])
    }
  }
}

if (sys.nframe() == 0L) {
  script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE)[1])
  data <- na.omit(read.csv(file.path(dirname(script), "../cluster-quantile-bootstrap/inputs.csv")))
  stopifnot(nrow(data) == 100, length(unique(data$group)) == 20)
  cat("case,path,expected\n")
  for (case in c("q25", "q50", "q75", "noconstant")) {
    tau <- switch(case, q25 = .25, q75 = .75, .5)
    x <- model.matrix(if (case == "noconstant") ~ x + z - 1 else ~ x + z, data)
    emit(paste0(case, "_robust"), compute(x, data$y, tau))
    emit(paste0(case, "_cluster"), compute(x, data$y, tau, data$group))
  }
}

#!/usr/bin/env Rscript
# Independent Barnard-Rubin pooling of supplied, already-fitted estimates.
# This is an audit/reference script, not a multiple-imputation implementation.
args <- commandArgs(trailingOnly = TRUE)
if (length(args) != 2) {
  stop("usage: Rscript barnard_rubin_reference.R estimates.csv fresh_reference_directory")
}
if (file.exists(args[2])) stop("reference directory exists")

d <- read.csv(
  args[1],
  colClasses = c("integer", "character", "numeric", "numeric", "integer")
)
required <- c("imputation", "parameter", "estimate", "standard_error", "complete_df")
stopifnot(
  identical(names(d), required),
  all(!is.na(d$imputation)), all(d$imputation >= 1L & d$imputation <= 100L),
  all(!is.na(d$complete_df)), all(d$complete_df >= 1L & d$complete_df <= 1000000L),
  length(unique(d$complete_df)) == 1L,
  all(d$parameter %in% c("intercept", "x1missing", "x2missing")),
  all(is.finite(d$estimate)), all(abs(d$estimate) <= 1e6),
  all(is.finite(d$standard_error)),
  all(d$standard_error >= 1e-12 & d$standard_error <= 1e6),
  !anyDuplicated(d[c("imputation", "parameter")])
)
m <- length(unique(d$imputation))
stopifnot(
  m >= 2L, m <= 100L,
  identical(sort(unique(d$imputation)), seq_len(m)),
  nrow(d) == 3L * m,
  all(table(d$imputation) == 3L), all(table(d$parameter) == m)
)

complete_df <- as.numeric(d$complete_df[[1L]])
out <- do.call(rbind, lapply(c("intercept", "x1missing", "x2missing"), function(parameter) {
  x <- d[d$parameter == parameter, ]
  x <- x[order(x$imputation), ]
  q <- x$estimate
  u <- x$standard_error^2
  estimate <- mean(q)
  W <- mean(u)
  B <- var(q)
  T <- W + (1 + 1 / m) * B
  relative_increase <- (1 + 1 / m) * B / W
  missing_variance_fraction <- (1 + 1 / m) * B / T

  # Barnard-Rubin combines the old MI degrees of freedom with the
  # complete-data (observed) degrees of freedom.  At B=0, the old
  # degrees of freedom is infinite, so the observed value is retained.
  observed_df <- complete_df * (complete_df + 1) / (complete_df + 3) * W / T
  old_df <- if (B == 0) Inf else (m - 1) / missing_variance_fraction^2
  degrees_freedom <- if (B == 0) observed_df else 1 / (1 / old_df + 1 / observed_df)

  standard_error <- sqrt(T)
  statistic <- estimate / standard_error
  p_value <- 2 * pt(-abs(statistic), degrees_freedom)
  critical <- qt(.975, degrees_freedom)
  stopifnot(
    is.finite(T), T > 0,
    is.finite(relative_increase), relative_increase >= 0,
    is.finite(missing_variance_fraction),
    is.finite(observed_df), observed_df > 0,
    is.finite(degrees_freedom), degrees_freedom > 0,
    is.finite(statistic), abs(statistic) <= 1e6,
    is.finite(p_value), p_value >= 0, p_value <= 1,
    is.finite(critical), is.finite(estimate - critical * standard_error),
    is.finite(estimate + critical * standard_error)
  )
  data.frame(
    parameter = parameter,
    imputations = m,
    complete_df = complete_df,
    estimate = estimate,
    within_variance = W,
    between_variance = B,
    total_variance = T,
    standard_error = standard_error,
    relative_increase = relative_increase,
    missing_variance_fraction = missing_variance_fraction,
    observed_df = observed_df,
    degrees_freedom = degrees_freedom,
    statistic = statistic,
    p_value = p_value,
    confidence_lower = estimate - critical * standard_error,
    confidence_upper = estimate + critical * standard_error,
    reference = "barnard_rubin_student_t",
    stringsAsFactors = FALSE
  )
}))

dir.create(args[2])
options(digits = 17)
write.csv(out, file.path(args[2], "barnard_rubin_marginal_report.csv"), row.names = FALSE, na = "")
cat(R.version.string, "supplied imputations", m, "complete_df", complete_df, "parameters", nrow(out), "\n")

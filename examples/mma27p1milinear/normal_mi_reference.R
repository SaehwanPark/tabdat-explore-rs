#!/usr/bin/env Rscript
# Independent base-R reference for normal multiple-imputation output.
#
# The native command owns the imputation draws.  This script only validates
# their completed-table contract, fits each completed table independently,
# and delegates marginal pooling to the selected Rubin reference.

args <- commandArgs(trailingOnly = TRUE)
if (length(args) < 3L || length(args) > 5L) {
  stop(
    paste0(
      "usage: Rscript normal_mi_reference.R missing.csv completed.csv ",
      "fresh_reference_directory [native_estimates.csv [ols|logit]]"
    ),
    call. = FALSE
  )
}

fail <- function(...) stop(..., call. = FALSE)
analysis <- if (length(args) == 5L) args[[5L]] else "ols"
if (!analysis %in% c("ols", "logit")) fail("analysis must be ols or logit")

read_csv_contract <- function(path, expected, classes, label) {
  if (!file.exists(path) || dir.exists(path)) {
    fail(label, " does not name a regular input file: ", path)
  }
  value <- tryCatch(
    read.csv(
      path,
      header = TRUE,
      stringsAsFactors = FALSE,
      check.names = FALSE,
      na.strings = c("", ".", "NA"),
      colClasses = classes
    ),
    error = function(error) {
      fail("cannot read ", label, ": ", conditionMessage(error))
    }
  )
  if (!identical(names(value), expected)) {
    fail(
      label,
      " columns must be exactly (",
      paste(expected, collapse = ","),
      ")"
    )
  }
  value
}

missing <- read_csv_contract(
  args[[1L]],
  c("source_row", "y", "x1", "x2"),
  c("integer", "numeric", "numeric", "numeric"),
  "missing.csv"
)
names(missing)[3:4] <- c("x1missing", "x2missing")
completed <- read_csv_contract(
  args[[2L]],
  c("imputation", "source_row", "y", "x1missing", "x2missing"),
  c("integer", "integer", "numeric", "numeric", "numeric"),
  "completed.csv"
)

n <- nrow(missing)
if (n < 4L) fail("missing.csv must contain at least four rows")
if (anyNA(missing[c("source_row", "y")])) {
  fail("missing.csv source_row and y may not be missing")
}
if (any(!is.finite(missing$y)) || any(abs(missing$y) > 1e6)) {
  fail("missing.csv y must be finite and have absolute value at most 1e6")
}
if (analysis == "logit" && !identical(sort(unique(missing$y)), c(0, 1))) {
  fail("logit requires both observed outcome values 0 and 1")
}
if (!identical(missing$source_row, seq_len(n))) {
  fail("missing.csv source_row must be the contiguous 1-based input order")
}
for (column in c("x1missing", "x2missing")) {
  value <- missing[[column]]
  if (any(!is.na(value) & (!is.finite(value) | abs(value) > 1e6))) {
    fail("missing.csv ", column, " must be missing or finite with absolute value at most 1e6")
  }
}

if (anyNA(completed)) fail("completed.csv may not contain missing values")
if (any(!is.finite(completed$y)) || any(abs(completed$y) > 1e6)) {
  fail("completed.csv y must be finite and have absolute value at most 1e6")
}
for (column in c("x1missing", "x2missing")) {
  value <- completed[[column]]
  if (any(!is.finite(value)) || any(abs(value) > 1e6)) {
    fail("completed.csv ", column, " must be finite with absolute value at most 1e6")
  }
}

if (any(completed$imputation < 1L)) fail("completed.csv imputation must be positive")
m <- length(unique(completed$imputation))
if (m < 2L || m > 100L) fail("completed.csv must contain between 2 and 100 imputations")
imputation_ids <- sort(unique(completed$imputation))
if (!identical(imputation_ids, seq_len(m))) {
  fail("completed.csv imputation ids must be contiguous, starting at 1")
}
if (nrow(completed) != m * n) {
  fail("completed.csv must contain exactly n rows for every imputation")
}

# The table is a named, stacked relation: imputation-major, then original
# source order.  Check keys, y, and all observed predictor values exactly.
expected_imputation <- rep(imputation_ids, each = n)
expected_source_row <- rep(missing$source_row, times = m)
if (!identical(completed$imputation, expected_imputation)) {
  fail("completed.csv imputation/source rows are not in imputation-major order")
}
if (!identical(completed$source_row, expected_source_row)) {
  fail("completed.csv source_row order does not match missing.csv")
}
if (!identical(completed$y, rep(missing$y, times = m))) {
  fail("completed.csv y does not preserve the observed y identity")
}
for (column in c("x1missing", "x2missing")) {
  observed <- !is.na(missing[[column]])
  expected <- rep(missing[[column]], times = m)
  observed_repeated <- rep(observed, times = m)
  if (any(completed[[column]][observed_repeated] != expected[observed_repeated])) {
    fail("completed.csv ", column, " does not preserve observed values")
  }
}

parameter <- c("intercept", "x1missing", "x2missing")
complete_df <- n - length(parameter)
if (complete_df < 1L) fail("completed tables must have positive complete-data degrees of freedom")

estimate_rows <- vector("list", m)
for (imputation in imputation_ids) {
  rows <- ((imputation - 1L) * n + 1L):(imputation * n)
  design <- cbind(
    intercept = 1,
    x1missing = completed$x1missing[rows],
    x2missing = completed$x2missing[rows]
  )
  response <- completed$y[rows]
  if (analysis == "logit") {
    fit <- glm.fit(design, response, family = binomial(),
                   control = glm.control(epsilon = 1e-12, maxit = 100))
    coefficient <- as.numeric(fit$coefficients)
    if (!fit$converged || fit$boundary || fit$rank != length(parameter) ||
        any(!is.finite(coefficient))) {
      fail("unresolved logit fit for imputation ", imputation)
    }
    p <- fit$fitted.values
    information <- crossprod(design, design * (p * (1 - p)))
    covariance <- chol2inv(chol(information))
  } else {
    fit <- tryCatch(
      lm.fit(design, response, method = "qr"),
      error = function(error) {
        fail("lm.fit failed for imputation ", imputation, ": ", conditionMessage(error))
      }
    )
    if (fit$rank != length(parameter)) {
      fail("imputation ", imputation, " has a rank-deficient design")
    }
    coefficient <- as.numeric(fit$coefficients)
    residual <- as.numeric(fit$residuals)
    rss <- sum(residual^2)
    if (any(!is.finite(coefficient)) || !is.finite(rss) || rss <= 0) {
      fail("imputation ", imputation, " has invalid fitted coefficients or residual variance")
    }

    # Use the QR factor from lm.fit, including its column pivot, rather than
    # relying on another regression implementation for standard errors.
    r <- qr.R(fit$qr)[seq_along(parameter), seq_along(parameter), drop = FALSE]
    pivot <- fit$qr$pivot[seq_along(parameter)]
    if (any(!is.finite(r)) || !identical(sort(pivot), seq_along(parameter))) {
      fail("imputation ", imputation, " has an invalid QR factor")
    }
    qr_inverse <- solve(r)
    covariance_pivoted <- tcrossprod(qr_inverse) * (rss / complete_df)
    permutation <- diag(length(parameter))[, pivot, drop = FALSE]
    covariance <- permutation %*% covariance_pivoted %*% t(permutation)
  }
  standard_error <- sqrt(diag(covariance))
  if (any(!is.finite(standard_error)) || any(standard_error < 1e-12)) {
    fail("imputation ", imputation, " has invalid standard errors")
  }

  estimate_rows[[imputation]] <- data.frame(
    imputation = rep.int(imputation, length(parameter)),
    parameter = parameter,
    estimate = coefficient,
    standard_error = standard_error,
    stringsAsFactors = FALSE
  )
}
estimates <- do.call(rbind, estimate_rows)
if (analysis == "ols") estimates$complete_df <- complete_df

if (length(args) >= 4L) {
  classes <- c("integer", "character", "numeric", "numeric")
  keys <- c("imputation", "parameter")
  if (analysis == "ols") {
    classes <- c(classes, "integer")
    keys <- c(keys, "complete_df")
  }
  native <- read_csv_contract(args[[4L]], names(estimates), classes, "native estimates")
  for (field in keys) {
    if (!identical(native[[field]], estimates[[field]])) fail("native estimates differ in ", field)
  }
  fields <- c("estimate", "standard_error")
  difference <- abs(as.matrix(native[fields]) - as.matrix(estimates[fields]))
  if (any(!is.finite(difference)) || max(difference) > 1e-9) {
    fail("native estimates or standard errors exceed the R tolerance")
  }
  cat(nrow(native), " estimates and ", nrow(native), " SEs, max absolute difference ",
      format(max(difference), digits = 4), "\n", sep = "")
}

output_dir <- args[[3L]]
if (file.exists(output_dir)) fail("fresh reference directory already exists: ", output_dir)
if (!dir.create(output_dir, recursive = TRUE, showWarnings = FALSE) || !dir.exists(output_dir)) {
  fail("cannot create fresh reference directory: ", output_dir)
}
options(digits = 17)
estimates_path <- file.path(output_dir, "estimates.csv")
write.csv(estimates, estimates_path, row.names = FALSE, na = "")

script_arg <- grep("^--file=", commandArgs(trailingOnly = FALSE), value = TRUE)
script_dir <- if (length(script_arg) == 1L) {
  dirname(normalizePath(sub("^--file=", "", script_arg), mustWork = FALSE))
} else {
  getwd()
}
pool_name <- if (analysis == "ols") "barnard_rubin" else "rubin"
pool_script <- file.path(script_dir, paste0(pool_name, "_reference.R"))
if (!file.exists(pool_script) || dir.exists(pool_script)) {
  fail("pooling reference script not found: ", pool_script)
}
rscript <- Sys.which("Rscript")
if (!nzchar(rscript)) fail("Rscript is required to invoke the pooling oracle")
pooled_dir <- file.path(output_dir, paste0(pool_name, "_reference"))
status <- system2(
  rscript,
  c("--vanilla", shQuote(c(pool_script, estimates_path, pooled_dir)))
)
if (!identical(status, 0L)) fail("pooling reference failed with status ", status)

cat(
  "R ", R.version.string,
  " rows ", n,
  " imputations ", m,
  " analysis ", analysis,
  "\nestimates ", estimates_path,
  "\npooled ", file.path(pooled_dir, paste0(pool_name, "_marginal_report.csv")),
  "\n",
  sep = ""
)

# Independent Base R replay of the Chapter 7 probit Monte Carlo experiment.
# Usage: Rscript reference.R UNIFORMS_CSV FRESH_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

uniforms <- read.csv(args[1], check.names = FALSE, stringsAsFactors = FALSE)
stopifnot(
  identical(names(uniforms), c("stage", "replication", "source_row", "x_u", "error_u")),
  nrow(uniforms) > 0L,
  is.character(uniforms$stage),
  all(vapply(uniforms[c("replication", "source_row", "x_u", "error_u")], is.numeric, logical(1))),
  all(is.finite(as.matrix(uniforms[c("replication", "source_row", "x_u", "error_u")]))),
  all(uniforms$replication == floor(uniforms$replication)),
  all(uniforms$source_row == floor(uniforms$source_row)),
  all(uniforms$replication >= 1),
  all(uniforms$source_row >= 1),
  all(uniforms$x_u > 0 & uniforms$x_u < 1),
  all(uniforms$error_u > 0 & uniforms$error_u < 1),
  all(uniforms$stage %in% c("null", "alternative", "postfile_null"))
)

uniforms$x <- qnorm(uniforms$x_u)
uniforms$error <- qnorm(uniforms$error_u)
stopifnot(all(is.finite(uniforms$x)), all(is.finite(uniforms$error)))

keys <- paste(uniforms$stage, uniforms$replication, sep = "\r")
levels_in_order <- unique(keys)
groups <- split(seq_len(nrow(uniforms)), factor(keys, levels = levels_in_order))
stopifnot(length(groups) > 0L, all(lengths(groups) > 0L))
n <- length(groups[[1L]])
stopifnot(
  all(lengths(groups) == n),
  n >= 2L,
  all(vapply(groups, function(indices) {
    rows <- uniforms$source_row[indices]
    all(sort(rows) == seq_len(n))
  }, logical(1)))
)

true_slope <- c(null = 1, alternative = 2, postfile_null = 1)
uniforms$y <- as.integer(
  unname(true_slope[uniforms$stage]) * uniforms$x + uniforms$error > 0
)

# Stable probit likelihood pieces. For z=sign(y)*eta, r is the inverse Mills
# ratio and w is the observed-information weight specified by the reference.
probit_fit <- function(x, y) {
  design <- cbind(1, x)
  initial <- suppressWarnings(glm.fit(
    x = design,
    y = y,
    family = binomial(link = "probit"),
    control = glm.control(epsilon = 1e-12, maxit = 100)
  ))
  parameters <- unname(initial$coefficients)
  if (length(parameters) != 2L || any(!is.finite(parameters))) {
    parameters <- c(0, 0)
  }

  log_likelihood <- function(beta) {
    eta <- drop(design %*% beta)
    sign <- ifelse(y == 1L, 1, -1)
    sum(pnorm(sign * eta, log.p = TRUE))
  }

  for (iteration in seq_len(20)) {
    eta <- drop(design %*% parameters)
    sign <- ifelse(y == 1L, 1, -1)
    z <- sign * eta
    log_probability <- pnorm(z, log.p = TRUE)
    inverse_mills <- exp(dnorm(z, log = TRUE) - log_probability)
    score_eta <- sign * inverse_mills
    information_weight <- inverse_mills * (inverse_mills + z)
    if (any(!is.finite(inverse_mills)) || any(!is.finite(information_weight))) {
      return(NULL)
    }
    score <- drop(crossprod(design, score_eta))
    information <- crossprod(design * sqrt(information_weight))
    step <- tryCatch(solve(information, score), error = function(error) NULL)
    if (is.null(step) || any(!is.finite(step))) {
      return(NULL)
    }
    if (max(abs(step)) < 1e-12) {
      break
    }
    current <- sum(log_probability)
    fraction <- 1
    repeat {
      candidate <- parameters + fraction * step
      candidate_value <- log_likelihood(candidate)
      if (is.finite(candidate_value) && candidate_value >= current - 1e-12) {
        parameters <- candidate
        break
      }
      fraction <- fraction / 2
      if (fraction < 2^-20) {
        return(NULL)
      }
    }
  }

  eta <- drop(design %*% parameters)
  sign <- ifelse(y == 1L, 1, -1)
  z <- sign * eta
  log_probability <- pnorm(z, log.p = TRUE)
  inverse_mills <- exp(dnorm(z, log = TRUE) - log_probability)
  information_weight <- inverse_mills * (inverse_mills + z)
  information <- crossprod(design * sqrt(information_weight))
  covariance <- tryCatch(solve(information), error = function(error) NULL)
  score <- drop(crossprod(design, sign * inverse_mills))
  if (
    is.null(covariance) || any(!is.finite(covariance)) ||
      any(!is.finite(parameters)) || max(abs(score)) > 1e-8
  ) {
    return(NULL)
  }
  list(
    intercept = parameters[1L],
    slope = parameters[2L],
    se = sqrt(covariance[2L, 2L]),
    log_likelihood = sum(log_probability),
    score = score
  )
}

replicate_rows <- list()
sample_rows <- list()
for (group_index in seq_along(groups)) {
  indices <- groups[[group_index]]
  stage <- uniforms$stage[indices[1L]]
  replication <- uniforms$replication[indices[1L]]
  x <- uniforms$x[indices]
  y <- uniforms$y[indices]
  events <- sum(y)
  outcome_mean <- mean(y)
  outcome_variance <- var(y)
  constant <- events == 0L || events == n
  separated <- FALSE
  if (!constant) {
    x_zero <- x[y == 0L]
    x_one <- x[y == 1L]
    separated <- max(x_zero) <= min(x_one) || max(x_one) <= min(x_zero)
  }

  fit <- NULL
  status <- "ok"
  if (constant) {
    status <- "constant"
  } else if (separated) {
    status <- "separated"
  } else {
    fit <- probit_fit(x, y)
    if (is.null(fit)) {
      stop(sprintf("Independent probit fit failed for %s replication %d", stage, replication))
    }
  }

  output_index <- length(replicate_rows) + 1L
  replicate_rows[[output_index]] <- data.frame(
    stage = stage,
    replication = replication,
    events = events,
    outcome_mean = outcome_mean,
    outcome_variance = outcome_variance,
    status = status,
    intercept = if (is.null(fit)) NA_real_ else fit$intercept,
    slope = if (is.null(fit)) NA_real_ else fit$slope,
    se = if (is.null(fit)) NA_real_ else fit$se,
    wald = if (is.null(fit)) NA_real_ else (fit$slope - 1) / fit$se,
    stringsAsFactors = FALSE
  )
  sample_rows[[output_index]] <- data.frame(
    stage = stage,
    replication = replication,
    source_row = uniforms$source_row[indices],
    x = x,
    y = y,
    stringsAsFactors = FALSE
  )
  if (stage == "postfile_null" && status != "ok") {
    break
  }
}

replicates <- do.call(rbind, replicate_rows)
samples <- do.call(rbind, sample_rows)
stopifnot(
  nrow(replicates) <= length(groups),
  nrow(samples) <= nrow(uniforms),
  all(replicates$status %in% c("ok", "constant", "separated"))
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
write_numeric(samples, file.path(args[2], "samples.csv"))
write_numeric(replicates, file.path(args[2], "replicates.csv"))
cat(
  "groups", nrow(replicates), "observations per group", n,
  "ok", sum(replicates$status == "ok"),
  "constant", sum(replicates$status == "constant"),
  "separated", sum(replicates$status == "separated"), "\n"
)

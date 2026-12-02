# Independent Base R reference for the Chapter 7 probit pairs bootstrap.
# Usage: Rscript reference.R SOURCE_CSV DRAWS_CSV FRESH_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(
  length(args) == 3,
  file.exists(args[1]),
  file.exists(args[2]),
  !file.exists(args[3])
)

source <- read.csv(args[1], check.names = FALSE, stringsAsFactors = FALSE)
draws <- read.csv(args[2], check.names = FALSE, stringsAsFactors = FALSE)
stopifnot(
  identical(names(source), c("source_row", "y", "x")),
  identical(names(draws), c("replication", "position", "source_row")),
  nrow(source) >= 3L,
  nrow(draws) > 0L,
  all(vapply(source, is.numeric, logical(1))),
  all(vapply(draws, is.numeric, logical(1))),
  all(is.finite(as.matrix(source))),
  all(is.finite(as.matrix(draws))),
  all(source$source_row == floor(source$source_row)),
  all(source$source_row == seq_len(nrow(source))),
  all(source$y %in% c(0, 1)),
  all(draws$replication == floor(draws$replication)),
  all(draws$position == floor(draws$position)),
  all(draws$source_row == floor(draws$source_row)),
  all(draws$replication >= 1),
  all(draws$source_row >= 1 & draws$source_row <= nrow(source))
)

n <- nrow(source)
replications <- max(draws$replication)
stopifnot(
  sort(unique(draws$replication)) == seq_len(replications),
  nrow(draws) == n * replications,
  all(draws$replication == rep(seq_len(replications), each = n)),
  all(draws$position == rep(seq_len(n), times = replications)),
  all(draws$position >= 1 & draws$position <= n)
)

# Stable observed-information probit likelihood and Newton refinement.
probit_fit <- function(sample) {
  design <- cbind(1, sample$x)
  response <- sample$y
  initial <- suppressWarnings(glm.fit(
    x = design,
    y = response,
    family = binomial(link = "probit"),
    control = glm.control(epsilon = 1e-12, maxit = 100)
  ))
  stopifnot(isTRUE(initial$converged), identical(as.integer(initial$rank), 2L))
  parameters <- unname(initial$coefficients)
  stopifnot(all(is.finite(parameters)))

  log_likelihood <- function(beta) {
    eta <- drop(design %*% beta)
    sign <- ifelse(response == 1, 1, -1)
    sum(pnorm(sign * eta, log.p = TRUE))
  }
  for (iteration in seq_len(20)) {
    eta <- drop(design %*% parameters)
    sign <- ifelse(response == 1, 1, -1)
    z <- sign * eta
    log_probability <- pnorm(z, log.p = TRUE)
    inverse_mills <- exp(dnorm(z, log = TRUE) - log_probability)
    score_eta <- sign * inverse_mills
    information_weight <- inverse_mills * (inverse_mills + z)
    stopifnot(all(is.finite(inverse_mills)), all(is.finite(information_weight)))
    score <- drop(crossprod(design, score_eta))
    information <- crossprod(design * sqrt(information_weight))
    step <- solve(information, score)
    stopifnot(all(is.finite(step)))
    if (max(abs(step)) < 1e-13) {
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
      stopifnot(fraction >= 2^-20)
    }
  }

  eta <- drop(design %*% parameters)
  sign <- ifelse(response == 1, 1, -1)
  z <- sign * eta
  log_probability <- pnorm(z, log.p = TRUE)
  inverse_mills <- exp(dnorm(z, log = TRUE) - log_probability)
  information_weight <- inverse_mills * (inverse_mills + z)
  information <- crossprod(design * sqrt(information_weight))
  covariance <- solve(information)
  score <- drop(crossprod(design, sign * inverse_mills))
  stopifnot(
    all(is.finite(covariance)),
    max(abs(score)) < 1e-9
  )
  list(
    intercept = parameters[1L],
    slope = parameters[2L],
    slope_se = sqrt(covariance[2L, 2L])
  )
}

baseline_fit <- probit_fit(source)
baseline <- data.frame(
  intercept = baseline_fit$intercept,
  slope = baseline_fit$slope,
  slope_se = baseline_fit$slope_se
)

groups <- split(
  seq_len(nrow(draws)),
  factor(draws$replication, levels = seq_len(replications))
)
stopifnot(all(lengths(groups) == n))
replicate_rows <- vector("list", replications)
for (replication in seq_len(replications)) {
  indices <- groups[[replication]]
  source_rows <- as.integer(draws$source_row[indices])
  fit <- probit_fit(source[source_rows, , drop = FALSE])
  replicate_rows[[replication]] <- data.frame(
    replication = replication,
    intercept = fit$intercept,
    slope = fit$slope,
    slope_se = fit$slope_se,
    pivot = (fit$slope - baseline_fit$slope) / fit$slope_se
  )
}
replicates <- do.call(rbind, replicate_rows)

jackknife_rows <- vector("list", n)
for (omitted_row in seq_len(n)) {
  fit <- probit_fit(source[-omitted_row, , drop = FALSE])
  jackknife_rows[[omitted_row]] <- data.frame(
    omitted_row = omitted_row,
    intercept = fit$intercept,
    slope = fit$slope,
    slope_se = fit$slope_se
  )
}
jackknife <- do.call(rbind, jackknife_rows)

type2_quantile <- function(values, probability) {
  as.numeric(quantile(values, probability, type = 2, names = FALSE))
}

bias_correction <- function(values, estimate) {
  qnorm(mean(values < estimate))
}

acceleration <- function(values) {
  center <- mean(values)
  deviations <- center - values
  sum(deviations^3) / (6 * sum(deviations^2)^1.5)
}

adjusted_probability <- function(probability, z0, acceleration) {
  z_alpha <- qnorm(probability)
  pnorm(z0 + (z0 + z_alpha) /
    (1 - acceleration * (z0 + z_alpha)))
}

interval_row <- function(parameter, estimate, bootstrap_values, jackknife_values) {
  bootstrap_mean <- mean(bootstrap_values)
  bootstrap_sd <- sd(bootstrap_values)
  bias <- bootstrap_mean - estimate
  z0 <- bias_correction(bootstrap_values, estimate)
  acceleration_value <- acceleration(jackknife_values)
  normal_critical <- qt(.975, df = replications - 1)
  probabilities <- c(.025, .975)
  percentile <- type2_quantile(bootstrap_values, probabilities)
  bc_probability <- c(
    adjusted_probability(.025, z0, 0),
    adjusted_probability(.975, z0, 0)
  )
  bca_probability <- c(
    adjusted_probability(.025, z0, acceleration_value),
    adjusted_probability(.975, z0, acceleration_value)
  )
  data.frame(
    parameter = parameter,
    estimate = estimate,
    bootstrap_mean = bootstrap_mean,
    bootstrap_se = bootstrap_sd,
    bias = bias,
    bias_correction = z0,
    acceleration = acceleration_value,
    normal_lower = estimate - normal_critical * bootstrap_sd,
    normal_upper = estimate + normal_critical * bootstrap_sd,
    percentile_lower = percentile[1L],
    percentile_upper = percentile[2L],
    bc_probability_lower = bc_probability[1L],
    bc_probability_upper = bc_probability[2L],
    bc_lower = type2_quantile(bootstrap_values, bc_probability[1L]),
    bc_upper = type2_quantile(bootstrap_values, bc_probability[2L]),
    bca_probability_lower = bca_probability[1L],
    bca_probability_upper = bca_probability[2L],
    bca_lower = type2_quantile(bootstrap_values, bca_probability[1L]),
    bca_upper = type2_quantile(bootstrap_values, bca_probability[2L])
  )
}

intervals <- rbind(
  interval_row(
    "intercept", baseline_fit$intercept, replicates$intercept,
    jackknife$intercept
  ),
  interval_row("slope", baseline_fit$slope, replicates$slope, jackknife$slope),
  interval_row(
    "slope_se", baseline_fit$slope_se, replicates$slope_se,
    jackknife$slope_se
  )
)

lower_critical <- type2_quantile(replicates$pivot, .025)
upper_critical <- type2_quantile(replicates$pivot, .975)
bootstrap_se <- sd(replicates$slope)
model_wald <- (baseline_fit$slope - 1) / baseline_fit$slope_se
boot_wald <- (baseline_fit$slope - 1) / bootstrap_se
bootstrap_t <- data.frame(
  null_slope = 1,
  boot_wald = boot_wald,
  model_wald = model_wald,
  lower_critical = lower_critical,
  upper_critical = upper_critical,
  lower = baseline_fit$slope - upper_critical * baseline_fit$slope_se,
  upper = baseline_fit$slope - lower_critical * baseline_fit$slope_se,
  reject_boot_wald = abs(boot_wald) > qnorm(.975),
  reject_percentile_t = model_wald < lower_critical || model_wald > upper_critical
)

write_numeric <- function(data, path) {
  formatted <- as.data.frame(lapply(data, function(column) {
    if (is.logical(column)) {
      return(ifelse(column, "true", "false"))
    }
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

dir.create(args[3])
write_numeric(baseline, file.path(args[3], "baseline.csv"))
write_numeric(replicates, file.path(args[3], "replicates.csv"))
write_numeric(jackknife, file.path(args[3], "jackknife.csv"))
write_numeric(intervals, file.path(args[3], "intervals.csv"))
write_numeric(bootstrap_t, file.path(args[3], "bootstrap_t.csv"))
cat(
  "observations", n, "replications", replications,
  "baseline slope", baseline_fit$slope, "\n"
)

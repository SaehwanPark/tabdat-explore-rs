# Independent reference for the Chapter 26 measurement-error logit simulation.
# Usage: Rscript reference.R independent_uniforms.csv.gz fresh_fits.csv
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

ratios <- c(0, 0.04, 0.25, 1, 4, 9)

input <- if (grepl("\\.gz$", args[1], ignore.case = TRUE)) {
  gzfile(args[1], open = "rt")
} else {
  args[1]
}
draws <- read.csv(input, check.names = FALSE, stringsAsFactors = FALSE)
if (inherits(input, "connection")) {
  close(input)
}

required <- c("replicate", "row", "latent", "noise_u", "response_u")
stopifnot(identical(names(draws), required))
stopifnot(
  nrow(draws) > 0,
  all(vapply(draws, is.numeric, logical(1))),
  all(is.finite(as.matrix(draws))),
  all(draws$replicate == floor(draws$replicate)),
  all(draws$row == floor(draws$row)),
  all(draws$replicate >= 1),
  all(draws$row >= 1),
  all(draws$latent > 0 & draws$latent < 1),
  all(draws$noise_u > 0 & draws$noise_u < 1),
  all(draws$response_u > 0 & draws$response_u < 1)
)

replicate_id <- as.integer(draws$replicate)
row_id <- as.integer(draws$row)
n_replicates <- max(replicate_id)
n <- max(row_id)
stopifnot(
  sort(unique(replicate_id)) == seq_len(n_replicates),
  sort(unique(row_id)) == seq_len(n),
  length(replicate_id) == n_replicates * n,
  all(replicate_id == rep(seq_len(n_replicates), each = n)),
  all(row_id == rep(seq_len(n), times = n_replicates))
)

# Draw the latent regressor and logistic outcome once for every source row.
# The six fits for a replicate differ only in the measured covariate.
noise <- qnorm(draws$noise_u)
y <- as.integer(1 + 2 * draws$latent + qlogis(draws$response_u) > 0)
stopifnot(all(is.finite(noise)), all(y %in% c(0L, 1L)))

softplus <- function(x) {
  pmax(x, 0) + log1p(exp(-abs(x)))
}

total_fits <- n_replicates * length(ratios)
result <- data.frame(
  replicate = integer(total_fits),
  noise_signal_ratio = numeric(total_fits),
  observations = integer(total_fits),
  events = integer(total_fits),
  intercept = numeric(total_fits),
  slope = numeric(total_fits),
  log_likelihood = numeric(total_fits),
  stringsAsFactors = FALSE
)

fit_index <- 0L
for (replicate_number in seq_len(n_replicates)) {
  first <- (replicate_number - 1L) * n + 1L
  last <- replicate_number * n
  latent <- draws$latent[first:last]
  replicate_noise <- noise[first:last]
  response <- y[first:last]
  design <- matrix(0, nrow = n, ncol = 2L)
  design[, 1L] <- 1

  for (ratio in ratios) {
    design[, 2L] <- latent + sqrt(ratio / 12) * replicate_noise
    fit <- glm.fit(
      x = design, y = response, family = binomial(),
      control = glm.control(epsilon = 1e-12, maxit = 100)
    )
    stopifnot(
      isTRUE(fit$converged),
      identical(as.integer(fit$rank), 2L),
      all(is.finite(fit$coefficients))
    )

    eta <- drop(design %*% fit$coefficients)
    log_likelihood <- sum(
      ifelse(response == 1L, -softplus(-eta), -softplus(eta))
    )
    stopifnot(is.finite(log_likelihood))

    fit_index <- fit_index + 1L
    result[fit_index, ] <- list(
      replicate_number,
      ratio,
      n,
      sum(response),
      unname(fit$coefficients[1L]),
      unname(fit$coefficients[2L]),
      log_likelihood
    )
  }
}
stopifnot(fit_index == total_fits)

# Use one numeric representation for every CSV field so the independent
# artifact is reproducible at the requested %.17g precision.
formatted <- as.data.frame(lapply(result, function(column) sprintf("%.17g", column)))
write.table(
  formatted, args[2], sep = ",", quote = FALSE, row.names = FALSE,
  col.names = TRUE
)
cat(
  "replicates", n_replicates, "observations", n,
  "fits", total_fits, "events range", min(result$events), max(result$events), "\n"
)

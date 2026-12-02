# Independent Base R reference for Chapter 8 nonnested Poisson comparison.
# Usage: Rscript reference.R AUTHOR_ASC UNIFORMS_CSV FRESH_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(
  length(args) == 3,
  file.exists(args[1]),
  file.exists(args[2]),
  !file.exists(args[3])
)

raw <- read.table(
  args[1], header = FALSE,
  col.names = c("y", "x2", "x3", "x2sq", "x3sq")
)
uniforms <- read.csv(args[2], check.names = FALSE, stringsAsFactors = FALSE)
stopifnot(
  nrow(raw) == 100L,
  identical(names(uniforms), c("simulation", "u1", "u2", "u3", "u4", "u5")),
  nrow(uniforms) > 0L,
  all(vapply(raw, is.numeric, logical(1))),
  all(vapply(uniforms, is.numeric, logical(1))),
  all(is.finite(as.matrix(raw))),
  all(is.finite(as.matrix(uniforms))),
  all(raw$y >= 0),
  all(raw$y == floor(raw$y)),
  all(uniforms$simulation == floor(uniforms$simulation)),
  all(uniforms$simulation == seq_len(nrow(uniforms))),
  all(uniforms[c("u1", "u2", "u3", "u4", "u5")] > 0),
  all(uniforms[c("u1", "u2", "u3", "u4", "u5")] < 1)
)

source <- data.frame(
  source_row = seq_len(nrow(raw)),
  y = raw$y,
  x2 = raw$x2,
  x3 = raw$x3,
  x2sq = raw$x2sq,
  x3sq = raw$x3sq
)
n <- nrow(source)

fit_poisson <- function(response, design) {
  initial <- glm.fit(
    x = design, y = response, family = poisson(),
    control = glm.control(epsilon = 1e-12, maxit = 100)
  )
  stopifnot(isTRUE(initial$converged), identical(as.integer(initial$rank), ncol(design)))
  parameters <- unname(initial$coefficients)
  for (iteration in seq_len(8)) {
    eta <- drop(design %*% parameters)
    mean <- exp(eta)
    score <- drop(crossprod(design, response - mean))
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
  score <- drop(crossprod(design, response - mean))
  stopifnot(max(abs(score)) < 1e-10, all(is.finite(mean)))
  list(
    coefficients = parameters,
    mean = mean,
    information = information,
    covariance = solve(information),
    scores = (response - mean) * design,
    log_likelihood = sum(response * eta - mean - lgamma(response + 1))
  )
}

Xf <- cbind(1, source$x2)
Xg <- cbind(1, source$x3, source$x3sq)
fit_f <- fit_poisson(source$y, Xf)
fit_g <- fit_poisson(source$y, Xg)

model_table <- data.frame(
  model = c("f", "g"),
  observations = n,
  parameters = c(2L, 3L),
  intercept = c(fit_f$coefficients[1L], fit_g$coefficients[1L]),
  slope = c(fit_f$coefficients[2L], fit_g$coefficients[2L]),
  quadratic = c(NA_real_, fit_g$coefficients[3L]),
  log_likelihood = c(fit_f$log_likelihood, fit_g$log_likelihood),
  aic = c(-2 * fit_f$log_likelihood + 2 * 2, -2 * fit_g$log_likelihood + 2 * 3),
  bic = c(
    -2 * fit_f$log_likelihood + log(n) * 2,
    -2 * fit_g$log_likelihood + log(n) * 3
  ),
  caic = c(
    -2 * fit_f$log_likelihood + (1 + log(n)) * 2,
    -2 * fit_g$log_likelihood + (1 + log(n)) * 3
  )
)

log_f <- source$y * log(fit_f$mean) - fit_f$mean - lgamma(source$y + 1)
log_g <- source$y * log(fit_g$mean) - fit_g$mean - lgamma(source$y + 1)
log_ratio <- log_f - log_g
ratios <- data.frame(
  source_row = source$source_row,
  mean_f = fit_f$mean,
  mean_g = fit_g$mean,
  log_ratio = log_ratio,
  score_f0 = fit_f$scores[, 1L],
  score_f1 = fit_f$scores[, 2L],
  score_g0 = fit_g$scores[, 1L],
  score_g1 = fit_g$scores[, 2L],
  score_g2 = fit_g$scores[, 3L]
)

joined_scores <- cbind(fit_f$scores, fit_g$scores)
B <- crossprod(joined_scores)
block_canonical <- matrix(0, nrow = 5L, ncol = 5L)
block_canonical[1:2, 1:2] <- fit_f$covariance
block_canonical[3:5, 3:5] <- -fit_g$covariance
block_author <- matrix(0, nrow = 5L, ncol = 5L)
block_author[1:2, 1:2] <- fit_f$covariance
block_author[3:5, 3:5] <- fit_g$covariance
canonical_eigen <- eigen(B %*% block_canonical, symmetric = FALSE)$values
author_eigen <- eigen(B %*% block_author, symmetric = FALSE)$values
stopifnot(
  max(abs(Im(canonical_eigen))) < 1e-8,
  max(abs(Im(author_eigen))) < 1e-8
)
canonical_eigen <- sort(Re(canonical_eigen))
author_eigen <- sort(Re(author_eigen))
weights <- data.frame(
  index = seq_along(canonical_eigen),
  signed_eigenvalue = canonical_eigen,
  vuong_weight = canonical_eigen^2,
  author_weight = author_eigen
)

uniform_matrix <- as.matrix(uniforms[c("u1", "u2", "u3", "u4", "u5")])
normal_squared <- qnorm(uniform_matrix)^2
draws <- data.frame(
  simulation = uniforms$simulation,
  vuong_weighted_sum = drop(normal_squared %*% weights$vuong_weight),
  author_weighted_sum = drop(normal_squared %*% weights$author_weight)
)

lr <- sum(log_ratio)
omega_squared <- mean((log_ratio - mean(log_ratio))^2)
distinguishability_statistic <- n * omega_squared
vuong_critical <- quantile(draws$vuong_weighted_sum, .95, type = 2, names = FALSE)
author_critical <- quantile(draws$author_weighted_sum, .95, type = 2, names = FALSE)
vuong_tail_hits <- sum(draws$vuong_weighted_sum >= distinguishability_statistic)
author_tail_hits <- sum(draws$author_weighted_sum >= distinguishability_statistic)
vuong_p <- vuong_tail_hits / nrow(draws)
author_p <- author_tail_hits / nrow(draws)
normal_z <- if (distinguishability_statistic > vuong_critical) {
  lr / sqrt(distinguishability_statistic)
} else {
  NA_real_
}
normal_p <- if (is.finite(normal_z)) 2 * pnorm(-abs(normal_z)) else NA_real_
tests <- data.frame(
  lr = lr,
  omega_squared = omega_squared,
  distinguishability_statistic = distinguishability_statistic,
  simulations = nrow(draws),
  seed = 10101,
  vuong_tail_hits = vuong_tail_hits,
  vuong_p = vuong_p,
  vuong_critical_95 = vuong_critical,
  author_tail_hits = author_tail_hits,
  author_p = author_p,
  author_critical_95 = author_critical,
  normal_z = normal_z,
  normal_p = normal_p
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

dir.create(args[3])
write_numeric(source, file.path(args[3], "source.csv"))
write_numeric(model_table, file.path(args[3], "models.csv"))
write_numeric(ratios, file.path(args[3], "ratios.csv"))
write_numeric(weights, file.path(args[3], "weights.csv"))
write_numeric(draws, file.path(args[3], "draws.csv"))
write_numeric(tests, file.path(args[3], "tests.csv"))
cat(
  "observations", n, "log likelihoods", fit_f$log_likelihood, fit_g$log_likelihood,
  "distinguishability", distinguishability_statistic, "\n"
)

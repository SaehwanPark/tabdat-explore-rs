# Independent Base R replay of the Chapter 13 two-equation SUR Gibbs sampler.
# Usage: Rscript reference.R observations.csv innovations.csv run.csv NEW_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(length(args) == 4)
stopifnot(
  file.exists(args[1]),
  file.exists(args[2]),
  file.exists(args[3]),
  !file.exists(args[4])
)

observations <- read.csv(args[1], check.names = FALSE, stringsAsFactors = FALSE)
innovations <- read.csv(args[2], check.names = FALSE, stringsAsFactors = FALSE)
run <- read.csv(args[3], check.names = FALSE, stringsAsFactors = FALSE)

stopifnot(
  identical(names(observations), c("row", "x1", "x2", "y1", "y2")),
  identical(names(innovations), c("sweep", "z1", "z2", "z3", "z4", "chi1", "w", "chi2")),
  identical(names(run), c("observations", "burn", "retained", "tau", "seed", "prior_df")),
  nrow(run) == 1L,
  nrow(observations) > 0L,
  all(vapply(observations, is.numeric, logical(1))),
  all(vapply(innovations, is.numeric, logical(1))),
  all(vapply(run, is.numeric, logical(1))),
  all(is.finite(as.matrix(observations))),
  all(is.finite(as.matrix(innovations))),
  all(is.finite(as.matrix(run)))
)

n <- nrow(observations)
stopifnot(
  all(observations$row == floor(observations$row)),
  all(observations$row == seq_len(n)),
  all(innovations$sweep == floor(innovations$sweep)),
  run$observations == n,
  run$burn >= 0,
  run$burn == floor(run$burn),
  run$retained >= 20,
  run$retained == floor(run$retained),
  run$tau %in% c(0.1, 1, 10),
  run$seed == floor(run$seed),
  run$prior_df == 5,
  run$prior_df > 0
)

burn <- as.integer(run$burn)
retained <- as.integer(run$retained)
sweeps <- burn + retained
stopifnot(
  nrow(innovations) == sweeps,
  all(innovations$sweep == seq_len(sweeps))
)

X1 <- cbind(1, observations$x1)
X2 <- cbind(1, observations$x2)
Y1 <- observations$y1
Y2 <- observations$y2
tau <- as.numeric(run$tau)
prior_precision <- diag(1 / tau, 2L)
identity_two <- diag(1, 2L)

parameter_names <- c(
  "beta1_intercept", "beta1_slope", "beta2_intercept", "beta2_slope",
  "sigma11", "sigma12", "sigma22"
)
draws <- matrix(NA_real_, nrow = retained, ncol = length(parameter_names))
colnames(draws) <- parameter_names

# K is the current precision of the two equation errors. The first beta draw
# therefore uses the identity precision, as in the source Gibbs chain.
# Cache only fixed regressors and outcomes. At each sweep, compute both
# residuals over the raw observations for the conditional covariance.
xx11 <- crossprod(X1)
xx12 <- crossprod(X1, X2)
xx22 <- crossprod(X2)
xy11 <- crossprod(X1, Y1)
xy12 <- crossprod(X1, Y2)
xy21 <- crossprod(X2, Y1)
xy22 <- crossprod(X2, Y2)
innov <- as.matrix(innovations[, c("z1", "z2", "z3", "z4")])
K <- identity_two
for (sweep in seq_len(sweeps)) {
  K11 <- K[1L, 1L]
  K12 <- K[1L, 2L]
  K21 <- K[2L, 1L]
  K22 <- K[2L, 2L]
  Q11 <- K11 * xx11 + prior_precision
  Q12 <- K12 * xx12
  Q21 <- K21 * t(xx12)
  Q22 <- K22 * xx22 + prior_precision
  Q <- rbind(cbind(Q11, Q12), cbind(Q21, Q22))
  rhs <- c(
    K11 * xy11 + K12 * xy12,
    K21 * xy21 + K22 * xy22
  )
  posterior_mean <- solve(Q, rhs)
  beta_noise <- backsolve(chol(Q), innov[sweep, ])
  beta <- as.numeric(posterior_mean) + beta_noise

  beta1 <- beta[1:2]
  beta2 <- beta[3:4]
  E <- cbind(Y1 - drop(X1 %*% beta1), Y2 - drop(X2 %*% beta2))
  S <- identity_two + crossprod(E)
  A <- matrix(
    c(sqrt(innovations$chi1[sweep]), 0,
      innovations$w[sweep], sqrt(innovations$chi2[sweep])),
    nrow = 2L,
    byrow = TRUE
  )
  bartlett_scale <- t(chol(solve(S))) %*% A
  K <- tcrossprod(bartlett_scale)
  Sigma <- solve(K)

  if (sweep > burn) {
    draw <- sweep - burn
    draws[draw, ] <- c(beta, Sigma[1L, 1L], Sigma[1L, 2L], Sigma[2L, 2L])
  }
}
stopifnot(all(is.finite(draws)))

summarize_segment <- function(values, segment_name) {
  means <- colMeans(values)
  sds <- apply(values, 2L, sd)
  data.frame(
    segment = segment_name,
    parameter = parameter_names,
    count = rep(nrow(values), length(parameter_names)),
    mean = means,
    sd = sds,
    mean_over_sd = means / sds,
    stringsAsFactors = FALSE
  )
}

last_half_start <- floor(retained / 2) + 1L
summary <- rbind(
  summarize_segment(draws, "all"),
  summarize_segment(draws[last_half_start:retained, , drop = FALSE], "last_half")
)

autocorrelation <- function(values, lag) {
  centered <- values - mean(values)
  denominator <- sum(centered * centered)
  if (lag == 0L) {
    return(1)
  }
  sum(centered[seq_len(length(values) - lag)] *
    centered[(lag + 1L):length(values)]) / denominator
}

autocorrelation_rows <- vector("list", length(parameter_names) * 20L)
row_index <- 0L
for (parameter_index in seq_along(parameter_names)) {
  for (lag in 0:19) {
    row_index <- row_index + 1L
    autocorrelation_rows[[row_index]] <- data.frame(
      parameter = parameter_names[parameter_index],
      lag = lag,
      value = autocorrelation(draws[, parameter_index], lag),
      stringsAsFactors = FALSE
    )
  }
}
autocorrelation_table <- do.call(rbind, autocorrelation_rows)

write_numeric <- function(data, path) {
  formatted <- as.data.frame(lapply(
    data,
    function(column) if (is.numeric(column)) sprintf("%.17g", column) else column
  ))
  write.table(
    formatted, path, sep = ",", quote = FALSE, row.names = FALSE,
    col.names = TRUE
  )
}

dir.create(args[4])
draws_table <- data.frame(draw = seq_len(retained), draws, check.names = FALSE)
write_numeric(draws_table, file.path(args[4], "draws.csv"))
write_numeric(summary, file.path(args[4], "summary.csv"))
write_numeric(autocorrelation_table, file.path(args[4], "autocorrelation.csv"))
cat(
  "observations", n, "burn", burn, "retained", retained,
  "draws", nrow(draws), "\n"
)

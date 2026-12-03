# Proportional-odds score statistic for the SAS DocVisit specification.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2L, dir.exists(args[2L]))
library(MASS)
options(digits = 17)

predictors <- c("sex", "age", "agesq", "income", "levyplus", "freepoor",
  "freerepa", "illness", "actdays", "hscore", "chcond1", "chcond2")
tokens <- scan(args[1L], quiet = TRUE)
stopifnot(length(tokens) == 5190L * 19L)
raw <- matrix(tokens, ncol = 19L, byrow = TRUE)
stopifnot(nrow(raw) == 5190L, all(is.finite(raw)), all(raw[, 13L] %in% 0:9))
x <- raw[, seq_along(predictors), drop = FALSE]
colnames(x) <- predictors
code <- pmin(raw[, 13L], 2L)
counts <- tabulate(code + 1L, nbins = 3L)
numeric_design <- scale(x)
design <- data.frame(y = ordered(code), numeric_design)
fit <- polr(y ~ ., design, method = "logistic", control = list(reltol = 1e-13))
k <- ncol(numeric_design)
q <- k + 1L
directions <- cbind(1, -numeric_design)
J <- matrix(0, nrow = 2L * q, ncol = k + 2L)
J[2:q, 1:k] <- J[q + 2:q, 1:k] <- diag(k)
J[1L, k + 1L] <- J[q + 1L, k + 2L] <- 1.0

evaluate <- function(theta) {
  cumulative_index <- outer(-as.numeric(numeric_design %*% theta[1:k]), theta[k+1:2], "+")
  cdf <- plogis(cumulative_index)
  f <- dlogis(cumulative_index)
  pr <- cbind(cdf[, 1L], cdf[, 2L] - cdf[, 1L], 1 - cdf[, 2L])
  selected <- cbind(seq_len(nrow(x)), code + 1L)
  one <- f[, 1L] * ((code == 0) / pr[, 1L] - (code == 1) / pr[, 2L])
  two <- f[, 2L] * ((code == 1) / pr[, 2L] - (code == 2) / pr[, 3L])
  U <- c(colSums(one * directions), colSums(two * directions))
  block_11 <- crossprod(directions, f[, 1L]^2 * (1 / pr[, 1L] + 1 / pr[, 2L]) * directions)
  block_22 <- crossprod(directions, f[, 2L]^2 * (1 / pr[, 2L] + 1 / pr[, 3L]) * directions)
  block_12 <- crossprod(directions, -f[, 1L] * f[, 2L] / pr[, 2L] * directions)
  information <- rbind(cbind(block_11, block_12), cbind(t(block_12), block_22))
  list(score = U, information = information, log_likelihood = sum(log(pr[selected])), probabilities = pr)
}

theta <- c(coef(fit), fit$zeta)
for (iteration in 1:20) {
  assessed <- evaluate(theta)
  restricted <- crossprod(J, assessed$score)
  if (max(abs(restricted)) < 1e-9) break
  theta <- theta + as.numeric(solve(crossprod(J, assessed$information %*% J), restricted))
}
stopifnot(max(abs(restricted)) < 1e-9)
statistic <- as.numeric(crossprod(assessed$score, solve(assessed$information, assessed$score)))
probability <- pchisq(statistic, k, lower.tail = FALSE)
null <- sum(counts * log(counts / nrow(x)))
# The SAS guide separately reports a parallel-lines diagnostic. Reconstruct
# the observed-information variant for comparison with the published value.
idx <- outer(-as.numeric(numeric_design %*% theta[1:k]), theta[k+1:2], "+")
F <- plogis(idx)
f <- dlogis(idx)
df <- f * (1 - 2 * F)
p <- assessed$probabilities
d1 <- (code == 0) * ((f[,1] / p[,1])^2 - df[,1] / p[,1]) +
   (code == 1) * ((f[,1] / p[,2])^2 + df[,1] / p[,2])
d2 <- (code == 1) * ((f[,2] / p[,2])^2 - df[,2] / p[,2]) +
   (code == 2) * ((f[,2] / p[,3])^2 + df[,2] / p[,3])
cross <- -(code == 1) * f[,1] * f[,2] / p[,2]^2
D1 <- crossprod(directions, d1 * directions)
D2 <- crossprod(directions, d2 * directions)
cross <- crossprod(directions, cross * directions)
observed <- rbind(cbind(D1, cross), cbind(cross, D2))
observed_statistic <- as.numeric(crossprod(assessed$score, solve(observed, assessed$score)))
stopifnot(isTRUE(all.equal(statistic, 25.5966111239783, tolerance = 1e-9)),
  round(2 * (assessed$log_likelihood - null), 4L) == 734.2971)
export <- data.frame(source_row = seq_len(nrow(x)), visits = raw[,13L], visits_ordered = code, x)
write.csv(export, file.path(args[2L], "doctor_visits.csv"), row.names = FALSE)
write.csv(data.frame(statistic = statistic, degrees_of_freedom = k, p_value = probability,
  observed_statistic = observed_statistic,
  log_likelihood = assessed$log_likelihood, likelihood_ratio = 2 * (assessed$log_likelihood - null)),
  file.path(args[2L], "score.csv"), row.names = FALSE)
write.csv(data.frame(source_row = seq_len(nrow(x)), no_visits = assessed$probabilities[,1L],
  one_visit = assessed$probabilities[,2L], two_or_more_visits = assessed$probabilities[,3L]),
  file.path(args[2L], "predictions.csv"), row.names = FALSE)
print(counts)
print(c(statistic = statistic, p_value = probability, log_likelihood = assessed$log_likelihood))

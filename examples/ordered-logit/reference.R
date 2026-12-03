# Proportional odds on the original frequencies in the Copenhagen housing survey.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L, !file.exists(args[1L]))
library(MASS)
data("housing", package = "MASS")
options(digits = 17)
formula <- Sat ~ Infl + Type + Cont
fit <- polr(formula, data = housing, weights = Freq, Hess = TRUE,
  control = list(reltol = 1e-13))
X <- model.matrix(formula, housing)[, -1L, drop = FALSE]
categories <- as.integer(housing$Sat)
weights <- housing$Freq
terms <- c(colnames(X), paste0("cut[", 1:2, "|", 2:3, "]"))
stopifnot(nrow(X) == 72L, sum(weights) == 1681L, ncol(X) == 6L)
k <- ncol(X)
p <- k + 2L

# Direct derivatives of each observed category's CDF difference in the
# natural coordinates. The native fit uses a stable log decomposition.
evaluate <- function(theta) {
  eta <- as.numeric(X %*% theta[1:k])
  cuts <- theta[k + 1:2]
  score <- numeric(p)
  information <- matrix(0, p, p)
  likelihood <- 0
  for (i in seq_len(nrow(X))) {
    lower <- categories[i] - 1L
    upper <- categories[i]
    endpoints <- list(lower, upper)
    probability <- 0
    d_probability <- numeric(p)
    dd_probability <- matrix(0, p, p)
    for (side in 1:2) {
      bound <- endpoints[[side]]
      sign <- if (side == 1L) -1 else 1
      if (bound == 0L || bound == 3L) {
        probability <- probability + sign * (bound == 3L)
      } else {
        cdf <- plogis(cuts[bound] - eta[i])
        pdf <- cdf * (1 - cdf)
        direction <- c(-X[i, ], 0, 0)
        direction[k + bound] <- 1
        probability <- probability + sign * cdf
        d_probability <- d_probability + sign * pdf * direction
        dd_probability <- dd_probability + sign * pdf * (1 - 2 * cdf) * tcrossprod(direction)
      }
    }
    score <- score + weights[i] * d_probability / probability
    information <- information + weights[i] *
      (tcrossprod(d_probability / probability) - dd_probability / probability)
    likelihood <- likelihood + weights[i] * log(probability)
  }
  list(score = score, information = information, likelihood = likelihood)
}

theta <- initial <- c(coef(fit), fit$zeta)
for (iteration in 1:10) {
  checked <- evaluate(theta)
  if (max(abs(checked$score)) < 1e-10) break
  theta <- theta + as.numeric(solve(checked$information, checked$score))
}
stopifnot(max(abs(checked$score)) < 1e-10, max(abs(theta - initial)) < 5e-6,
  abs(checked$likelihood - as.numeric(logLik(fit))) < 1e-9)
V <- solve(checked$information)
stopifnot(max(abs(V - vcov(fit))) < 1e-6)
slope <- theta[1:k]
index <- as.numeric(X %*% slope)
cumulative <- sapply(theta[k + 1:2], function(cut) plogis(cut - index))
prob <- cbind(cumulative[, 1L], cumulative[, 2L] - cumulative[, 1L], 1 - cumulative[, 2L])
original <- rep(seq_len(nrow(X)), weights)
design <- data.frame(source_row = seq_along(original),
  data.frame(satisfaction = categories, X)[original, ])
se <- sqrt(diag(V))
z <- theta / se
estimates <- data.frame(term = terms, estimate = unname(theta), se = se, z = unname(z),
  probability = unname(2 * pnorm(-abs(z))), lower = unname(theta - qnorm(.975) * se),
  upper = unname(theta + qnorm(.975) * se))
covariance <- data.frame(row_term = rep(terms, each = p), column_term = rep(terms, p),
  value = as.vector(t(V)))
predictions <- data.frame(source_row = seq_along(original), index = index[original],
  low = prob[original, 1L], medium = prob[original, 2L], high = prob[original, 3L])
counts <- tabulate(categories[original], nbins = 3L)
null <- sum(counts * log(counts / length(original)))
lr <- 2 * (checked$likelihood - null)
fit_summary <- data.frame(n = length(original), low = counts[1], medium = counts[2], high = counts[3],
  log_likelihood = checked$likelihood, null_log_likelihood = null,
  likelihood_ratio = lr, lr_df = k, lr_p_value = pchisq(lr, k, lower.tail = FALSE))
stopifnot(dir.create(args[1L]))
outputs <- list(housing = design, estimates = estimates, covariance = covariance,
  predictions = predictions, fit = fit_summary)
for (name in names(outputs)) {
  write.csv(outputs[[name]], file.path(args[1L], paste0(name, ".csv")), row.names = FALSE)
}
cat("Housing reference: ", length(original), " rows, three ordered levels, MASS ",
  as.character(packageVersion("MASS")), "\n", sep = "")

# Evaluate effects on the observed design and differentiate the resulting
# averages numerically. Finite differences do not use native effect gradients.
averages <- function(parameters) {
  slopes <- parameters[1:k]
  zeta <- parameters[k + 1:2]
  index <- as.numeric(X %*% slopes)
  density <- sapply(zeta, function(cut) dlogis(cut - index))
  category_gradient <- cbind(-density[, 1L], density[, 1L] - density[, 2L], density[, 2L])
  continuous <- as.vector(outer(slopes, colSums(category_gradient * weights) / sum(weights)))

  probabilities <- function(level) {
    changed <- X
    changed[, "ContHigh"] <- level
    index <- as.numeric(changed %*% slopes)
    cumulative <- sapply(zeta, function(cut) plogis(cut - index))
    cbind(cumulative[, 1L], cumulative[, 2L] - cumulative[, 1L], 1 - cumulative[, 2L])
  }
  discrete <- colSums((probabilities(1) - probabilities(0)) * weights) / sum(weights)
  c(continuous, discrete)
}

derivative <- function(index, h) {
  offset <- numeric(p)
  offset[index] <- h
  (averages(theta + offset) - averages(theta - offset)) / (2 * h)
}

gradient <- sapply(seq_len(p), function(index) {
  d1 <- derivative(index, 1e-3)
  d2 <- derivative(index, 5e-4)
  d3 <- derivative(index, 2.5e-4)
  (64 * d3 - 20 * d2 + d1) / 45
})
effect <- averages(theta)
effect_se <- sqrt(diag(gradient %*% V %*% t(gradient)))
effect_z <- effect / effect_se
effect_report <- data.frame(
  effect = rep(c("continuous_derivative", "discrete_change_0_to_1"), c(3L * k, 3L)),
  category = c(rep(1:3, each = k), 1:3),
  predictor = c(rep(colnames(X), times = 3L), rep("ContHigh", 3L)),
  value = effect,
  standard_error = effect_se,
  statistic = effect_z,
  p_value = 2 * pnorm(-abs(effect_z)),
  confidence_lower = effect - qnorm(.975) * effect_se,
  confidence_upper = effect + qnorm(.975) * effect_se
)
stopifnot(max(abs(colSums(matrix(effect[seq_len(3L * k)], nrow = 3L, byrow = TRUE)))) < 1e-14,
  abs(sum(tail(effect, 3L))) < 1e-14)
write.csv(effect_report, file.path(args[1L], "effects.csv"), row.names = FALSE)

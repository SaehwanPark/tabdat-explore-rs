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

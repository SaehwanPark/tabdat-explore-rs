# Independent softmax fit on the historical binary32 income design.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2L, dir.exists(args[2L]))
options(digits = 17)
source <- scan(args[1L], quiet = TRUE)
stopifnot(length(source) == 1182L * 16L, all(is.finite(source)))
original <- matrix(source, ncol = 16L, byrow = TRUE)
mode <- original[, 1L]
stopifnot(identical(tabulate(mode, 4L), c(134L, 178L, 418L, 452L)))

float32 <- function(x) {
  readBin(writeBin(as.double(x), raw(), size = 4), "double", n = length(x), size = 4)
}
before <- float32(float32(original[, 16L]) / 1000)
after <- float32(before + .0001)
design <- cbind(1, before)
observed <- outer(mode, 1:4, "==")
fit <- nnet::multinom(factor(mode) ~ before, trace = FALSE, maxit = 1000, reltol = 1e-14)
stopifnot(fit$convergence == 0L)
theta <- as.vector(t(coef(fit)))
probabilities <- function(theta, x) {
  log_weight <- cbind(0, x %*% t(matrix(theta, nrow = 3L, byrow = TRUE)))
  weights <- exp(log_weight - apply(log_weight, 1L, max))
  weights / rowSums(weights)
}
for (iteration in 1:20) {
  prior <- probabilities(theta, design)
  fit$fitted.values <- prior
  information <- nnet:::multinomHess(fit, Z = design)
  score <- as.vector(crossprod(design, observed[, -1L] - prior[, -1L]))
  if (max(abs(score)) < 1e-10) break
  theta <- theta + drop(solve(information, score))
}
stopifnot(max(abs(score)) < 1e-10)
later <- probabilities(theta, cbind(1, after))
delta <- matrix(float32(10000 * (float32(later) - float32(prior))), ncol = 4L)
render <- function(x) as.vector(t(x))
rows <- data.frame(source_row = rep(seq_along(mode), each = 4L), category = rep(1:4, length(mode)),
  mode = rep(mode, each = 4L), income_before = rep(before, each = 4L), income_after = rep(after, each = 4L),
  p_old = render(prior), p_new = render(later), difference = render(delta))
summary <- data.frame(category = 1:4, count = length(mode), mean = colMeans(delta), std_dev = apply(delta, 2L, sd),
  minimum = apply(delta, 2L, min), maximum = apply(delta, 2L, max))
write.csv(rows, file.path(args[2L], "R_forward_rows.csv"), row.names = FALSE)
write.csv(summary, file.path(args[2L], "R_forward_summary.csv"), row.names = FALSE)

# The author refits just beach and pier on the shifted income.
selected <- mode <= 2
binary <- data.frame(y = mode[selected] == 1, income = after[selected])
reduced <- glm(y ~ income, family = binomial(), data = binary,
  control = glm.control(epsilon = 1e-13))
stopifnot(reduced$converged, nrow(binary) == 312L)
values <- coef(reduced)
binary_design <- model.matrix(reduced)
eta <- drop(binary_design %*% values)
weight <- plogis(eta) * plogis(-eta)
se <- sqrt(diag(solve(crossprod(binary_design, binary_design * weight))))
stopifnot(max(abs(se - sqrt(diag(vcov(reduced))))) < 1e-7)
write.csv(data.frame(observation_count = nrow(binary), log_likelihood = as.numeric(logLik(reduced)),
  likelihood_ratio = reduced$null.deviance - reduced$deviance, intercept = values[1L],
  intercept_se = se[1L], slope = values[2L], slope_se = se[2L]),
  file.path(args[2L], "R_forward_reduced.csv"), row.names = FALSE)

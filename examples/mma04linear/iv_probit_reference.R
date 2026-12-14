# From the example run directory supply the folder containing mma04p3iv.asc.
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE))
source(file.path(dirname(normalizePath(script)),
                 "../../crates/tabdat-stats/tests/fixtures/iv_probit/reference.R"))
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L)
options(digits = 17)
dat <- read.table(file.path(args[1], "mma04p3iv.asc"), col.names = c("y", "x", "z", "u", "v"))
stopifnot(nrow(dat) == 10000, all(is.finite(as.matrix(dat))))
event <- as.integer(dat$y > 0)
stopifnot(sum(event) == 7437L)
C <- matrix(1, nrow(dat), 1, dimnames = list(NULL, "intercept"))
# Independent ordinary probit under exogeneity by direct likelihood and Newton
# refinement. Work in the lower log tail to handle the saturated observations.
X <- cbind(C, x = dat$x)
d <- 2 * event - 1
objective <- function(b) -sum(pnorm(d * drop(X %*% b), log.p = TRUE))
grad <- function(b) {
  z <- d * drop(X %*% b)
  -drop(crossprod(X, d * exp(dnorm(z, log = TRUE) - pnorm(z, log.p = TRUE))))
}
naive <- optim(c(0,0), objective, grad, method = "BFGS", control = list(reltol = 1e-13))
stopifnot(naive$convergence == 0)
b <- naive$par
for (j in 1:4) {
  b <- b - solve(optimHess(b, objective, grad, control = list(ndeps = rep(1e-5,2))), grad(b))
}
stopifnot(max(abs(grad(b))) < 1e-7)
write.csv(data.frame(id = seq_len(nrow(dat)), y = dat$y, x = dat$x, z = dat$z,
                     event, naive = pnorm(drop(X %*% b))),
          "reference_inputs.csv", row.names = FALSE)
write.csv(data.frame(value = b), "reference_naive.csv", row.names = FALSE)
fit <- joint_fit(event, C, dat$x, dat$z)
for (mode in c("observed", "robust")) {
  result <- fit(mode)
  # Recover the conditional index as a linear function of [1,x,z] by
  # projection. Propagate a numerical derivative from structural units.
  W <- cbind(X, z = dat$z)
  conditional <- function(b) {
    v <- (dat$x - b[3] - dat$z * b[4]) / exp(b[5])
    eta <- cosh(b[6]) * (b[1] + b[2] * dat$x) + sinh(b[6]) * v
    drop(lm.fit(W, eta)$coefficients)
  }
  b <- result$estimates[, "value"]
  G <- vapply(1:6, function(j) {
    h <- numeric(6)
    h[j] <- 1e-4
    whole <- (conditional(b + h) - conditional(b - h)) / (2e-4)
    half <- (conditional(b + h/2) - conditional(b - h/2)) / 1e-4
    (4 * half - whole) / 3
  }, numeric(3))
  result$conditional_covariance <- G %*% result$covariance %*% t(G)
  se <- sqrt(diag(result$conditional_covariance))
  beta <- conditional(b)
  result$conditional_estimates <- cbind(value = beta, standard_error = se, statistic = beta/se,
    p_value = 2 * pnorm(-abs(beta/se)), confidence_lower = beta - qnorm(.975)*se,
    confidence_upper = beta + qnorm(.975)*se)
  result$metrics <- c(result$metrics, summary(lm(x ~ z, data = dat))$r.squared)
  print(signif(result$estimates, 8))
  print(signif(result$metrics, 8))
  for (name in names(result)) {
    write.csv(result[[name]], paste0("reference_", mode, "_", name, ".csv"), row.names = FALSE)
  }
}

# Plot the fitted structural probability and three conditional curves.
grid_x <- (-60:120) / 20
A <- b[1] + b[2] * grid_x
conditional_at <- function(z) {
  u <- (grid_x - b[3] - z * b[4]) / exp(b[5])
  pnorm(cosh(b[6]) * A + sinh(b[6]) * u)
}
grid <- data.frame(x = grid_x, fixed = pnorm(A), given_one = conditional_at(1),
                   given_two = conditional_at(2), given_three = conditional_at(3))
write.csv(grid, "reference_grid.csv", row.names = FALSE)

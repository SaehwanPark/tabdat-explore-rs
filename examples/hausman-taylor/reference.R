# Independent balanced Hausman–Taylor benchmark on the Cornwell–Rupert panel.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L, !file.exists(args[1L]))
library(plm)
data("Wages", package = "plm")
options(digits = 17)
source_rows <- transform(Wages,
  unit = rep(seq_len(595L), each = 7L), period = rep(seq_len(7L), 595L),
  exp2 = exp^2, south = as.integer(south == "yes"), smsa = as.integer(smsa == "yes"),
  married = as.integer(married == "yes"), bluecol = as.integer(bluecol == "yes"),
  union = as.integer(union == "yes"), sex = as.integer(sex == "female"),
  black = as.integer(black == "yes"))
structural <- lwage ~ wks + south + smsa + married + exp + exp2 + bluecol +
  ind + union + sex + black + ed
specification <- lwage ~ wks + south + smsa + married + exp + exp2 + bluecol +
  ind + union + sex + black + ed | bluecol + south + smsa + ind + sex + black |
  wks + married + union + exp + exp2
oracle <- plm(specification, data = source_rows, index = c("unit", "period"),
  model = "random", random.method = "ht", inst.method = "baltagi")
X <- model.matrix(structural, source_rows)
y <- source_rows$lwage
n <- nrow(X)
groups <- length(unique(source_rows$unit))
varying <- c("wks", "south", "smsa", "married", "exp", "exp2", "bluecol", "ind", "union")
exogenous_varying <- c("south", "smsa", "bluecol", "ind")
exogenous_invariant <- c("(Intercept)", "sex", "black")
stopifnot(n == 4165L, groups == 595L, ncol(X) == 13L)

unit_mean <- function(values) ave(values, source_rows$unit)
means <- apply(X, 2L, unit_mean)
mean_y <- unit_mean(y)
within <- (X - means)[, varying]
pilot <- lm.fit(within, y - mean_y)
component_target <- mean_y - as.numeric(means[, varying] %*% pilot$coefficients)
component_X <- X[, c(exogenous_invariant, "ed")]
component_Z <- X[, c(exogenous_invariant, exogenous_varying)]
component_fit <- lm.fit(qr.fitted(qr(component_Z), component_X), component_target)
component_errors <- component_target - as.numeric(component_X %*% component_fit$coefficients)
sigma_e_squared <- sum(pilot$residuals^2) / (n - groups)
sigma_total_squared <- sum(component_errors^2) / groups
sigma_u_squared <- (sigma_total_squared - sigma_e_squared) / (n / groups)
theta <- 1 - sqrt(sigma_e_squared / sigma_total_squared)

Z <- cbind(within, X[, exogenous_invariant], means[, exogenous_varying])
X_star <- X - theta * means
y_star <- y - theta * mean_y
instruments_qr <- qr(Z)
projected <- qr.fitted(instruments_qr, X_star)
beta <- lm.fit(projected, y_star)$coefficients
fitted_level <- as.numeric(X %*% beta)
fitted_transformed <- as.numeric(X_star %*% beta)
residual_level <- y - fitted_level
residual_transformed <- y_star - fitted_transformed
covariance <- sum(residual_transformed^2) / (n - ncol(X)) * solve(crossprod(projected))
sargan <- n * sum(qr.fitted(instruments_qr, residual_transformed)^2) / sum(residual_transformed^2)
df <- ncol(Z) - ncol(X)
components <- ercomp(oracle)
stopifnot(ncol(Z) == 16L, max(abs(coef(oracle) - beta)) < 1e-10,
  max(abs(vcov(oracle) - covariance)) < 1e-10,
  abs(components$sigma2[["idios"]] - sigma_e_squared) < 1e-12,
  abs(components$sigma2[["id"]] - sigma_u_squared) < 1e-12,
  abs(components$theta - theta) < 1e-12)

terms <- c("intercept", colnames(X)[-1L])
se <- unname(sqrt(diag(covariance)))
z <- unname(beta) / se
estimates <- data.frame(term = terms, estimate = unname(beta), se, z, p = 2 * pnorm(-abs(z)))
reference_covariance <- data.frame(row_term = rep(terms, each = ncol(X)),
  column_term = rep(terms, ncol(X)), value = as.vector(t(covariance)))
reference_rows <- data.frame(source_row = seq_len(n), unit = source_rows$unit,
  period = source_rows$period, fitted_level, fitted_transformed, residual_level, residual_transformed)
reference_fit <- data.frame(n, groups, periods = n / groups, instruments = ncol(Z),
  sigma_e_squared, sigma_u_squared, theta, residual_df = n - ncol(X),
  sargan, sargan_df = df, sargan_p = pchisq(sargan, df, lower.tail = FALSE))
outputs <- list(wages = source_rows[, c("unit", "period", "lwage", colnames(X)[-1L])],
  estimates = estimates, covariance = reference_covariance, rows = reference_rows, fit = reference_fit)
stopifnot(dir.create(args[1L]))
for (file in names(outputs)) {
  write.csv(outputs[[file]], file.path(args[1L], paste0(file, ".csv")), row.names = FALSE)
}
cat("Hausman–Taylor reference: ", n, " rows, ", groups, " units, ",
  ncol(Z), " instruments, plm ", as.character(packageVersion("plm")), "\n", sep = "")

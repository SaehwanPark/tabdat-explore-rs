# Independent R/plm reference for the EmplUK difference-GMM example.
# Usage: Rscript reference.R FRESH_OUTPUT_DIR
options(digits = 17)
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L, !file.exists(args[1L]), !dir.exists(args[1L]))
dir.create(args[1L], recursive = TRUE)

stopifnot(requireNamespace("plm", quietly = TRUE))
library(plm)
data("EmplUK", package = "plm")
source <- data.frame(
  firm = as.integer(EmplUK$firm),
  year = as.integer(EmplUK$year),
  y = log(as.numeric(EmplUK$emp)),
  wage = log(as.numeric(EmplUK$wage))
)
stopifnot(nrow(source) == 1031L, !anyDuplicated(source[c("firm", "year")]),
  all(is.finite(as.matrix(source))))

gmm_formula <- y ~ lag(y, 1) + wage | lag(y, 2:6) | wage
fit_one <- plm::pgmm(
  gmm_formula, data = source, index = c("firm", "year"),
  effect = "individual", transformation = "d", model = "onestep",
  collapse = TRUE
)
fit_two <- plm::pgmm(
  gmm_formula, data = source, index = c("firm", "year"),
  effect = "individual", transformation = "d", model = "twosteps",
  collapse = TRUE
)
stopifnot(length(fit_one$W) == 140L,
  sum(vapply(fit_one$W, nrow, 0L)) == 980L,
  sum(vapply(fit_one$residuals, function(x) sum(x != 0), 0L)) == 751L)

term_names <- c("L1.y", "wage")
rename_terms <- function(x) {
  out <- unname(x)
  names(out) <- term_names
  out
}
beta_one <- rename_terms(coef(fit_one))
beta_two <- rename_terms(coef(fit_two))

# pgmm stores a group-count multiplier in its initial weight. Recover the
# unscaled information inverse and estimate the level-error variance using
# the covariance of each unit's observed first-difference equations.
groups <- length(fit_one$W)
periods <- nrow(fit_one$model[[1]])
H <- 2 * diag(periods)
H[cbind(1:(periods - 1L), 2:periods)] <- -1
H[cbind(2:periods, 1:(periods - 1L))] <- -1
unit_years <- split(source$year, source$firm)
retained_rows <- lapply(names(fit_one$model), function(unit) {
  years <- as.integer(rownames(fit_one$model[[unit]]))
  available <- unit_years[[unit]]
  which(years %in% available & (years - 1L) %in% available &
    (years - 2L) %in% available)
})
retained_quadratic <- vapply(seq_along(fit_one$residuals), function(i) {
  selected <- retained_rows[[i]]
  residual <- as.numeric(fit_one$residuals[[i]][selected])
  as.numeric(crossprod(residual, solve(H[selected, selected, drop = FALSE], residual)))
}, 0)
stopifnot(sum(lengths(retained_rows)) == nobs(fit_one))
sigma2_one <- sum(retained_quadratic) / (nobs(fit_one) - length(term_names))
# Independent dense reconstruction of B confirms the plm normalization:
# B = solve(C' solve(sum_i W_i' H W_i) C) = fit_one$B1 * groups.
moment_matrix <- Reduce("+", lapply(fit_one$W, function(W) {
  crossprod(W, H %*% W)
}))
C <- Reduce("+", Map(function(W, yX) crossprod(W, yX[, -1L, drop = FALSE]),
  fit_one$W, fit_one$model))
B_direct <- solve(crossprod(C, solve(moment_matrix, C)))
stopifnot(max(abs(B_direct - fit_one$B1 * groups)) < 1e-12)
classical_one <- sigma2_one * B_direct

covariance <- list(
  one_step = classical_one,
  one_step_robust = plm::vcovHC(fit_one),
  two_step = vcov(fit_two),
  two_step_robust = plm::vcovHC(fit_two)
)
betas <- list(
  one_step = beta_one,
  one_step_robust = beta_one,
  two_step = beta_two,
  two_step_robust = beta_two
)

fit_rows <- lapply(names(covariance), function(mode) {
  b <- betas[[mode]]
  V <- covariance[[mode]]
  data.frame(mode = mode, term = term_names, estimate = as.numeric(b),
    se = sqrt(diag(V)), stringsAsFactors = FALSE)
})
fits <- do.call(rbind, fit_rows)

cov_rows <- lapply(names(covariance), function(mode) {
  V <- covariance[[mode]]
  do.call(rbind, lapply(seq_along(term_names), function(i) {
    data.frame(mode = mode, row_term = term_names[i],
      column_term = term_names, value = as.numeric(V[i, ]),
      stringsAsFactors = FALSE)
  }))
})
covariance_csv <- do.call(rbind, cov_rows)

# Reconstruct the exact retained first differences from the sorted source.
# These rows are also checked against pgmm's zero-padded internal matrices.
equation_rows <- list()
row_count <- 0L
firm_ids <- unique(source$firm)
for (firm in firm_ids) {
  panel <- source[source$firm == firm, ]
  for (k in 3:nrow(panel)) {
    if (panel$year[k] - panel$year[k - 1L] != 1L ||
        panel$year[k - 1L] - panel$year[k - 2L] != 1L) next
    row_count <- row_count + 1L
    x <- c(panel$y[k - 1L] - panel$y[k - 2L],
      panel$wage[k] - panel$wage[k - 1L])
    y_diff <- panel$y[k] - panel$y[k - 1L]
    fit1 <- sum(x * beta_one)
    fit2 <- sum(x * beta_two)
    equation_rows[[row_count]] <- data.frame(
      firm = as.integer(firm), year = as.integer(panel$year[k]),
      y_diff = y_diff, lag_y_diff = x[1L], wage_diff = x[2L],
      fit_one = fit1, fit_two = fit2,
      residual_one = y_diff - fit1, residual_two = y_diff - fit2,
      stringsAsFactors = FALSE
    )
  }
}
equations <- do.call(rbind, equation_rows)
stopifnot(nrow(equations) == 751L)

# Confirm source-row correspondence against plm's retained (non-padded)
# matrices rather than silently relying on reconstructed differences.
position <- 0L
for (i in seq_along(fit_one$model)) {
  panel <- source[source$firm == firm_ids[i], ]
  for (k in 3:nrow(panel)) {
    if (panel$year[k] - panel$year[k - 1L] != 1L ||
        panel$year[k - 1L] - panel$year[k - 2L] != 1L) next
    position <- position + 1L
    r <- match(as.character(panel$year[k]), rownames(fit_one$model[[i]]))
    stopifnot(!is.na(r),
      abs(fit_one$model[[i]][r, 1L] - equations$y_diff[position]) < 1e-12,
      abs(fit_one$model[[i]][r, 2L] - equations$lag_y_diff[position]) < 1e-12,
      abs(fit_one$model[[i]][r, 3L] - equations$wage_diff[position]) < 1e-12,
      abs(fit_one$residuals[[i]][r] - equations$residual_one[position]) < 1e-12,
      abs(fit_two$residuals[[i]][r] - equations$residual_two[position]) < 1e-12)
  }
}

g_one <- Reduce("+", Map(crossprod, fit_one$W, fit_one$residuals))
sargan_one <- as.numeric(crossprod(g_one, solve(moment_matrix, g_one))) / sigma2_one
sargan_df <- ncol(fit_one$W[[1L]]) - length(term_names)
hansen_two <- plm::sargan(fit_two, weights = "twosteps")
overid <- data.frame(
  mode = c("one_step", "two_step", "two_step_robust"),
  statistic = c(sargan_one, unname(hansen_two$statistic),
    unname(hansen_two$statistic)),
  df = c(sargan_df, unname(hansen_two$parameter),
    unname(hansen_two$parameter)),
  p_value = c(pchisq(sargan_one, sargan_df, lower.tail = FALSE), unname(hansen_two$p.value),
    unname(hansen_two$p.value)), stringsAsFactors = FALSE
)

write.csv(source, file.path(args[1L], "empluk.csv"), row.names = FALSE,
  quote = FALSE)
write.csv(fits, file.path(args[1L], "fits.csv"), row.names = FALSE,
  quote = FALSE)
write.csv(covariance_csv, file.path(args[1L], "covariance.csv"),
  row.names = FALSE, quote = FALSE)
write.csv(equations, file.path(args[1L], "equations.csv"), row.names = FALSE,
  quote = FALSE)
write.csv(overid, file.path(args[1L], "overid.csv"), row.names = FALSE,
  quote = FALSE)

cat(R.version.string, "; plm ", as.character(packageVersion("plm")),
  "; source records ", nrow(source), "; groups ", groups,
  "; retained equations ", nrow(equations), "\n", sep = "")
cat("one-step sigma2=", format(sigma2_one, digits = 17),
  "; one-step Sargan=", format(sargan_one, digits = 17),
  "; two-step Hansen=", format(unname(hansen_two$statistic), digits = 17), "\n",
  sep = "")

# Independent R/plm reference for twoways difference-GMM period effects.
# Usage: Rscript reference_periods.R FRESH_OUTPUT_DIR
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
stopifnot(nrow(source) == 1031L,
  !anyDuplicated(source[c("firm", "year")]),
  all(is.finite(as.matrix(source))))

fit <- plm::pgmm(
  y ~ lag(y, 1) + wage | lag(y, 2:5) | wage,
  data = source, index = c("firm", "year"), effect = "twoways",
  transformation = "d", model = "twosteps", collapse = TRUE
)
robust <- plm::vcovHC(fit)
raw_terms <- names(coef(fit))
period_years <- as.integer(raw_terms[-c(1L, 2L)])
stopifnot(nobs(fit) == 751L, ncol(fit$W[[1L]]) == 12L,
  length(period_years) == 7L,
  identical(period_years, 1978:1984))

# plm's seven coefficients are level-effect coefficients c_t, and its
# differenced dummy row is c_t - c_(t-1).  Native output names direct effects
# d_1978=c_1978, d_t=c_t-c_(t-1), so transform both estimates and covariance.
P <- matrix(0, nrow = 7L, ncol = 7L)
P[1L, 1L] <- 1
for (i in 2:7) {
  P[i, i] <- 1
  P[i, i - 1L] <- -1
}
transform <- diag(9L)
transform[3:9, 3:9] <- P
native_terms <- c("L1.y", "wage", paste0("D.time[", period_years, "]"))
native_beta <- as.numeric(transform %*% coef(fit))
native_covariance <- transform %*% robust %*% t(transform)
dimnames(native_covariance) <- list(native_terms, native_terms)
names(native_beta) <- native_terms

period_fits <- data.frame(term = native_terms, estimate = native_beta,
  se = sqrt(diag(native_covariance)), stringsAsFactors = FALSE)
period_covariance <- do.call(rbind, lapply(seq_along(native_terms), function(i) {
  data.frame(row_term = native_terms[i], column_term = native_terms,
    value = as.numeric(native_covariance[i, ]), stringsAsFactors = FALSE)
}))

firm_ids <- unique(source$firm)
unit_years <- split(source$year, source$firm)
retained <- lapply(names(fit$model), function(unit) {
  years <- as.integer(rownames(fit$model[[unit]]))
  available <- unit_years[[unit]]
  which(years %in% available & (years - 1L) %in% available &
    (years - 2L) %in% available)
})
stopifnot(sum(lengths(retained)) == nobs(fit))

equation_rows <- list()
equation_index <- 0L
for (i in seq_along(retained)) {
  years <- as.integer(rownames(fit$model[[i]]))
  for (r in retained[[i]]) {
    equation_index <- equation_index + 1L
    equation_rows[[equation_index]] <- data.frame(
      firm = as.integer(firm_ids[i]), year = years[r],
      fitted = fit$fitted.values[r, i], residual = fit$residuals[[i]][r],
      stringsAsFactors = FALSE
    )
  }
}
period_equations <- do.call(rbind, equation_rows)
stopifnot(nrow(period_equations) == 751L)

hansen <- plm::sargan(fit, weights = "twosteps")
ar1 <- plm::mtest(fit, order = 1L, vcov = robust)
ar2 <- plm::mtest(fit, order = 2L, vcov = robust)
period_diagnostics <- data.frame(
  kind = c("hansen", "ar1", "ar2"),
  statistic = c(unname(hansen$statistic), unname(ar1$statistic),
    unname(ar2$statistic)),
  p_value = c(unname(hansen$p.value), unname(ar1$p.value),
    unname(ar2$p.value)), stringsAsFactors = FALSE
)

write.csv(source, file.path(args[1L], "empluk.csv"), row.names = FALSE,
  quote = FALSE)
write.csv(period_fits, file.path(args[1L], "period_fits.csv"),
  row.names = FALSE, quote = FALSE)
write.csv(period_covariance, file.path(args[1L], "period_covariance.csv"),
  row.names = FALSE, quote = FALSE)
write.csv(period_equations, file.path(args[1L], "period_equations.csv"),
  row.names = FALSE, quote = FALSE)
write.csv(period_diagnostics, file.path(args[1L], "period_diagnostics.csv"),
  row.names = FALSE, quote = FALSE)

cat(R.version.string, "; plm ", as.character(packageVersion("plm")),
  "; source records ", nrow(source), "; retained equations ",
  nrow(period_equations), "; instruments ", ncol(fit$W[[1L]]), "\n", sep = "")

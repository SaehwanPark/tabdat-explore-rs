# Rscript sandwich_reference.R vietnam_ex1.dta qreg0902.dta OUTPUT_DIRECTORY
options(digits = 17)
args <- commandArgs(TRUE)
stopifnot(length(args) == 3)
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE)[1])
source(file.path(dirname(script), "../../crates/tabdat-stats/tests/fixtures/quantile-sandwich/reference.R"))
v <- foreign::read.dta(args[1], convert.factors = FALSE)
d <- foreign::read.dta(args[2], convert.factors = FALSE)
shared <- c("sex", "age", "farm", "hhsize", "lhhexp1", "lhhex12m")
stopifnot(nrow(d) == 5999, nrow(v) == 5999, !"commune" %in% names(d),
          identical(intersect(names(d), names(v)), shared))
for (k in shared) stopifnot(identical(v[[k]], d[[k]]))
rows <- data.frame(source_row = seq_len(nrow(v)), commune = v$commune,
                   lntotal = v$lhhexp1, lnmed = v$lhhex12m)
s <- na.omit(rows)
sizes <- table(s$commune)
stopifnot(nrow(s) == 5006, sum(s$lnmed == 0) == 2,
          length(sizes) == 194, min(sizes) == 1, max(sizes) == 39)
dir.create(args[3], showWarnings = FALSE, recursive = TRUE)
sink(file.path(args[3], "reference.csv"))
cat("case,path,expected\n")
for (percent in c(5, 10, 25, 50, 75, 90, 95)) {
  tau <- percent / 100
  x <- model.matrix(~ lntotal, s)
  y <- s$lnmed
  fit <- quantreg::rq(lnmed ~ lntotal, s, tau = tau, method = "br")
  iid <- summary(fit, se = "iid", covariance = TRUE, hs = TRUE)
  b <- as.vector(coef(fit))
  se <- sqrt(diag(iid$cov))
  z <- b / se
  loss <- function(u) sum(u * (tau - as.numeric(u < 0)))
  null <- loss(y - quantile(y, tau, type = 1, names = FALSE))
  base <- list(
    observation_count = nrow(s), quantile = tau, sparsity = 1 / iid$scale,
    bandwidth_probability = quantreg::bandwidth.rq(tau, nrow(s), hs = TRUE),
    check_loss = loss(residuals(fit)),
    coefficients = data.frame(
      value = b, standard_error = se, statistic = z, p_value = 2 * pnorm(-abs(z)),
      ci_lower = b - qnorm(.975) * se, ci_upper = b + qnorm(.975) * se
    ),
    covariance_matrix = iid$cov
  )
  cases <- list(iid = base, robust = compute(x, y, tau), cluster = compute(x, y, tau, s$commune))
  for (mode in names(cases)) {
    label <- paste0("q", percent, "_", mode)
    emit(label, cases[[mode]])
    cat(sprintf("%s,/null_check_loss,%.17g\n", label, null))
    cat(sprintf("%s,/pseudo_r_squared,%.17g\n", label, 1 - loss(residuals(fit)) / null))
  }
  rows[[paste0("q", percent)]] <- as.numeric(predict(fit, rows))
}
sink()
rows$residual95 <- rows$lnmed - rows$q95
# Round-trip each stored double, including the original binary32 inputs.
exact <- lapply(rows, function(v) ifelse(is.na(v), "", sprintf("%.17g", v)))
write.csv(as.data.frame(exact), file.path(args[3], "predictions.csv"),
          row.names = FALSE, quote = FALSE)
cat(R.version.string, "quantreg", as.character(packageVersion("quantreg")),
    "foreign", as.character(packageVersion("foreign")), "\n")

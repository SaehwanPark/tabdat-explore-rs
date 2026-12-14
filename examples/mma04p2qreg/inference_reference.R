# Rscript inference_reference.R vietnam_ex1.dta OUTPUT_DIRECTORY
options(digits = 17)
args <- commandArgs(TRUE)
stopifnot(length(args) == 2)
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE)[1])
source(file.path(dirname(script), "../../crates/tabdat-stats/tests/fixtures/quantile-sandwich/reference.R"))
original <- endsWith(args[1], ".dta")
d <- if (original) foreign::read.dta(args[1], convert.factors = FALSE) else read.csv(args[1])
rows <- data.frame(source_row = seq_len(nrow(d)), commune = d$commune, lntotal = d$lhhexp1,
                   lnmed = d$lhhex12m, farm = d$farm, hhsize = d$hhsize)
s <- na.omit(rows)
stopifnot(all(complete.cases(rows[-4])), all(rows$farm %in% 0:1))
if (original) {
  stopifnot(nrow(rows) == 5999, nrow(s) == 5006, sum(s$lnmed == 0) == 2,
            length(unique(s$commune)) == 194)
} else {
  stopifnot(nrow(rows) == 240, nrow(s) == 229, length(unique(s$commune)) == 24)
}
dir.create(args[2], showWarnings = FALSE, recursive = TRUE)
field <- function(prefix, path, value) {
  cat(sprintf("%s,%s,%.17g\n", label, paste(prefix, path, sep = "/"), value))
}
contrast <- function(prefix, w) {
  value <- sum(w * b)
  se <- sqrt(drop(w %*% V %*% w))
  z <- value / se
  field(prefix, "estimate", value)
  field(prefix, "standard_error", se)
  field(prefix, "statistic", z)
  field(prefix, "p_value", 2 * pnorm(-abs(z)))
  field(prefix, "ci_lower", value - qnorm(.975) * se)
  field(prefix, "ci_upper", value + qnorm(.975) * se)
}
wald <- function(prefix, R, rhs) {
  diff <- R %*% b - rhs
  stat <- drop(crossprod(diff, solve(R %*% V %*% t(R), diff)))
  field(prefix, "statistic", stat)
  field(prefix, "p_value", pchisq(stat, nrow(R), lower.tail = FALSE))
}
x <- model.matrix(~ lntotal + farm + hhsize, s)
current <- model.matrix(~ lntotal + farm + hhsize, rows)
sink(file.path(args[2], "reference.csv"))
cat("case,path,expected\n")
for (percent in c(25, 50, 75)) {
  tau <- percent / 100
  fit <- quantreg::rq(lnmed ~ lntotal + farm + hhsize, s, tau = tau, method = "br")
  b <- as.vector(coef(fit))
  cases <- list(iid = summary(fit, se = "iid", covariance = TRUE, hs = TRUE)$cov,
                robust = compute(x, s$lnmed, tau)$covariance_matrix,
                cluster = compute(x, s$lnmed, tau, s$commune)$covariance_matrix)
  for (mode in names(cases)) {
    label <- paste0("q", percent, "_", mode)
    V <- cases[[mode]]
    for (i in 1:4) {
      field("fit/coefficients", paste0(i - 1, "/value"), b[i])
      for (j in 1:4) field("fit/covariance_matrix", paste(i - 1, j - 1, sep = "/"), V[i, j])
    }
    contrast("profile", c(1, 9.3, 1, 5))
    contrast("difference", c(0, 0, 1, 1))
    wald("joint", diag(4)[3:4, ], c(0, 0))
    wald("unit", diag(4)[2, , drop = FALSE], 1)
  }
  se <- sqrt(rowSums((current %*% cases$cluster) * current))
  value <- drop(current %*% b)
  name <- paste0("q", percent)
  rows[[name]] <- value
  rows[[paste0(name, "_lower")]] <- value - qnorm(.95) * se
  rows[[paste0(name, "_upper")]] <- value + qnorm(.95) * se
  rows[[paste0("se", percent)]] <- se
}
sink()
exact <- lapply(rows, function(v) ifelse(is.na(v), "", sprintf("%.17g", v)))
write.csv(as.data.frame(exact), file.path(args[2], "profiles.csv"),
          row.names = FALSE, quote = FALSE)
cat(R.version.string, "quantreg", as.character(packageVersion("quantreg")),
    "foreign", as.character(packageVersion("foreign")), "\n")

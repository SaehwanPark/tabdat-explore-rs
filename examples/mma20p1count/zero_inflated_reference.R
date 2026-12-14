# Rscript zero_inflated_reference.R randdata.dta OUTPUT_DIRECTORY
options(digits = 17)
args <- commandArgs(TRUE)
stopifnot(length(args) == 2L)
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE)[1])
source(file.path(dirname(script), "../../crates/tabdat-stats/tests/fixtures/zero_inflated/reference.R"))
out <- args[2]
dir.create(out, recursive = TRUE, showWarnings = FALSE)
r <- foreign::read.dta(args[1], convert.factors = FALSE)
count <- c("logc", "idp", "lpi", "fmde", "physlm", "disea", "hlthg", "hlthf", "hlthp",
           "linc", "lfam", "educdec", "xage", "female", "child", "fchild", "black")
inflate <- c("logc", "idp", "physlm", "female", "child")
raw <- data.frame(source_row = seq_len(nrow(r)), person = r$zper, study_year = r$year,
                  y = r$mdvis, r[count])
d <- na.omit(raw)
d$unit <- d$person
missing <- which(!complete.cases(raw))
stopifnot(nrow(raw) == 20190L, identical(missing, c(9746L, 10153L, 10400L, 10859L)),
          identical(missing, which(is.na(raw$educdec))), nrow(d) == 20186L,
          !anyDuplicated(d[c("person", "study_year")]), length(unique(d$unit)) == 5908L,
          sum(d$y == 0) == 6308L, sum(d$y) == 57746L, max(d$y) == 77)
exact <- function(x) ifelse(is.na(x), "", sprintf("%.17g", x))
write.csv(as.data.frame(lapply(raw, exact)), file.path(out, "source.csv"),
          row.names = FALSE, quote = FALSE)

# The unrestricted constant ZIP matches the zero fraction and the
# positive-count sample mean. Its Poisson mean solves one scalar equation.
positive <- d$y[d$y > 0]
mu0 <- uniroot(function(m) m / (-expm1(-m)) - mean(positive), c(.001, 100), tol = 1e-13)$root
pi0 <- 1 - mean(d$y) / mu0
stopifnot(pi0 > 0, pi0 < 1)
null <- sum(log((1 - pi0) * dpois(d$y, mu0) + pi0 * (d$y == 0)))
# Profile at structural probability zero for the intercept-only NB2.
nb <- MASS::glm.nb(y ~ 1, data = d, control = glm.control(epsilon = 1e-12, maxit = 100))
score <- sum(d$y == 0) / dnbinom(0, mu = mean(d$y), size = nb$theta) - nrow(d)
stopifnot(score < 0)
cat("NB2 null structural probability right score at zero", score, "\n")
for (dist in c("poisson", "negbin")) {
  result <- zi_fit(d, count, inflate, dist)
  if (dist == "poisson") {
    result$stats <- c(result$stats, log_likelihood_null = null,
                      pseudo_r_squared = 1 - result$stats[["log_likelihood"]] / null)
  } else {
    result$stats <- c(result$stats, alpha = exp(tail(result$b, 1)))
  }
  write_zi_fit(if (dist == "poisson") "zip" else "zinb", result, out)
  cat(dist, "maximum coefficient change after pscl refinement", result$delta, "\n")
}
cat(R.version.string, "pscl", as.character(packageVersion("pscl")),
    "numDeriv", as.character(packageVersion("numDeriv")), "\n")

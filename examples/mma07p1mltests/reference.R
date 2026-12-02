# Independent Base R reference for the Chapter 7 Poisson likelihood tests.
# Usage: Rscript reference.R AUTHOR_ASC FRESH_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

raw <- read.table(args[1], header = FALSE, col.names = c("y", "x2", "x3", "x4"))
stopifnot(
  nrow(raw) == 200L,
  all(vapply(raw, is.numeric, logical(1))),
  all(is.finite(as.matrix(raw))),
  all(raw$y >= 0),
  all(raw$y == floor(raw$y))
)
source <- data.frame(
  source_row = seq_len(nrow(raw)),
  y = raw$y,
  x2 = raw$x2,
  x3 = raw$x3,
  x4 = raw$x4
)
n <- nrow(source)

# Refine the glm.fit result with the direct Poisson score and observed
# information so coefficient, likelihood and covariance values are evaluated
# at the same converged point.
fit_poisson <- function(design, response) {
  initial <- glm.fit(
    x = design,
    y = response,
    family = poisson(),
    control = glm.control(epsilon = 1e-12, maxit = 100)
  )
  stopifnot(isTRUE(initial$converged), identical(as.integer(initial$rank), ncol(design)))
  parameters <- unname(initial$coefficients)
  for (iteration in seq_len(8)) {
    eta <- drop(design %*% parameters)
    mean <- exp(eta)
    score <- drop(crossprod(design, response - mean))
    information <- crossprod(design * sqrt(mean))
    step <- solve(information, score)
    parameters <- parameters + step
    if (max(abs(step)) < 1e-13) {
      break
    }
  }
  eta <- drop(design %*% parameters)
  mean <- exp(eta)
  information <- crossprod(design * sqrt(mean))
  score <- drop(crossprod(design, response - mean))
  stopifnot(
    all(is.finite(parameters)),
    all(is.finite(mean)),
    max(abs(score)) < 1e-10
  )
  list(
    coefficients = parameters,
    mean = mean,
    information = information,
    covariance = solve(information),
    log_likelihood = sum(response * eta - mean - lgamma(response + 1))
  )
}

X_full <- cbind(1, source$x2, source$x3, source$x4)
X_A <- cbind(1, source$x2, source$x4)
X_B <- cbind(1, source$x2)
X_C <- cbind(1, source$x2, source$x3 + source$x4)
full <- fit_poisson(X_full, source$y)
restricted_A <- fit_poisson(X_A, source$y)
restricted_B <- fit_poisson(X_B, source$y)
restricted_C <- fit_poisson(X_C, source$y)

fits <- data.frame(
  model = c("full", "A", "B", "C"),
  observations = n,
  log_likelihood = c(
    full$log_likelihood,
    restricted_A$log_likelihood,
    restricted_B$log_likelihood,
    restricted_C$log_likelihood
  ),
  intercept = c(
    full$coefficients[1L],
    restricted_A$coefficients[1L],
    restricted_B$coefficients[1L],
    restricted_C$coefficients[1L]
  ),
  b2 = c(
    full$coefficients[2L],
    restricted_A$coefficients[2L],
    restricted_B$coefficients[2L],
    restricted_C$coefficients[2L]
  ),
  b3 = c(
    full$coefficients[3L],
    0,
    0,
    restricted_C$coefficients[3L]
  ),
  b4 = c(
    full$coefficients[4L],
    restricted_A$coefficients[3L],
    0,
    restricted_C$coefficients[3L]
  )
)

restriction <- list(
  A = list(
    R = matrix(c(0, 0, 1, 0), nrow = 1L),
    h = full$coefficients[3L],
    df = 1L,
    fit = restricted_A,
    full_design = X_full
  ),
  B = list(
    R = rbind(c(0, 0, 1, 0), c(0, 0, 0, 1)),
    h = full$coefficients[3:4],
    df = 2L,
    fit = restricted_B,
    full_design = X_full
  ),
  C = list(
    R = matrix(c(0, 0, 1, -1), nrow = 1L),
    h = full$coefficients[3L] - full$coefficients[4L],
    df = 1L,
    fit = restricted_C,
    full_design = X_full
  )
)

wald_statistic <- function(R, h) {
  as.numeric(crossprod(h, solve(R %*% full$covariance %*% t(R), h)))
}

score_rows_for <- function(case) {
  restricted_mean <- case$fit$mean
  row_score <- (source$y - restricted_mean) * case$full_design
  list(
    mean = restricted_mean,
    rows = row_score,
    total = drop(colSums(row_score)),
    information = crossprod(case$full_design * sqrt(restricted_mean)),
    opg = crossprod(row_score)
  )
}

score_test_for <- function(case) {
  score <- score_rows_for(case)
  direct <- as.numeric(crossprod(score$total, solve(score$information, score$total)))
  auxiliary <- lm.fit(x = score$rows, y = rep(1, n))
  stopifnot(all(is.finite(auxiliary$coefficients)))
  opg <- sum(auxiliary$fitted.values^2)
  list(
    information = direct,
    information_p = pchisq(direct, case$df, lower.tail = FALSE),
    opg = opg,
    opg_p = pchisq(opg, case$df, lower.tail = FALSE),
    score = score
  )
}

score_A <- score_test_for(restriction$A)
score_B <- score_test_for(restriction$B)
score_C <- score_test_for(restriction$C)

b3 <- full$coefficients[3L]
b4 <- full$coefficients[4L]
R_D <- matrix(c(0, 0, 1 / b4, -b3 / b4^2), nrow = 1L)
h_D <- b3 / b4 - 1
stopifnot(is.finite(b4), b4 != 0, is.finite(h_D))

tests <- data.frame(
  case = c("A", "B", "C", "D"),
  df = c(1L, 2L, 1L, 1L),
  wald = c(
    wald_statistic(restriction$A$R, restriction$A$h),
    wald_statistic(restriction$B$R, restriction$B$h),
    wald_statistic(restriction$C$R, restriction$C$h),
    wald_statistic(R_D, h_D)
  ),
  likelihood_ratio = c(
    2 * (full$log_likelihood - restricted_A$log_likelihood),
    2 * (full$log_likelihood - restricted_B$log_likelihood),
    2 * (full$log_likelihood - restricted_C$log_likelihood),
    2 * (full$log_likelihood - restricted_C$log_likelihood)
  ),
  score_information = c(score_A$information, score_B$information, score_C$information, score_C$information),
  score_opg = c(score_A$opg, score_B$opg, score_C$opg, score_C$opg)
)
tests$wald_p <- pchisq(tests$wald, tests$df, lower.tail = FALSE)
tests$likelihood_ratio_p <- pchisq(tests$likelihood_ratio, tests$df, lower.tail = FALSE)
tests$score_information_p <- pchisq(tests$score_information, tests$df, lower.tail = FALSE)
tests$score_opg_p <- pchisq(tests$score_opg, tests$df, lower.tail = FALSE)
tests <- tests[, c(
  "case", "df", "wald", "wald_p", "likelihood_ratio", "likelihood_ratio_p",
  "score_information", "score_information_p", "score_opg", "score_opg_p"
)]

restricted_rows_for <- function(case_name, score) {
  data.frame(
    case = case_name,
    source_row = source$source_row,
    mean = score$mean,
    score_intercept = score$rows[, 1L],
    score_x2 = score$rows[, 2L],
    score_x3 = score$rows[, 3L],
    score_x4 = score$rows[, 4L]
  )
}
restricted_rows <- rbind(
  restricted_rows_for("A", score_A$score),
  restricted_rows_for("B", score_B$score),
  restricted_rows_for("C", score_C$score)
)

covariance <- data.frame(
  parameter = c("intercept", "x2", "x3", "x4"),
  full$covariance,
  check.names = FALSE
)
names(covariance) <- c("parameter", "intercept", "x2", "x3", "x4")

write_numeric <- function(data, path) {
  formatted <- as.data.frame(lapply(
    data,
    function(column) if (is.numeric(column)) sprintf("%.17g", column) else column
  ))
  write.table(
    formatted, path, sep = ",", quote = FALSE, row.names = FALSE,
    col.names = TRUE
  )
}

dir.create(args[2])
write_numeric(source, file.path(args[2], "source.csv"))
write_numeric(fits, file.path(args[2], "fits.csv"))
write_numeric(tests, file.path(args[2], "tests.csv"))
write_numeric(restricted_rows, file.path(args[2], "restricted_rows.csv"))
write_numeric(covariance, file.path(args[2], "covariance.csv"))
cat(
  "observations", n, "full log likelihood", full$log_likelihood,
  "tests", nrow(tests), "\n"
)

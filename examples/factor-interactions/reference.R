# Rebuild the independent references from the existing synthetic binary fixture.
options(digits = 17)
root <- dirname(normalizePath(sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE)[1])))
data <- read.csv(file.path(root, "../binary-factor-design/binary_factor_data.csv"), na.strings = "")
data$region <- factor(data$region, levels = c("West", "East", "North"))
data$period <- factor(as.integer(data$id > 120))
data$treated <- as.integer(!is.na(data$x) & data$x > 0)
formula <- y ~ region * (x + treated + period)
sample <- data[complete.cases(data[c("region", "x", "y")]), ]
stopifnot(identical(sample$id, setdiff(1:240, c(5L, 12L, 18L))))
# Coefficient order follows the script. R places all main effects first.
order <- c("(Intercept)", "regionEast", "regionNorth", "x", "regionEast:x",
           "regionNorth:x", "treated", "regionEast:treated", "regionNorth:treated",
           "period1", "regionEast:period1", "regionNorth:period1")
matrix_for <- function(rows) model.matrix(delete.response(terms(formula)), rows)[, order]
X <- matrix_for(sample)
y <- sample$y
current <- data[complete.cases(data[c("region", "x")]), ]
Z <- matrix_for(current)
results <- list()
add <- function(kind, values) {
  results[[length(results) + 1L]] <<- data.frame(model, kind, t(as.numeric(values)))
}
for (model in c("regress", "logit", "probit")) {
  if (model == "regress") {
    fit <- lm(formula, sample)
    b <- coef(fit)[order]
    V <- vcov(fit)[order, order]
    stopifnot(df.residual(fit) == 225)
  } else {
    family <- binomial(link = model)
    fit <- glm(formula, sample, family = family, control = glm.control(epsilon = 1e-14, maxit = 100))
    b <- coef(fit)[order]
    prob <- family$linkinv
    slope <- family$mu.eta
    # Observed curvature, including the non-canonical probit link.
    for (iteration in 1:20) {
      eta <- drop(X %*% b)
      p <- prob(eta)
      a <- slope(eta) / (p * (1 - p))
      w <- if (model == "logit") p * (1 - p) else
        a * (dnorm(eta) + (y - p) * (eta + (1 - 2 * p) * a))
      score <- X * (a * (y - p))
      bread <- solve(crossprod(X, X * w))
      if (max(abs(colSums(score))) < 1e-12) break
      b <- b + drop(bread %*% colSums(score))
    }
    stopifnot(max(abs(colSums(score))) < 1e-12)
    if (model == "probit") score <- rowsum(score, sample$cluster)
    V <- bread %*% crossprod(score) %*% bread * nrow(score) / (nrow(score) - 1)
    # Independent matrix reconstruction for each contrast and for the two
    # slopes. Differentiate their sample averages numerically in beta.
    effects <- function(beta) {
      at <- function(rows) mean(prob(drop(matrix_for(rows) %*% beta)))
      fixed <- function(name, value) {
        rows <- sample
        rows[[name]][] <- value
        at(rows)
      }
      derivative <- function(name) {
        changed <- sample
        changed[[name]] <- changed[[name]] + 1
        dx <- matrix_for(changed) - X
        mean(slope(drop(X %*% beta)) * drop(dx %*% beta))
      }
      c(derivative("x"), derivative("treated"),
        fixed("treated", 1) - fixed("treated", 0),
        fixed("region", "East") - fixed("region", "West"),
        fixed("region", "North") - fixed("region", "West"),
        fixed("period", "1") - fixed("period", "0"))
    }
    h <- 1e-5
    jac <- apply(diag(length(b)), 2, function(d) (effects(b+h*d) - effects(b-h*d))/(2*h))
    add("effects", c(effects(b), sqrt(diag(jac %*% V %*% t(jac)))))
  }
  add("beta", b)
  for (i in seq_along(b)) add(paste0("cov", i), V[i, ])
  # The first and last observations of each period, plus the missing outcome.
  for (id in c(1, 2, 3, 18, 119, 120, 121, 122, 123, 238, 239, 240)) {
    z <- Z[current$id == id, ]
    eta <- sum(z * b)
    values <- rep(0, 12)
    values[1] <- eta
    if (model != "regress") {
      se <- sqrt(drop(z %*% V %*% z))
      values[2:5] <- c(prob(eta), slope(eta) * se, prob(eta + qnorm(c(.025, .975)) * se))
    }
    add(paste0("row", id), values)
  }
}
write.table(do.call(rbind, results), file.path(root, "reference.csv"),
            sep = ",", row.names = FALSE, col.names = FALSE, quote = FALSE)

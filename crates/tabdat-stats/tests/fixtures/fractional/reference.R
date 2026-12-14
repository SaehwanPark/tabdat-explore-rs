# Independent fractional-response check. Use GLM only for the point estimates.
# Its default dispersion estimate and expected-information SEs do not apply here.
fit_share <- function(y, X, link, group = NULL) {
  stopifnot(all(is.finite(X)), all(is.finite(y)), all(y >= 0 & y <= 1))
  n <- length(y)
  family <- quasibinomial(link = link)
  fit <- glm.fit(X, y, family = family, control = glm.control(epsilon = 1e-14, maxit = 100))
  stopifnot(fit$converged, fit$rank == ncol(X))
  b <- coef(fit)
  # The deviance can round flat before the probit coefficients stabilize.
  # Restart Fisher scoring from each returned estimate and check its step.
  for (pass in seq_len(20)) {
    again <- glm.fit(X, y, family = family, start = b, intercept = "_cons" %in% colnames(X),
                     control = glm.control(epsilon = 1e-14, maxit = 100))
    step <- max(abs(coef(again) - b))
    b <- coef(again)
    if (step < 1e-13) break
  }
  stopifnot(step < 1e-13)
  share <- function(eta) if (link == "logit") plogis(eta) else pnorm(eta)
  density <- function(eta) if (link == "logit") dlogis(eta) else dnorm(eta)
  scores <- function(b) {
    eta <- drop(X %*% b)
    p <- share(eta)
    X * ((y - p) * density(eta) / (p * (1 - p)))
  }
  # Richardson differences of the score sum give observed, not expected,
  # curvature. Differentiate in each original, unstandardized predictor unit.
  deriv <- function(j, step) {
    delta <- numeric(length(b))
    delta[j] <- step
    colSums(scores(b + delta) - scores(b - delta)) / (2 * step)
  }
  H <- -vapply(seq_along(b), function(j) {
    h <- 1e-3 / max(1, max(abs(X[, j])))
    (4 * deriv(j, h / 2) - deriv(j, h)) / 3
  }, numeric(length(b)))
  B <- solve((H + t(H)) / 2)
  U <- scores(b)
  stopifnot(max(abs(B %*% colSums(U))) < 1e-11)
  if (!is.null(group)) U <- rowsum(U, group)
  units <- nrow(U)
  V <- B %*% crossprod(U) %*% B * units / (units - 1)
  se <- sqrt(diag(V))
  z <- b / se
  z95 <- qnorm(0.975)
  inference <- cbind(value = b, standard_error = se, statistic = z,
                     p_value = 2 * pnorm(-abs(z)),
                     confidence_lower = b - z95 * se, confidence_upper = b + z95 * se)
  eta <- drop(X %*% b)
  p <- share(eta)
  error <- sqrt(rowSums((X %*% V) * X))
  predictions <- cbind(xb = eta, mean = p, se = density(eta) * error,
                       lo = share(eta - z95 * error), hi = share(eta + z95 * error))
  slopes <- which(colnames(X) != "_cons")
  wald <- drop(crossprod(b[slopes], solve(V[slopes, slopes, drop = FALSE], b[slopes])))
  objective <- function(mu) sum(y * log(mu) + (1 - y) * log1p(-mu))
  null <- if (length(slopes) == ncol(X)) 0.5 else mean(y)
  metrics <- c(response_mean = mean(y), quasi_log_likelihood = objective(p),
               null_quasi_log_likelihood = objective(null), mean_squared_error = mean((y - p)^2),
               wald = wald, wald_p_value = pchisq(wald, length(slopes), lower.tail = FALSE))
  list(metrics = metrics, inference = inference, covariance = V, predictions = predictions)
}

if (sys.nframe() == 0L) {
  # From this directory run Rscript reference.R.
  # Include endpoints, small positive and near-one fractions, and unequal clusters.
  options(digits = 17)
  i <- 1:43
  y <- ((13L * i + 3L * i^2 + 2L) %% 21L) / 20
  y[c(1, 16, 33, 42)] <- c(0, 1, 0.0001, 0.9999)
  x <- ((3L * i - 1L) %% 11L - 5) / 4
  d <- as.integer(i %% 5L >= 3L)
  g <- i %% 7L
  write.csv(data.frame(y, x, d, g), "design.csv", row.names = FALSE)
  lines <- list()
  for (link in c("logit", "probit")) {
    for (intercept in c(TRUE, FALSE)) {
      X <- if (intercept) cbind("_cons" = 1, x, d) else cbind(x, d)
      for (cluster in c(FALSE, TRUE)) {
        fit <- fit_share(y, X, link, if (cluster) g)
        # Row-major coefficient inference and covariance, then three predictions.
        values <- c(fit$metrics, t(fit$inference), t(fit$covariance),
                    t(fit$predictions[c(1, 12, 37), 2:5]))
        lines <- append(lines, paste(c(link, as.integer(intercept), as.integer(cluster),
                                       sprintf("%.17g", values)), collapse = ","))
      }
    }
  }
  writeLines(unlist(lines), "fits.csv")
}

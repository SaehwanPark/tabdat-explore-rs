# Fit in structural coordinates by direct joint optimization. The Rust fit
# uses a reduced probit and an independent Gaussian regression instead.
joint_fit <- function(y, C, x, z) {
  stopifnot(all(is.finite(c(y, C, x, z))), all(y %in% 0:1))
  X <- cbind(C, x)
  Z <- cbind(C, z)
  k <- ncol(X)
  n <- nrow(X)
  d <- 2 * y - 1
  par_names <- c(colnames(X), paste0("first:", colnames(Z)), "lnsigma", "athrho")
  eval_model <- function(b, need_scores = FALSE) {
    A <- drop(X %*% b[1:k])
    first <- drop(Z %*% b[k + 1:k])
    log_sd <- b[2*k + 1]
    t <- b[2*k + 2]
    v <- (x - first) * exp(-log_sd)
    eta <- cosh(t) * A + sinh(t) * v
    logp <- pnorm(d * eta, log.p = TRUE)
    ll <- dnorm(x, mean = first, sd = exp(log_sd), log = TRUE) + logp
    if (!need_scores) return(ll)
    m <- d * exp(dnorm(eta, log = TRUE) - logp)
    scores <- cbind(X * (m * cosh(t)), Z * ((v - m * sinh(t)) * exp(-log_sd)),
                    v^2 - 1 - m * sinh(t) * v, m * (sinh(t)*A + cosh(t)*v))
    colnames(scores) <- par_names
    list(scores = scores, ll = ll, eta = eta, v = v, A = A, first = first, logp = logp)
  }
  objective <- function(b) -sum(eval_model(b))
  gradient <- function(b) -colSums(eval_model(b, TRUE)$scores)
  # Finite differences of the full gradient, in the original units.
  derivative <- function(fn, b) {
    step <- function(i, h) {
      v <- numeric(length(b))
      v[i] <- h
      (fn(b + v) - fn(b - v)) / (2 * h)
    }
    vapply(seq_along(b), function(i) (4 * step(i, 5e-5) - step(i, 1e-4)) / 3,
           numeric(length(fn(b))))
  }
  # Start under exogeneity, not at a transformed reduced form.
  first <- lm.fit(Z, x)
  init <- c(rep(0, k), coef(first), log(sqrt(mean(first$residuals^2))), 0)
  fit <- optim(init, objective, gradient, method = "BFGS",
               control = list(reltol = 1e-13, maxit = 500))
  stopifnot(fit$convergence == 0)
  b <- fit$par
  for (it in 1:5) {
    change <- solve(derivative(gradient, b), gradient(b))
    b <- b - change
    if (max(abs(change)) < 1e-13) break
  }
  names(b) <- par_names
  H <- derivative(gradient, b)
  B <- chol2inv(chol((H + t(H)) / 2))
  f <- eval_model(b, TRUE)
  stopifnot(max(abs(B %*% gradient(b))) < 1e-11, objective(b) <= fit$value + 1e-9)
  # Independent numerical Jacobian of the structural and conditional indices.
  D <- derivative(function(b) {
    a <- eval_model(b, TRUE)
    c(a$A, a$eta)
  }, b)
  function(mode, groups = NULL) {
    U <- f$scores
    if (mode == "cluster") U <- rowsum(U, groups)
    units <- nrow(U)
    V <- if (mode == "observed") B else B %*% crossprod(U) %*% B * units / (units - 1)
    dimnames(V) <- list(par_names, par_names)
    se <- sqrt(diag(V))
    crit <- qnorm(0.975)
    zstat <- b/se
    estimates <- cbind(value = b, standard_error = se, statistic = zstat,
                       p_value = 2*pnorm(-abs(zstat)), confidence_lower = b - crit * se,
                       confidence_upper = b + crit * se)
    u <- c(f$A, f$eta)
    index_se <- sqrt(rowSums((D %*% V) * D))
    probabilities <- cbind(pr = pnorm(u), se = dnorm(u) * index_se,
                           lo = pnorm(u - crit * index_se), hi = pnorm(u + crit * index_se))
    predictions <- cbind(xb = f$A, first = f$first, probabilities[1:n, ], probabilities[n + 1:n, ])
    colnames(predictions)[7:10] <- paste0("conditional_", colnames(probabilities))
    metrics <- c(log_likelihood = sum(f$ll), conditional_log_likelihood = sum(f$logp),
                 first_stage_log_likelihood = sum(f$ll - f$logp),
                 sigma = exp(b[2*k + 1]), rho = tanh(b[2*k + 2]),
                 first_stage_chi2 = zstat[2*k]^2, exogeneity_chi2 = zstat[2*k + 2]^2,
                 brier_score = mean((y - pnorm(f$eta))^2))
    list(estimates = estimates, covariance = V, predictions = predictions, metrics = unname(metrics))
  }
}

if (sys.nframe() == 0L) {
  # From the fixture directory run Rscript reference.R.
  options(digits = 17)
  set.seed(1408)
  n <- 144
  z <- rnorm(n)
  w <- rnorm(n)
  v <- rnorm(n)
  x <- 0.7 - 0.9 * z + 0.4 * w + 1.1 * v
  u <- -0.45 * v + sqrt(1 - 0.45^2) * rnorm(n)
  y <- as.integer(-0.25 + 0.25 * w + 0.55 * x + u > 0)
  g <- seq_len(n) %% 17
  write.csv(data.frame(y,w,x,z,g), "design.csv", row.names = FALSE)
  expected <- character()
  for (intercept in c(TRUE, FALSE)) {
    C <- if (intercept) cbind(intercept = 1, w) else cbind(w)
    fit <- joint_fit(y, C, x, z)
    for (mode in c("observed", "robust", "cluster")) {
      f <- fit(mode, g)
      numbers <- c(f$metrics, t(f$estimates), t(f$covariance),
                   t(f$predictions[c(1, 41, 100, 144), ]))
      expected <- c(expected, paste(c(as.integer(intercept), mode, sprintf("%.17g", numbers)), collapse = ","))
    }
  }
  writeLines(expected, "fits.csv")
}

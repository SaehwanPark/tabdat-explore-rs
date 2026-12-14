# Independent zero-inflated count references. No R code runs in TabDat.
# pscl provides the ML starting solution. Polish its likelihood equations
# using a numerical Jacobian and check the final joint information separately.
zi_fit <- function(data, count, inflate, dist, intercept = TRUE) {
  rhs <- function(vars) paste(c(if (!intercept) "0", vars), collapse = " + ")
  f <- as.formula(paste("y ~", rhs(count), "|", rhs(inflate)))
  x <- model.matrix(as.formula(paste("~", rhs(count))), data)
  z <- model.matrix(as.formula(paste("~", rhs(inflate))), data)
  nb <- dist == "negbin"
  n <- nrow(x)
  y <- data$y
  fit <- pscl::zeroinfl(f, data = data, dist = dist,
    control = pscl::zeroinfl.control(maxit = 400, reltol = 1e-13))
  stopifnot(fit$converged)
  b0 <- c(coef(fit, model = "count"), coef(fit, model = "zero"),
          if (nb) -log(fit$theta))
  names(b0) <- NULL
  k <- ncol(x)
  m <- ncol(z)
  components <- function(b) {
    xb <- as.vector(x %*% b[seq_len(k)])
    zg <- as.vector(z %*% b[k + seq_len(m)])
    mu <- exp(xb)
    pi <- plogis(zg)
    size <- if (nb) exp(-b[k + m + 1]) else Inf
    f <- if (nb) dnbinom(y, size = size, mu = mu) else dpois(y, mu)
    p <- (y == 0) * pi + (1 - pi) * f
    list(xb = xb, mu = mu, pi = pi, size = size, loglik = log(p),
         posterior = (y == 0) * pi / p)
  }
  contributions <- function(b) components(b)$loglik
  scores <- function(b) {
    c <- components(b)
    size <- c$size
    mu <- c$mu
    w <- 1 - c$posterior
    score <- cbind(x * (w * (y - mu) / (1 + mu / size)), z * (c$posterior - c$pi))
    if (nb) {
      ds <- digamma(y + size) - digamma(size) + log(size / (mu + size)) +
        1 - (size + y) / (mu + size)
      score <- cbind(score, -w * size * ds)
    }
    score
  }
  gradient <- function(b) colSums(scores(b))
  b <- b0
  for (i in seq_len(6)) {
    H <- -numDeriv::jacobian(gradient, b, method.args = list(r = 3))
    step <- solve(H, gradient(b))
    b <- b + step
    if (max(abs(step)) < 1e-10) break
  }
  c <- components(b)
  H <- -numDeriv::jacobian(gradient, b)
  H <- (H + t(H)) / 2
  stopifnot(max(abs(gradient(b))) < 1e-7, min(eigen(H, symmetric = TRUE)$values) > 0,
            abs(sum(c$loglik) - as.numeric(logLik(fit))) < 1e-5)
  bread <- solve(H)
  S <- scores(b)
  if (n < 1000) {
    fd <- numDeriv::jacobian(contributions, b)
    stopifnot(max(abs(fd - S)) < 2e-6)
  }
  sg <- rowsum(S, data$unit)
  g <- nrow(sg)
  v <- list(nonrobust = bread, robust = bread %*% crossprod(S) %*% bread * n / (n - 1),
            cluster = bread %*% crossprod(sg) %*% bread * g / (g - 1))
  mean <- (1 - c$pi) * c$mu
  variance <- mean * (1 + c$mu * (c$pi + 1 / c$size))
  p <- length(b)
  ll <- sum(c$loglik)
  pmf <- function(j) {
    prob <- if (nb) dnbinom(j, size = c$size, mu = c$mu) else dpois(j, c$mu)
    (1 - c$pi) * prob + c$pi * (j == 0)
  }
  predictions <- data.frame(xb = c$xb, n = mean, pr = c$pi, pmf0 = pmf(0),
    pmf2 = pmf(2), cdf2 = pmf(0) + pmf(1) + pmf(2),
    residuals = y - mean, pearson = (y - mean) / sqrt(variance))
  list(b = b, v = v, predictions = predictions,
       delta = max(abs(b0 - b)),
       stats = c(observation_count = n, log_likelihood = ll, observed_zeros = sum(y == 0),
         expected_zeros = sum(pmf(0)), pearson_chi2 = sum(predictions$pearson^2),
         aic = 2 * p - 2 * ll, bic = log(n) * p - 2 * ll))
}

write_zi_fit <- function(case, result, folder) {
  paths <- character()
  values <- numeric()
  emit <- function(path, value) {
    paths <<- c(paths, path)
    values <<- c(values, value)
  }
  for (name in names(result$stats)) emit(paste0("/", name), result$stats[[name]])
  for (mode in names(result$v)) {
    V <- result$v[[mode]]
    b <- result$b
    for (i in seq_along(b)) {
      se <- sqrt(V[i, i])
      z <- b[i] / se
      coef <- c(value = b[i], standard_error = se, statistic = z,
                p_value = 2 * pnorm(-abs(z)),
                confidence_lower = b[i] - qnorm(.975) * se,
                confidence_upper = b[i] + qnorm(.975) * se)
      for (key in names(coef)) {
        emit(paste(mode, "coefficients", i - 1, key, sep = "/"), coef[[key]])
      }
      for (j in seq_along(b)) {
        emit(paste(mode, "covariance_matrix", i - 1, j - 1, sep = "/"), V[i, j])
      }
    }
  }
  exact <- function(x) sprintf("%.17g", x)
  write.csv(data.frame(path = paths, value = exact(values)),
            file.path(folder, paste0(case, "_ref.csv")), row.names = FALSE, quote = FALSE)
  pred <- result$predictions
  active <- if (nrow(pred) < 1000) c(1:5, 50, 103, 250, 312, nrow(pred)) else seq_len(nrow(pred))
  rows <- data.frame(i = active - 1L, lapply(pred[active, ], exact))
  write.csv(rows, file.path(folder, paste0(case, "_pred.csv")), row.names = FALSE, quote = FALSE)
}

if (sys.nframe() == 0L) {
  args <- commandArgs(TRUE)
  stopifnot(length(args) == 1L, dir.exists(args[1]))
  setwd(args[1])
  set.seed(212004)
  n <- 480
  x <- rnorm(n)
  z <- runif(n, -2, 2)
  w <- as.numeric(runif(n) > .4)
  unit <- sample(rep(seq_len(60), 8))
  mu <- exp(.55 + .3 * x - .27 * w)
  pi <- plogis(-.8 + 1.25 * z - .2 * x)
  y <- rnbinom(n, mu = mu, size = 2)
  y[runif(n) < pi] <- 0
  d <- data.frame(y = y, x = x, w = w, z = z, unit = unit)
  write.csv(d, "inputs.csv", quote = FALSE, row.names = FALSE)
  d <- read.csv("inputs.csv")
  for (dist in c("poisson", "negbin")) {
    for (intercept in c(TRUE, FALSE)) {
      result <- zi_fit(d, c("x", "w"), c("z", "x"), dist, intercept)
      label <- paste0(dist, if (intercept) "" else "_nc")
      write_zi_fit(label, result, ".")
    }
  }
}

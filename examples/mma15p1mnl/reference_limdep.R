# Run after reference_mlogit.R in a fresh working directory. This audit
# consumes only the independent R/nnet results and the source income column.
options(digits = 17, warn = 2)
r <- read.csv("R_quantities.csv")
b <- r$value[r$quantity == "coefficient_value"]
cov_rows <- subset(r, quantity == "covariance")
stopifnot(length(b) == 6, nrow(cov_rows) == 36)
V <- matrix(NA_real_, 6, 6)
V[cbind(cov_rows$i + 1L, cov_rows$j + 1L)] <- cov_rows$value
stopifnot(all(is.finite(V)), max(abs(V-t(V))) < 1e-12)
d <- read.csv("Nldata.csv")
X <- cbind(1, d$income / 1000)
Y <- model.matrix(~ factor(d$mode) - 1)
x <- colMeans(X)
# The log identifies the three binary OLS starts and five iterations.
# Reconstruct the five score evaluations, counting the initial fit as one.
initial <- as.vector(qr.solve(X, Y[, -1]))
b4 <- initial
for (iteration in 1:5) {
  w <- cbind(1, exp(X %*% matrix(b4, 2)))
  P <- w / rowSums(w)
  score <- as.vector(crossprod(X, (Y - P)[, -1]))
  info <- matrix(0, 6, 6)
  for (j in 1:3) for (k in 1:3) {
    weight <- P[, j+1] * ((j == k) - P[, k+1])
    info[2*j - 1:0, 2*k - 1:0] <- crossprod(X, X * weight)
  }
  V4 <- solve(info)
  step <- drop(V4 %*% score)
  if (iteration < 5L) b4 <- b4 + step
}
stopifnot(max(abs(b4 + step - b)) < 1e-11, max(abs(b4 - b)) > 1e-9)
write.csv(data.frame(start = initial, historical = b4, se = sqrt(diag(V4))),
          "R_iterations.csv", row.names = FALSE)
prob <- function(theta) {
  u <- c(0, matrix(theta, ncol = 2L, byrow = TRUE) %*% x)
  w <- exp(u - max(u))
  w / sum(w)
}
effect <- function(theta, j) {
  p <- prob(theta)
  slope <- c(0, theta[seq(j, 6, by = 2)])
  p * (slope - sum(p * slope))
}
gradient_terms <- function(theta, j) {
  p <- prob(theta)
  A <- (diag(p) - tcrossprod(p))[, -1]
  slope <- c(0, theta[seq(j, 6, by = 2)])
  centered <- slope - sum(p * slope)
  direct <- kronecker(A, t(diag(2)[j, ]))
  probability <- kronecker(centered * A, t(x))
  average <- -kronecker(tcrossprod(p, (p * centered)[-1]), t(x))
  list(analytic = direct + probability + average,
       reversed = direct - probability + average)
}
rows <- lapply(1:2, function(j) {
  # Richardson extrapolation of the complete effect, independent of how
  # the product rule is expanded below and in the application.
  G <- sapply(seq_along(b), function(i) {
    h <- 1e-4 * (1 + abs(b[i]))
    derivative <- function(h) {
      change <- numeric(6)
      change[i] <- h
      (effect(b+change, j) - effect(b-change, j)) / (2*h)
    }
    (4*derivative(h/2) - derivative(h)) / 3
  })
  analytic <- gradient_terms(b, j)$analytic
  # Diagnostic counterfactual only. A minus on dP * centered slope
  # reproduces the old printed SEs but violates probability adding up.
  reversed <- gradient_terms(b4, j)$reversed
  stopifnot(max(abs(G - analytic)) < 1e-10,
            max(abs(colSums(G))) < 1e-10, max(abs(colSums(reversed))) > 1e-3)
  se <- function(D) sqrt(diag(D %*% V %*% t(D)))
  value <- effect(b, j)
  z <- value / se(G)
  historical <- effect(b4, j)
  reversed_se <- sqrt(diag(reversed %*% V4 %*% t(reversed)))
  historical_z <- historical / reversed_se
  data.frame(category = 0:3, name = c("one", "ydiv1000")[j], probability = prob(b),
             value = value, standard_error = se(G), statistic = z,
             p_value = 2 * pnorm(-abs(z)), confidence_lower = value - qnorm(.975) * se(G),
             confidence_upper = value + qnorm(.975) * se(G),
             historical = historical, reversed_se = reversed_se, reversed_z = historical_z,
             reversed_p = 2 * pnorm(-abs(historical_z)))
})
write.csv(do.call(rbind, rows), "R_limdep.csv", row.names = FALSE)

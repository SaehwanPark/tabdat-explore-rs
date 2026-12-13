# Development-only numerical control. Run Rscript reference.R in this directory.
options(digits = 17)
id <- rep(1:13, 1 + (1:13) %% 5)
i <- seq_along(id)
x <- sin(i * 1.17) + id / 15
z <- cos(i * .71) - (i %% 3) / 5
y <- exp(.4 - .31 * x + .38 * z) + .44 * sin(id) + 1.15 * cos(2.21 * i)
d <- data.frame(id, y, x, z)
d <- d[order((i * 13) %% 47), ]
d$id[4] <- d$y[7] <- d$x[11] <- d$z[20] <- NA
write.csv(d, "input.csv", row.names = FALSE, na = "", quote = FALSE)
d <- read.csv("input.csv")
keep <- complete.cases(d)
v <- d[keep, ]
stopifnot(min(v$y) < 0, min(table(v$id)) == 1)
fit <- nls(y ~ exp(a + b*x + c*z), data = v, start = list(a = .5, b = -.2, c = .2),
           control = nls.control(tol = 1e-7, maxiter = 300))
b <- coef(fit)
mu <- fitted(fit)
r <- v$y - mu
j <- model.matrix(~ x + z, v) * mu
# Base-R nls uses numerical derivatives. Refine via exact normal equations
# and the full observed Hessian, independently of the production GN step.
for (iteration in 1:5) {
  h <- crossprod(j, j - model.matrix(~ x + z, v) * r)
  b <- b + drop(solve(h, crossprod(j, r)))
  mu <- exp(drop(model.matrix(~ x + z, v) %*% b))
  r <- v$y - mu
  j <- model.matrix(~ x + z, v) * mu
}
stopifnot(max(abs(coef(fit) - b)) < 2e-7, min(eigen(h)$values) > 0,
          max(abs(crossprod(j, r))) < 1e-12)
phi <- mean(r^2)
bread <- solve(crossprod(j))
scores <- rowsum(j * r, v$id)
g <- nrow(scores)
stats <- function(V) {
  se <- sqrt(diag(V))
  z <- b/se
  w <- drop(crossprod(b[-1], solve(V[-1,-1], b[-1])))
  c(as.vector(V), se, z, 2*pnorm(-abs(z)), b - qnorm(.975)*se, b + qnorm(.975)*se,
    w, pchisq(w, 2, lower.tail = FALSE))
}
values <- c(phi, b, stats(phi * bread), stats(g/(g-1) * bread %*% crossprod(scores) %*% bread))
writeLines(sprintf("%.17g", values), "reference.txt")
write.csv(data.frame(position = which(keep) - 1L, id = v$id, mu, r),
          "predictions.csv", row.names = FALSE, quote = FALSE)

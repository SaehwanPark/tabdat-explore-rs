args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2L)
options(digits = 17)
d <- read.csv(args[1L])
stopifnot(identical(d$source_row, seq_len(1182L)),
  identical(tabulate(d$mode, 4L), c(134L, 178L, 418L, 452L)))
d$x <- d$income / 1000
fit <- function(rows, levels) {
  model <- nnet::multinom(factor(mode,levels=levels) ~ x, data=rows, trace=FALSE, reltol=1e-14, maxit=1000)
  X <- model.matrix(~x, rows)
  y <- outer(rows$mode, levels, "==")
  beta <- as.vector(t(coef(model)))
  for (i in 1:12) {
    eta <- cbind(0, X%*%t(matrix(beta,ncol=2,byrow=TRUE)))
    E <- exp(eta-apply(eta,1,max))
    p <- E / rowSums(E)
    model$fitted.values <- p
    info <- nnet:::multinomHess(model,Z=X)
    U <- as.vector(crossprod(X,(y-p)[,-1,drop=FALSE]))
    if (max(abs(U))<1e-10) break
    beta <- beta + solve(info,U)
  }
  stopifnot(max(abs(U)) < 1e-10, model$convergence == 0L)
  list(b = beta, V = solve(info))
}
full <- fit(d, 1:4)
rows <- lapply(1:4, function(removed) {
  levels <- setdiff(1:4, removed)
  reduced <- fit(d[d$mode!=removed,],levels)
  transfer <- matrix(0,4L,6L)
  for (i in 2:3) {
    if (levels[i]>1) transfer[(2*i-3):(2*i-2),(2*levels[i]-3):(2*levels[i]-2)] <- diag(2)
    if (levels[1]>1) transfer[(2*i-3):(2*i-2), (2*levels[1]-3):(2*levels[1]-2)] <- -diag(2)
  }
  variance <- reduced$V-transfer%*%full$V%*%t(transfer)
  difference <- reduced$b-transfer%*%full$b
  eigenvalues <- eigen(variance,symmetric=TRUE,only.values=TRUE)$values
  valid <- min(eigenvalues) > 0
  statistic <- if (valid) drop(crossprod(difference, solve(variance, difference))) else NA_real_
  data.frame(excluded = removed, reduced_n = sum(d$mode != removed), base_outcome = levels[1],
    valid = valid, df = 4L, smallest_eigenvalue = min(eigenvalues), statistic = statistic,
    p_value = pchisq(statistic, 4L, lower.tail = FALSE))
})
write.csv(do.call(rbind, rows), args[2L], row.names = FALSE)

# Run from this directory after regenerating the independent plm and nlme
# reference files for the unbalanced GLS and ML designs. No TabDat inputs.
options(digits=17)
answer <- list()
for (method in c("gls","ml")) {
  prefix <- paste0("random_effects_", method, "_unbalanced_")
  data <- read.csv(paste0(prefix,"inputs.csv"))
  fields <- read.csv(paste0(prefix,"reference.csv"))
  for (scenario in unique(data$case)) {
    d <- subset(data, case == scenario)
    ref <- subset(fields, case == scenario)
    p <- setNames(ref$value, ref$path)
    e <- unname(p["/sigma_e_squared"])
    u <- unname(p["/sigma_u_squared"])
    b <- p[paste0("/gls/coefficients/",0:2,"/value")]
    # Solve the complete 24x24 marginal system and compute its symmetric
    # inverse root. No use of group means or quasi-demeaned regression data.
    X <- model.matrix(~x+z, d)
    ids <- unique(d$id)
    Z <- outer(d$id, ids, "==") * 1
    V <- diag(e, nrow(d)) + u * tcrossprod(Z)
    effect <- drop(u * crossprod(Z, solve(V, d$y - X %*% b)))
    decomposition <- eigen(V, symmetric=TRUE)
    A <- decomposition$vectors
    W <- A %*% diag(sqrt(e/decomposition$values)) %*% t(A)
    theta <- 1 - drop(crossprod(Z, rowSums(W))) / colSums(Z)
    stopifnot(all(is.finite(effect)),all(is.finite(theta)), length(ids)==8)
    answer[[length(answer)+1L]] <- data.frame(method,scenario,id=ids,n=colSums(Z),
      theta=sprintf("%.17g",theta),effect=sprintf("%.17g",effect))
  }
}
out <- do.call(rbind, answer)
stopifnot(nrow(out)==48)
write.csv(out,"random_effects_unit_predictions.csv",row.names=FALSE,quote=FALSE)

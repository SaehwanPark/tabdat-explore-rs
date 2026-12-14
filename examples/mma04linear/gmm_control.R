# Run in the repository root. Development-only fixed-pilot two-step reference.
d <- read.csv("crates/tabdat-stats/tests/fixtures/cluster_gmm/data.csv")
d$w <- d$z2^2
options(digits=17)
X <- model.matrix(~ w+x, d)
Z <- model.matrix(~ w+z1+z2, d)
b0 <- lm.fit(lm.fit(Z,X)$fitted.values,d$y)$coefficients
for(clustered in c(FALSE,TRUE)) {
  scores <- function(b) {
    M <- Z * drop(d$y-X%*%b)
    if (clustered) rowsum(M,d$id) else M
  }
  W <- function(m) forwardsolve(t(chol(crossprod(scores(b0)))),m)
  A <- W(crossprod(Z,X))
  B <- solve(crossprod(A),t(A))
  b <- drop(B%*%W(crossprod(Z,d$y)))
  h <- W(t(scores(b)))
  V <- tcrossprod(B%*%h)
  J <- sum(rowSums(h)^2)
  M <- rbind(c(1,0,.25),c(0,1,0))
  diff <- drop(M%*%b) - c(.1,0)
  S <- M%*%V%*%t(M)
  values <- c(b,as.vector(V),J,pchisq(J,1,lower.tail=FALSE),diff[1],sqrt(S[1,1]),drop(crossprod(diff,solve(S,diff))))
  cat(paste(sprintf("%.17g", values),collapse=","), "\n",sep="")
}

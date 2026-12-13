# Development-only explanation probe, not a Stata implementation or parity claim.
options(digits=17)
args <- commandArgs(trailingOnly=TRUE)
stopifnot(length(args) %in% 2:3, !any(file.exists(args[-1])), !anyDuplicated(args[-1]))
tokens <- scan(args[1],what=character(),quiet=TRUE)
stopifnot(length(tokens)==346L*25L)
src <- matrix(tokens,ncol=25L,byrow=TRUE)
v <- suppressWarnings(matrix(as.numeric(src),ncol=25L))
x0 <- as.vector(t(v[,11:15,drop=FALSE])); y <- as.vector(t(v[,21:25,drop=FALSE])); id <- rep(1:346,each=5)
float32 <- function(x) {
  c <- rawConnection(raw(),'r+b'); on.exit(close(c))
  writeBin(as.double(x),c,size=4); seek(c,0); readBin(c,'numeric',length(x),size=4)
}
refit <- function(x, steps = 9L) {
  beta <- unname(coef(glm(y~x,family=poisson())))
  for(iter in seq_len(steps)) {
    mu <- exp(beta[1]+beta[2]*x); e <- (y-mu)/sqrt(mu)
    E <- matrix(e,nrow=346,byrow=TRUE)
    rho <- sum(rowSums(E)^2-rowSums(E*E))/(4*sum(E*E))
    stopifnot(rho>-.25,rho<1)
    j <- cbind(sqrt(mu),sqrt(mu)*x); unit_j <- rowsum(j,id); unit_e <- rowsum(e,id)
    k <- 1/(1-rho); c <- rho/(1+4*rho)
    score <- k*(crossprod(j,e)-c*crossprod(unit_j,unit_e))
    bread <- k*(crossprod(j)-c*crossprod(unit_j))
    beta <- beta+drop(solve(bread,score))
  }
  beta
}
double <- refit(x0); single <- refit(float32(x0))
# Author's log prints a=2.067515 and b=.5595302 after nine iterations.
stopifnot(abs(single[1]-2.067515)<.0000005,abs(single[2]-.5595302)<.00000005)
write.csv(data.frame(input=c('float64','float32'),iteration=9,intercept=c(double[1],single[1]),slope=c(double[2],single[2])),args[2],row.names=FALSE,quote=FALSE)

# Optional sensitivity report. Evaluate all seven conflicting precision fields
# from the four-column comparison. These probes never set production stops.
if (length(args) == 3L) {
  probe <- function(x, storage) {
    poisson <- function(steps) {
      beta <- refit(x, steps)
      mu <- exp(beta[1] + beta[2]*x)
      e <- (y-mu)/sqrt(mu)
      E <- matrix(e, nrow=346, byrow=TRUE)
      rho <- sum(rowSums(E)^2 - rowSums(E*E))/(4*sum(E*E))
      stopifnot(rho > -.25, rho < 1)
      R <- matrix(rho, 5, 5)
      diag(R) <- 1
      precision <- solve(R)
      J <- cbind(sqrt(mu),sqrt(mu)*x)
      scores <- matrix(0,346,2)
      information <- matrix(0,2,2)
      for (g in seq_len(346)) {
        j <- J[id == g,]
        information <- information + crossprod(j,precision %*% j)
        scores[g,] <- crossprod(j, precision %*% e[id == g])
      }
      B <- solve(information)
      V <- 346/345 * B %*% crossprod(scores) %*% B
      z <- qnorm(.975)
      c(slope=beta[2], Wald=beta[2]^2/B[2,2],
        working_hi=beta[2]+z*sqrt(B[2,2]),
        cluster_lo=beta[2]-z*sqrt(V[2,2]),
        cluster_hi=beta[2]+z*sqrt(V[2,2]))
    }
    after_nine <- poisson(9L)
    converged <- poisson(30L)
    stopifnot(max(abs(converged-poisson(31L))) < 1e-9)

    # Exact profile for Gaussian log-link intercept. The default GLM stopping
    # rule is also recorded, followed by the entire path of further GN updates.
    profile <- function(b) {
      z <- exp(b*x)
      mu <- z*sum(y*z)/sum(z*z)
      sum((y-mu)*mu*x)
    }
    b <- uniroot(profile,c(-2,2),tol=1e-14)$root
    exact <- c(log(sum(y*exp(b*x))/sum(exp(2*b*x))),b)
    beta <- unname(coef(glm(y~x, family=gaussian(link="log"), start=c(log(mean(y)),0))))
    path <- sapply(0:12, function(i) {
      mu <- exp(beta[1]+beta[2]*x)
      j <- cbind(mu, mu*x)
      lower <- beta[1]-qnorm(.975)*sqrt(mean((y-mu)^2)*solve(crossprod(j))[1,1])
      beta <<- beta + drop(qr.solve(j,y-mu))
      lower
    })
    mu <- exp(exact[1]+exact[2]*x)
    j <- cbind(mu, mu*x)
    lower <- exact[1]-qnorm(.975)*sqrt(mean((y-mu)^2)*solve(crossprod(j))[1,1])
    stopifnot(abs(tail(path,1)-lower)<1e-10)
    data.frame(input=storage,
      stage=c(rep("poisson_nine",5),rep("poisson_converged",5),
              paste0("gaussian_glm_plus_",0:12),"gaussian_profile"),
      field=c(names(after_nine),names(converged),rep("working_intercept_lower",14)),
      value=c(after_nine,converged,path,lower))
  }
  out <- rbind(probe(x0,"float64"),probe(float32(x0),"float32"))
  cells <- out$value[out$input=="float32" & out$stage=="poisson_nine"]
  stopifnot(identical(sprintf("%.7f",cells[c(1,3:5)]),
    c("0.5595302","0.5681153","0.4955499","0.6235104")), sprintf("%.2f",cells[2])=="16317.27")
  stopifnot(all(round(out$value[out$stage=="gaussian_profile"],6)==2.421998))
  write.csv(out,args[3],row.names=FALSE,quote=FALSE)
}

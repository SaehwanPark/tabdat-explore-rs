# Deterministic clustered example with 229 responses on 240 households.
args <- commandArgs(TRUE)
stopifnot(length(args) == 1)
set.seed(1909)
commune <- rep(1:24, each = 10)
n <- length(commune)
farm <- rbinom(n, 1, 0.47)
hhsize <- 1 + rpois(n, 4)
lhhexp1 <- round(rnorm(n, 9.3 + hhsize * .04 - farm * .15, .6), 6)
lhhex12m <- round(-4 + .9 * lhhexp1 - .25 * farm + .06 * hhsize +
  rnorm(24, 0, .3)[commune] + rnorm(n, sd = .55 + farm * .25), 6)
lhhex12m[seq(4, 224, 22)] <- NA
write.csv(data.frame(commune, lhhexp1, lhhex12m, farm, hhsize),
          args[1], row.names = FALSE, quote = FALSE, na = "")

# Common row or whole-cluster pairs, independently fitted by quantreg 6.1.
# Rscript joint_reference.R qreg0902.dta draws.csv output-directory
# Rscript joint_reference.R inputs.csv cluster_draws.csv output-directory
a <- commandArgs(TRUE)
stopifnot(length(a) == 3)
dir.create(a[3], recursive = TRUE, showWarnings = FALSE)
write_values <- function(name, table) {
  exact <- function(v) {
    if (!is.numeric(v)) return(v)
    ifelse(is.na(v), "", sprintf("%.17g", v))
  }
  write.csv(lapply(table, exact), file.path(a[3], name), row.names = FALSE, quote = FALSE)
}

iid <- grepl("[.]dta$", a[1], ignore.case = TRUE)
indices <- read.csv(a[2])
if (iid) {
  d <- foreign::read.dta(a[1], convert.factors = FALSE)
  raw <- data.frame(source_row = seq_len(nrow(d)), lntotal = d$lhhexp1, lnmed = d$lhhex12m)
  sample <- raw[complete.cases(raw), ]
  model <- lnmed ~ lntotal
  taus <- (1:19) / 20
  response <- raw$lnmed
  x <- cbind(1, raw$lntotal)
  at <- c(1, 9.3)
  stopifnot(nrow(raw) == 5999L, nrow(sample) == 5006L, identical(indices$replication, 1:200))
  df <- nrow(sample) - ncol(x)
  rows <- lapply(indices$indices, function(v) {
    r <- as.integer(strsplit(v, ":", fixed = TRUE)[[1]]) + 1L
    stopifnot(length(r) == nrow(sample), all(r > 0 & r <= nrow(sample)))
    r
  })
} else {
  raw <- read.csv(a[1])
  sample <- raw[complete.cases(raw), ]
  model <- y ~ x + z
  taus <- c(.25, .5, .75)
  response <- raw$y
  x <- cbind(1, raw$x, raw$z)
  at <- c(1, 1.2, .5)
  ids <- sample$group
  units <- split(seq_along(ids), factor(ids, levels = unique(ids)))
  df <- length(units) - 1L
  stopifnot(nrow(raw) == 103L, nrow(sample) == 100L, df == 19L,
            identical(indices$replicate, 1:80), ncol(indices) == 21L)
  rows <- lapply(seq_len(nrow(indices)), function(i) {
    keys <- as.integer(indices[i, -1])
    stopifnot(all(keys > 0 & keys <= length(units)))
    unlist(units[keys], use.names = FALSE)
  })
}

fit <- function(data) {
  as.vector(coef(quantreg::rq(model, data = data, tau = taus, method = "br")))
}
beta <- fit(sample)
draws <- t(vapply(rows, function(ix) fit(sample[ix, ]), numeric(length(beta))))
v <- cov(draws)
stopifnot(all(is.finite(beta)), all(is.finite(draws)))
values <- list()
emit <- function(prefix, vector) {
  values[[length(values) + 1L]] <<- data.frame(
    path = paste0(prefix, "/", names(vector)), expected = unname(vector)
  )
}
for (i in seq_along(beta)) {
  b <- draws[, i]
  ci <- quantile(b, c(.025, .975), type = 7, names = FALSE)
  emit(paste0("fit/coefficients/", i - 1L),
       c(estimate = beta[i], bootstrap_mean = mean(b), bias = mean(b) - beta[i],
         standard_error = sd(b), ci_lower = ci[1], ci_upper = ci[2]))
  emit(paste0("fit/covariance_matrix/", i - 1L), setNames(v[i, ], seq_along(beta) - 1L))
}
if (!iid) emit("fit/replicate_observation_counts", setNames(lengths(rows), seq_along(rows) - 1L))

# Index coefficient blocks in the reported quantile order.
block <- function(tau) (match(tau, taus) - 1L) * ncol(x) + seq_len(ncol(x))
identity <- diag(length(beta))
slope <- function(tau) identity[block(tau)[2], ]
wald <- function(name, r) {
  q <- nrow(r)
  rb <- r %*% beta
  f <- drop(crossprod(rb, solve(r %*% v %*% t(r), rb))) / q
  emit(name, c(statistic = f, p_value = pf(f, q, df, lower.tail = FALSE)))
}
lincom <- function(name, w) {
  est <- sum(w * beta)
  se <- sd(drop(draws %*% w))
  t <- est / se
  half <- qt(.975, df) * se
  emit(name, c(estimate = est, standard_error = se, statistic = t,
               p_value = 2 * pt(-abs(t), df), ci_lower = est - half, ci_upper = est + half))
}
wald("pair", rbind(slope(.25) - slope(.75)))
lincom("difference", slope(.75) - slope(.25))
wald("joint", rbind(slope(.25) - slope(.50), slope(.50) - slope(.75)))
lincom("spread", drop(at %*% (identity[block(.75), ] - identity[block(.25), ])))
write_values("reference.csv", do.call(rbind, values))

out <- raw
for (tau in c(.25, .5, .75)) {
  j <- block(tau)
  pred <- drop(x %*% beta[j])
  se <- sqrt(rowSums((x %*% v[j, j]) * x))
  if (tau == .5) {
    out$median <- pred
    mid <- se
  } else {
    name <- if (tau == .25) "lowerq" else "upperq"
    out[[name]] <- pred
    out[[paste0(name, "_lower")]] <- pred - qt(.95, df) * se
    out[[paste0(name, "_upper")]] <- pred + qt(.95, df) * se
  }
}
out$middle_se <- mid
out$median_error <- response - out$median
out$spread <- out$upperq - out$lowerq
write_values("profiles.csv", out)
cat(R.version.string, "quantreg", as.character(packageVersion("quantreg")),
    nrow(sample), "observations,", length(rows), "paired draws, df", df, "\n")

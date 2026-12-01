#!/usr/bin/env Rscript
# Independent R posterior audit on exact hexadecimal binary64 draws.
args <- commandArgs(trailingOnly = TRUE)
if (length(args) != 2L) {
  stop("usage: Rscript diagnostic_reference.R trace_hex.csv oracle.csv", call. = FALSE)
}
columns <- c("mean_y", "mean_x1", "mean_x2", "sd_y", "sd_x1", "sd_x2", "cor_y_x1", "cor_y_x2", "cor_x1_x2")
trace <- read.csv(args[1], check.names = FALSE, colClasses = c("integer", "integer", rep("character", 9L)))
stopifnot(identical(names(trace), c("chain", "sweep", columns)), nrow(trace) > 0, nrow(trace) %% 4L == 0L)
draws <- nrow(trace) %/% 4L
stopifnot(identical(trace$chain, rep(1:4, each = draws)))
stopifnot(identical(trace$sweep, rep(seq.int(trace$sweep[1], length.out = draws), 4L)))
summary <- t(vapply(columns, function(name) {
  raw <- trace[[name]]
  stopifnot(all(grepl("^-?0x[0-9a-f]+(\\.[0-9a-f]+)?p[+-][0-9]+$", raw)))
  values <- matrix(as.numeric(raw), ncol = 4L)
  stopifnot(all(is.finite(values)))
  c(posterior::rhat(values), posterior::ess_bulk(values), posterior::ess_tail(values))
}, numeric(3L)))
colnames(summary) <- c("r_hat", "ess_bulk", "ess_tail")
write.csv(data.frame(parameter = columns, summary), args[2], row.names = FALSE, na = "")

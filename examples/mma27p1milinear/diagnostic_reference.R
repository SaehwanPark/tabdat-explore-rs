#!/usr/bin/env Rscript
# Independent posterior 1.8.1 audit for a native Gaussian-imputation trace.
# The trace itself is native output; posterior supplies rank-normalized split
# R-hat and bulk/tail effective sample-size calculations.

args <- commandArgs(trailingOnly = TRUE)
if (length(args) != 2L) {
  stop("usage: Rscript diagnostic_reference.R chain_trace.csv oracle.csv", call. = FALSE)
}

fail <- function(...) stop(..., call. = FALSE)
columns <- c(
  "mean_y", "mean_x1", "mean_x2", "sd_y", "sd_x1", "sd_x2",
  "cor_y_x1", "cor_y_x2", "cor_x1_x2"
)
required <- c("chain", "sweep", columns)
if (!file.exists(args[[1L]]) || dir.exists(args[[1L]])) {
  fail("chain_trace.csv does not name a regular input file: ", args[[1L]])
}
trace <- tryCatch(
  read.csv(
    args[[1L]],
    header = TRUE,
    stringsAsFactors = FALSE,
    check.names = FALSE,
    colClasses = c("integer", "integer", rep("numeric", length(columns)))
  ),
  error = function(error) fail("cannot read chain_trace.csv: ", conditionMessage(error))
)
if (!identical(names(trace), required)) {
  fail("chain_trace.csv columns must be exactly (", paste(required, collapse = ","), ")")
}
if (nrow(trace) == 0L || nrow(trace) %% 4L != 0L) {
  fail("chain_trace.csv must contain a positive multiple of four rows")
}
if (anyNA(trace[c("chain", "sweep")])) {
  fail("chain_trace.csv chain and sweep keys may not be missing")
}
draws <- nrow(trace) %/% 4L
if (!identical(trace$chain, rep(seq_len(4L), each = draws))) {
  fail("chain_trace.csv must contain four contiguous chain blocks")
}
if (any(!is.finite(as.matrix(trace[columns])))) {
  fail("chain_trace.csv diagnostics values must all be finite")
}
first_sweep <- trace$sweep[[1L]]
if (first_sweep < 1L || !identical(trace$sweep, rep.int(seq.int(first_sweep, length.out = draws), 4L))) {
  fail("chain_trace.csv sweep keys must be identical consecutive sequences per chain")
}

suppressPackageStartupMessages(library(posterior))
metrics <- t(vapply(columns, function(name) {
  values <- matrix(trace[[name]], ncol = 4L)
  c(
    r_hat = as.numeric(posterior::rhat(values)),
    ess_bulk = as.numeric(posterior::ess_bulk(values)),
    ess_tail = as.numeric(posterior::ess_tail(values))
  )
}, FUN.VALUE = numeric(3L)))
colnames(metrics) <- c("r_hat", "ess_bulk", "ess_tail")
output <- data.frame(parameter = columns, metrics, stringsAsFactors = FALSE)
options(digits = 17)
write.csv(output, args[[2L]], row.names = FALSE, na = "")
cat(
  "R ", R.version.string,
  " posterior ", as.character(utils::packageVersion("posterior")),
  " chains 4 draws_per_chain ", draws,
  "\noracle ", args[[2L]],
  "\n",
  sep = ""
)

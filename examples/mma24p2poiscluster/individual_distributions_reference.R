# Base R from the independently read, sorted measurement and count columns.
options(digits = 17, warn = 2)
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1)
out <- args[1]
files <- file.path(out, c("log_quantiles.csv", "log_moments.csv",
                          "log_extremes.csv", "visit_frequencies.csv"))
if (any(file.exists(files))) stop("distribution reference already exists")
d <- read.csv(file.path(out, "prepared_source.csv"))
stopifnot(!is.unsorted(d$source_row, strictly = TRUE))
keep <- is.finite(d$lnhhexp)
x <- d$lnhhexp[keep]
id <- d$source_row[keep]
visits <- d$pharvis[is.finite(d$pharvis)]
n <- length(x)
stopifnot(n > 0, length(visits) > 0)
percentile <- c(1, 5, 10, 25, 50, 75, 90, 95, 99)
quantiles <- data.frame(percentile, type2 = quantile(x, percentile / 100, type = 2),
                        type7 = quantile(x, percentile / 100, type = 7))
z <- x - mean(x)
m2 <- mean(z^2)
moments <- data.frame(n, sum_weights = n, mean = mean(x), std_dev = sd(x), variance = var(x),
                      skewness = if (m2 > 0) mean(z^3)/m2^1.5 else NA_real_,
                      kurtosis = if (m2 > 0) mean(z^4)/m2^2 else NA_real_)
i <- seq_len(min(n, 4))
lo <- order(x, id)[i]
hi <- order(-x, id)[i]
extremes <- data.frame(tail_rank = i, low_row = id[lo], smallest = x[lo],
                       high_row = id[hi], largest = x[hi])
levels <- sort(unique(visits))
f <- tabulate(match(visits, levels), nbins = length(levels))
frequencies <- data.frame(pharvis = levels, frequency = f, percent = f/sum(f)*100,
                          cumulative = cumsum(f), cumulative_percent = cumsum(f)/sum(f)*100,
                          n = sum(f))
tables <- list(quantiles, moments, extremes, frequencies)
for (j in seq_along(tables)) {
  table <- tables[[j]]
  table[] <- lapply(table, function(v) ifelse(is.na(v), NA_character_, sprintf("%.17g", v)))
  write.csv(table, files[j], row.names = FALSE, quote = FALSE, na = "")
}
cat(R.version.string, n, "log values,", sum(f), "visit counts,", length(f), "observed levels\n")

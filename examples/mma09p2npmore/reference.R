# Independent Base R reference for the Chapter 9 nonparametric regression.
# Usage: Rscript reference.R ORIGINAL_ASC REFERENCE_CSV
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

raw <- read.table(args[1], header = FALSE, col.names = c("y", "x"))
stopifnot(
  nrow(raw) == 100L,
  all(vapply(raw, is.numeric, logical(1))),
  all(is.finite(as.matrix(raw))),
  all(raw$x == seq_len(nrow(raw)))
)
source <- data.frame(source_row = seq_len(nrow(raw)), y = raw$y, x = raw$x)
n <- nrow(source)

window_mean <- function(values, radius) {
  output <- numeric(n)
  counts <- integer(n)
  for (i in seq_len(n)) {
    lower <- max(1L, i - radius)
    upper <- min(n, i + radius)
    values_in_window <- values[lower:upper]
    output[i] <- mean(values_in_window)
    counts[i] <- length(values_in_window)
  }
  list(values = output, counts = counts)
}

knn_5 <- window_mean(source$y, 2L)
knn_25 <- window_mean(source$y, 12L)
uniform_12 <- knn_25$values
linear_model <- lm(y ~ x, data = source)
cubic_model <- lm(y ~ x + I(x^2) + I(x^3), data = source)
linear_fit <- drop(predict(linear_model, newdata = source))
cubic_fit <- drop(predict(cubic_model, newdata = source))

# Local linear LOWESS with the exact radius-12 tri-cube weights. Shifting x by
# the evaluation point makes the fitted intercept the local prediction.
lowess_fit <- numeric(n)
for (i in seq_len(n)) {
  lower <- max(1L, i - 12L)
  upper <- min(n, i + 12L)
  indices <- lower:upper
  shifted_x <- source$x[indices] - source$x[i]
  max_distance <- max(abs(shifted_x))
  weights <- (1 - (abs(shifted_x) / (1.0001 * max_distance))^3)^3
  fit <- lm.wfit(
    x = cbind(1, shifted_x), y = source$y[indices], w = weights
  )
  stopifnot(all(is.finite(fit$coefficients)))
  lowess_fit[i] <- fit$coefficients[1L]
}

lowess_difference <- c(NA_real_, diff(lowess_fit))
cubic_difference <- c(NA_real_, diff(cubic_fit))
output <- data.frame(
  source_row = source$source_row,
  y = source$y,
  x = source$x,
  knn_5 = knn_5$values,
  knn_25 = knn_25$values,
  uniform_12 = uniform_12,
  linear_fit = linear_fit,
  cubic_fit = cubic_fit,
  lowess_25 = lowess_fit,
  lowess_difference = lowess_difference,
  cubic_difference = cubic_difference,
  neighbors_5 = knn_5$counts,
  neighbors_25 = knn_25$counts
)

write_numeric <- function(data, path) {
  formatted <- as.data.frame(lapply(data, function(column) {
    if (!is.numeric(column)) {
      return(column)
    }
    text <- rep("", length(column))
    finite <- is.finite(column)
    text[finite] <- sprintf("%.17g", column[finite])
    text
  }))
  write.table(
    formatted, path, sep = ",", quote = FALSE, row.names = FALSE,
    col.names = TRUE, na = ""
  )
}

write_numeric(output, args[2])
cat(
  "observations", n, "knn5 mean", mean(knn_5$values),
  "knn25 mean", mean(knn_25$values), "lowess mean", mean(lowess_fit), "\n"
)

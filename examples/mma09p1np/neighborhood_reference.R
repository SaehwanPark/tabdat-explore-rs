args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2L, !file.exists(args[2]))
raw <- read.fwf(args[1], widths = c(4, 3, 2, 2, 6, 4, 1, 2, 1),
  col.names = c("interview", "person", "age", "educatn", "earnings", "hours",
    "sex", "children", "married"), colClasses = "numeric", na.strings = c("", "."),
  strip.white = TRUE)
keys <- which(raw$age == 36 & raw$earnings > 0 & raw$educatn %in% 1:97)
stopifnot(nrow(raw) == 4856L, length(keys) == 177L, all(raw$hours[keys] > 0))
sample <- raw[keys, ]
education_order <- order(sample$educatn, keys)
x <- sample$educatn[education_order]
y <- log(pmin(sample$earnings[education_order], 100000) / sample$hours[education_order])
indices <- seq_along(x)
window <- function(i, radius) max(1L, i - radius):min(length(x), i + radius)
local_linear <- function(span) vapply(indices, function(i) {
  neighborhood <- window(i, floor((length(x) * span - .5) / 2))
  dx <- x[neighborhood] - x[i]
  d <- max(abs(dx))
  if (d == 0) return(mean(y[neighborhood]))
  weights <- (1 - (abs(dx) / (1.0001 * d))^3)^3
  lm.wfit(cbind(1, dx), y[neighborhood], weights)$coefficients[1]
}, 0.0)
neighbors <- vapply(indices, function(i) length(window(i, 26)), 0L)
running <- vapply(indices, function(i) mean(y[window(i, 26)]), 0.0)
ranked <- data.frame(source_row = keys[education_order], educatn = x, lnhwage = y,
  rank_index = indices, neighbors = neighbors, running_mean = running,
  full_window_mean = ifelse(neighbors == 53, running, NA),
  lowess_30 = local_linear(0.3), lowess_50 = local_linear(0.5))
grid <- seq(min(x), max(x), length.out = 100)
distance <- outer(x, grid, "-") / 3
weights <- 0.75 * pmax(1 - distance^2, 0)
kernel <- data.frame(grid_index = 0:99, education_grid = grid,
  neighbors = colSums(weights > 0), weight_sum = colSums(weights),
  local_mean = colSums(weights * y) / colSums(weights))
dir.create(args[2])
write.csv(ranked[order(ranked$source_row), ], file.path(args[2], "psid_neighborhoods.csv"),
  row.names = FALSE, na = "")
write.csv(kernel, file.path(args[2], "psid_kernel_regression.csv"), row.names = FALSE, na = "")

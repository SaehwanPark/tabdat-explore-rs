# Independent kernel-density reference for the Chapter 9 PSID wage sample.
# Usage: Rscript kernel_reference.R ORIGINAL_DAT REFERENCE_CSV
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, file.exists(args[1]), !file.exists(args[2]))

raw <- read.fwf(
  args[1], widths = c(4, 3, 2, 2, 6, 4, 1, 2, 1),
  col.names = c("interview", "person", "age", "education", "earnings", "hours",
    "sex", "children", "married"),
  colClasses = "numeric", na.strings = c("", "."), strip.white = TRUE
)
keep <- which(raw$age == 36 & raw$earnings > 0 & raw$education %in% 1:97)
sample <- raw[keep, ]
stopifnot(nrow(raw) == 4856L, nrow(sample) == 177L, all(sample$hours > 0))
wage <- log(pmin(sample$earnings, 100000) / sample$hours)
n <- length(wage)
scale <- min(sd(wage), diff(quantile(wage, c(.25, .75), type = 7, names = FALSE)) / 1.349)
base_bandwidth <- 1.3643 * scale / n^0.2
bandwidths <- c(
  base_bandwidth * 1.7188,
  base_bandwidth * .7764,
  base_bandwidth * 2.0362,
  base_bandwidth * (.5 * 1.351)
)
pad <- max(bandwidths[1L], 6 * bandwidths[2L], bandwidths[3L], bandwidths[4L])
grid <- seq(min(wage) - pad, max(wage) + pad, length.out = 512L)

u <- outer(grid, wage, "-")
epanechnikov <- function(z) ifelse(abs(z) < 1, .75 * (1 - z^2), 0)
biweight <- function(z) ifelse(abs(z) < 1, 15 / 16 * (1 - z^2)^2, 0)
rectangular <- function(z) ifelse(abs(z) < 1, .5, 0)
density_for <- function(bandwidth, kernel) {
  rowMeans(kernel(u / bandwidth)) / bandwidth
}
densities <- cbind(
  density_for(bandwidths[1L], epanechnikov),
  rowMeans(dnorm(u / bandwidths[2L])) / bandwidths[2L],
  density_for(bandwidths[3L], biweight),
  density_for(bandwidths[4L], rectangular)
)
reference <- data.frame(
  grid_index = 0:511,
  log_wage_grid = grid,
  bandwidth_epanechnikov = bandwidths[1L],
  bandwidth_gaussian = bandwidths[2L],
  bandwidth_biweight = bandwidths[3L],
  bandwidth_rectangular = bandwidths[4L],
  density_epanechnikov = densities[, 1L],
  density_gaussian = densities[, 2L],
  density_biweight = densities[, 3L],
  density_rectangular = densities[, 4L]
)
stopifnot(all(is.finite(as.matrix(reference))))
formatted <- as.data.frame(lapply(reference, function(column) sprintf("%.17g", column)))
write.table(formatted, args[2], row.names = FALSE, col.names = TRUE,
  sep = ",", quote = FALSE)
cat("observations", n, "bandwidth base", base_bandwidth, "\n")

# Run after individual_descriptives_reference.R. No native output is read.
options(digits = 17, warn = 2)
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1)
out <- args[1]
d <- read.csv(file.path(out, "prepared_source.csv"))
v <- d$pharvis[!is.na(d$pharvis)]
n <- length(v)
stopifnot(n > 1, all(is.finite(v)), all(v == floor(v)), min(v) >= 0, diff(range(v)) %in% 1:511)
levels <- seq(min(v), max(v))
bins <- data.frame(lower = levels - 0.5, upper = levels + 0.5,
                   count = as.numeric(table(factor(v, levels = levels))))
bins$density <- bins$count / n
s <- sd(v)
q <- IQR(v, type = 7)
h <- 0.9 * (if (q > 0) min(s, q/1.349) else s) / (n^0.2)
r <- sqrt(5) * h
m <- nrow(bins)
steps <- 2 * ceiling(max(256/m, 3/r))
x <- seq(min(v)-0.5, max(v)+0.5, length.out = m * steps + 1L)
# A scaled Beta(2,2) density gives the same variance-normalized kernel.
# Sum over every observation, including ties, independently of the bins.
y <- vapply(x, function(t) mean(dbeta((t-v)/(2*r)+0.5, 2, 2))/(2*r), numeric(1))
curve <- data.frame(x, density = y, bandwidth = h)
for (name in c("bins", "curve")) {
  path <- file.path(out, paste0("visit_", name, ".csv"))
  if (file.exists(path)) stop("histogram reference already exists")
  tab <- get(name)
  tab[] <- lapply(tab, function(col) sprintf("%.17g", col))
  write.csv(tab, path, row.names = FALSE, quote = FALSE)
}
cat(R.version.string, n, "visits,", m, "bins,", length(x), "points, h =", h, "\n")

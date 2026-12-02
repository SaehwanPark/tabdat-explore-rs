args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2L, !file.exists(args[2]))
raw <- read.fwf(args[1], widths = c(4, 3, 2, 2, 6, 4, 1, 2, 1),
  col.names = c("interview", "person", "age", "education", "earnings", "hours",
    "sex", "children", "married"), colClasses = "numeric", na.strings = c("", "."),
  strip.white = TRUE)
keep <- which(raw$age == 36 & raw$earnings > 0 & raw$education %in% 1:97)
sample <- raw[keep, ]
stopifnot(nrow(raw) == 4856L, nrow(sample) == 177L, all(sample$hours > 0))
wage <- log(pmin(sample$earnings, 100000) / sample$hours)
edges <- seq(min(wage), max(wage), length.out = 21)
counts <- tabulate(findInterval(wage, edges, rightmost.closed = TRUE), nbins = 20L)
stopifnot(sum(counts) == length(wage))
reference <- data.frame(
  lower = sprintf("%.17g", head(edges, -1)),
  upper = sprintf("%.17g", tail(edges, -1)),
  count = counts,
  density = sprintf("%.17g", counts / length(wage) / diff(edges))
)
write.table(reference, args[2], row.names = FALSE, col.names = TRUE,
  sep = ",", quote = FALSE)

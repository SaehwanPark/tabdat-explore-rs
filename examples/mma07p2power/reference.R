#!/usr/bin/env Rscript
# Independent Base R reference for Figure 7.1.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2, dir.exists(args[1]), !file.exists(args[2]))
dir.create(args[2])
options(digits = 17)

alpha <- c(.01, .05, .10)
critical <- qchisq(1 - alpha, df = 1)
noncentrality <- seq(0, 20, by = .1)
power <- data.frame(
  noncentrality = noncentrality,
  power01 = pchisq(critical[1], df = 1, ncp = noncentrality, lower.tail = FALSE),
  power05 = pchisq(critical[2], df = 1, ncp = noncentrality, lower.tail = FALSE),
  power10 = pchisq(critical[3], df = 1, ncp = noncentrality, lower.tail = FALSE)
)
critical_table <- data.frame(alpha = alpha, critical_value = critical)
write_numeric <- function(data, name) {
  formatted <- as.data.frame(lapply(data, function(value) {
    if (is.numeric(value)) sprintf("%.17g", value) else value
  }), check.names = FALSE)
  write.table(formatted, file.path(args[2], name), sep = ",", quote = FALSE,
              row.names = FALSE, col.names = TRUE)
}
write_numeric(power, "power.csv")
write_numeric(critical_table, "critical.csv")

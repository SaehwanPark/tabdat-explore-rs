# Compute the competing-risk Aalen–Johansen reference on the original data.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2L, !file.exists(args[2L]))
stopifnot(unname(tools::md5sum(args[1L])) == "cc37709732a1d5b65f73536563ebbf3e")
library(foreign)
library(survival)
raw <- read.dta(args[1L], convert.factors = FALSE)
flags <- raw[paste0("censor", 1:4)]
stopifnot(nrow(raw) == 3343L, all(is.finite(raw$spell)), all(raw$spell > 0),
  all(as.matrix(flags) %in% c(0, 1)), all(rowSums(flags) <= 1L))
status <- with(raw, censor1 + 2L * censor2 + 3L * censor3)
stopifnot(identical(as.integer(table(status)), c(1357L, 1073L, 339L, 574L)))
model <- survfit(Surv(raw$spell, factor(status, levels = 0:3)) ~ 1, timefix = FALSE)
stopifnot(identical(model$states, c("(s0)", "1", "2", "3")))
table <- data.frame(time = model$time, at_risk = model$n.risk[, 1L],
  censored = model$n.censor[, 1L], survival = model$pstate[, 1L],
  survival_se = model$std.err[, 1L])
for (cause in 1:3) {
  table[[paste0("events_", cause)]] <- model$n.event[, cause + 1L]
  table[[paste0("cif_", cause)]] <- model$pstate[, cause + 1L]
  table[[paste0("cif_se_", cause)]] <- model$std.err[, cause + 1L]
}
options(digits = 17)
write.csv(table, args[2L], row.names = FALSE)
cat("Aalen–Johansen reference: ", nrow(raw), " spells, ", nrow(table), " times, survival ",
  as.character(packageVersion("survival")), "\n", sep = "")

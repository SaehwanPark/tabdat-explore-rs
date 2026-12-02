# Audit exact-tie Cox–Snell risk sets using the Kaplan–Meier product in survival.
args <- commandArgs(TRUE)
stopifnot(length(args) >= 2, !file.exists(args[2]))
library(survival)
data <- read.csv(args[1], check.names = FALSE)
models <- if (length(args) == 2) c("exponential", "weibull", "weibull_ig") else args[-(1:2)]
stopifnot(all(models %in% names(data)), !anyDuplicated(models))
curves <- lapply(models, function(model) {
  residuals <- data[[model]]
  stopifnot(length(residuals) > 0, all(is.finite(residuals)), all(residuals > 0))
  km <- survfit(Surv(residuals, data$censor1) ~ 1, timefix = FALSE)
  data.frame(
    model_name = model,
    residual = sprintf("%.17g", km$time),
    at_risk = km$n.risk,
    failures = km$n.event,
    censored = km$n.censor,
    survivor = sprintf("%.17g", km$surv),
    cumulative_hazard = ifelse(km$surv > 0, sprintf("%.17g", -log(km$surv)), "")
  )
})
write.table(do.call(rbind, curves), args[2], sep = ",", quote = FALSE, row.names = FALSE)

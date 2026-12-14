# Rscript fractional_reference.R vietnam_ex2.dta
# Run independently of the application in the example working directory.
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE))
source(file.path(dirname(normalizePath(script)),
                 "../../crates/tabdat-stats/tests/fixtures/fractional/reference.R"))
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L)
options(digits = 17)
raw <- foreign::read.dta(args[1], convert.factors = FALSE)
stopifnot(nrow(raw) == 27766, identical(which(!complete.cases(raw)), 27734L),
          all(is.na(raw[27734L, ])))
x <- raw[complete.cases(raw), ]
stopifnot(all(x$PHARVIS >= 0), all(x$SEX %in% 0:1), all(x$HLTHINS %in% 0:1))
by_cell <- with(x, list(commune = commune, sex_code = SEX, insured = HLTHINS))
means <- aggregate(with(x, data.frame(mean_age = AGE, mean_lnhhinc = lnhhinc,
                                      share = PHARVIS > 0)), by_cell, mean)
counts <- aggregate(with(x, data.frame(n = 1, visitors = PHARVIS > 0)), by_cell, sum)
cells <- merge(means, counts, by = names(by_cell), sort = FALSE)
cells <- cells[with(cells, order(commune, sex_code, insured)), ]
stopifnot(nrow(cells) == 761L, length(unique(cells$commune)) == 194L,
          sum(cells$n) == 27765, sum(cells$visitors) == 7097,
          sum(cells$share == 0) == 87L, sum(cells$share == 1) == 6L)
write.csv(cells, "reference_cells.csv", row.names = FALSE)
X <- cbind("_cons" = 1, as.matrix(cells[c("sex_code", "insured", "mean_age", "mean_lnhhinc")]))
for (link in c("logit", "probit")) {
  for (mode in c("robust", "cluster")) {
    name <- paste(link, mode, sep = "_")
    fit <- fit_share(cells$share, X, link, if (mode == "cluster") cells$commune)
    if (mode == "cluster") {
      b <- fit$inference[, "value"]
      X[, "insured"] <- 0
      off <- make.link(link)$linkinv(drop(X %*% b))
      X[, "insured"] <- 1
      on <- make.link(link)$linkinv(drop(X %*% b))
      X[, "insured"] <- cells$insured
      contrasts <- data.frame(off = off, on = on, change = on - off)
      print(colMeans(contrasts))
      write.csv(contrasts, paste0("ref_", link, "_contrast.csv"), row.names = FALSE)
    }
    print(name)
    print(signif(fit$inference, 8))
    print(signif(fit$metrics, 8))
    for (field in names(fit)) {
      write.csv(fit[[field]], paste0("ref_", name, "_", field, ".csv"), row.names = FALSE)
    }
  }
}

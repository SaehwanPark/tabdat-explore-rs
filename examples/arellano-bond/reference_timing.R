# Independent R/plm reference for dynamic-panel timing restrictions.
# Usage: Rscript reference_timing.R FRESH_OUTPUT_DIR
options(digits = 17)
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L, !file.exists(args[1L]), !dir.exists(args[1L]))
dir.create(args[1L], recursive = TRUE)
stopifnot(requireNamespace("plm", quietly = TRUE))
library(plm)
data("EmplUK", package = "plm")

source <- data.frame(
  firm = as.integer(EmplUK$firm),
  year = as.integer(EmplUK$year),
  y = log(as.numeric(EmplUK$emp)),
  wage = log(as.numeric(EmplUK$wage)),
  cap = log(as.numeric(EmplUK$capital))
)
stopifnot(nrow(source) == 1031L,
  !anyDuplicated(source[c("firm", "year")]),
  all(is.finite(as.matrix(source))))

forms <- list(
  predetermined = y ~ lag(y, 1) + wage | lag(y, 2:5) + lag(wage, 1:5),
  endogenous = y ~ lag(y, 1) + wage | lag(y, 2:5) + lag(wage, 2:5),
  mixed = y ~ lag(y, 1) + wage + cap |
    lag(y, 2:5) + lag(wage, 1:5) + lag(cap, 2:5)
)
expected_instruments <- c(predetermined = 9L, endogenous = 8L, mixed = 13L)
lag_designs <- list(
  predetermined = list(y = 2:5, wage = 1:5),
  endogenous = list(y = 2:5, wage = 2:5),
  mixed = list(y = 2:5, wage = 1:5, cap = 2:5)
)
instrument_names <- function(design) unlist(Map(function(variable, lags) {
  paste0("L", lags, ".", variable)
}, names(design), design), use.names = FALSE)
fits <- lapply(forms, function(form) {
  plm::pgmm(form, data = source, index = c("firm", "year"),
    effect = "individual", transformation = "d", model = "twosteps",
    collapse = TRUE)
})
stopifnot(all(vapply(fits, nobs, 0L) == 751L),
  all(vapply(fits, function(fit) ncol(fit$W[[1L]]), 0L) ==
    unname(expected_instruments)))

term_for <- function(fit) {
  raw <- names(coef(fit))
  expected <- if (length(raw) == 2L) c("L1.y", "wage") else
    c("L1.y", "wage", "cap")
  stopifnot(identical(length(raw), length(expected)))
  expected
}
terms <- lapply(fits, term_for)
robust_covariance <- lapply(fits, plm::vcovHC)

fit_rows <- list()
covariance_rows <- list()
diagnostic_rows <- list()
instrument_rows <- list()
instrument_index <- 0L
unit_years <- split(source$year, source$firm)

for (case in names(fits)) {
  fit <- fits[[case]]
  b <- unname(coef(fit))
  V <- robust_covariance[[case]]
  names(b) <- terms[[case]]
  dimnames(V) <- list(terms[[case]], terms[[case]])
  se <- sqrt(diag(V))
  fit_rows[[case]] <- data.frame(case = case, term = terms[[case]],
    estimate = b, se = se, stringsAsFactors = FALSE)
  covariance_rows[[case]] <- do.call(rbind, lapply(seq_along(b), function(i) {
    data.frame(case = case, row_term = terms[[case]][i],
      column_term = terms[[case]], value = as.numeric(V[i, ]),
      stringsAsFactors = FALSE)
  }))

  hansen <- plm::sargan(fit, weights = "twosteps")
  diagnostics <- list(
    hansen = c(unname(hansen$statistic), unname(hansen$p.value)),
    ar1 = {
      test <- plm::mtest(fit, order = 1L, vcov = V)
      c(unname(test$statistic), unname(test$p.value))
    },
    ar2 = {
      test <- plm::mtest(fit, order = 2L, vcov = V)
      c(unname(test$statistic), unname(test$p.value))
    }
  )
  diagnostic_rows[[case]] <- do.call(rbind, lapply(names(diagnostics), function(kind) {
    data.frame(case = case, kind = kind,
      statistic = diagnostics[[kind]][1L], p_value = diagnostics[[kind]][2L],
      stringsAsFactors = FALSE)
  }))

  retained <- lapply(names(fit$model), function(unit) {
    years <- as.integer(rownames(fit$model[[unit]]))
    available <- unit_years[[unit]]
    which(years %in% available & (years - 1L) %in% available &
      (years - 2L) %in% available)
  })
  stopifnot(sum(lengths(retained)) == nobs(fit))
  design <- lag_designs[[case]]
  # pgmm places GMM variables in alphabetical order. Publish by structural
  # variable order and verify each reordered column against raw level lags.
  permutation <- match(instrument_names(design), instrument_names(design[sort(names(design))]))
  for (i in seq_along(retained)) {
    years <- as.integer(rownames(fit$model[[i]]))
    firm <- as.integer(names(fit$model)[i])
    levels <- source[source$firm == firm, , drop = FALSE]
    for (r in retained[[i]]) {
      gmm <- as.numeric(fit$W[[i]][r, permutation])
      expected <- unlist(Map(function(variable, lags) {
        values <- levels[[variable]][match(years[r] - lags, levels$year)]
        replace(values, is.na(values), 0)
      }, names(design), design), use.names = FALSE)
      stopifnot(max(abs(gmm - expected)) < 1e-12)
      instrument_index <- instrument_index + 1L
      instrument_rows[[instrument_index]] <- data.frame(
        case = case, firm = firm, year = years[r],
        column = seq_along(gmm), value = gmm
      )
    }
  }
}

timing_fits <- do.call(rbind, fit_rows)
timing_covariance <- do.call(rbind, covariance_rows)
timing_diagnostics <- do.call(rbind, diagnostic_rows)
timing_instruments <- do.call(rbind, instrument_rows)
stopifnot(nrow(timing_fits) == 7L,
  nrow(timing_instruments) == 751L * sum(expected_instruments))

write.csv(source, file.path(args[1L], "empluk.csv"), row.names = FALSE,
  quote = FALSE)
write.csv(timing_fits, file.path(args[1L], "timing_fits.csv"),
  row.names = FALSE, quote = FALSE)
write.csv(timing_covariance, file.path(args[1L], "timing_covariance.csv"),
  row.names = FALSE, quote = FALSE)
write.csv(timing_diagnostics, file.path(args[1L], "timing_diagnostics.csv"),
  row.names = FALSE, quote = FALSE)
write.csv(timing_instruments, file.path(args[1L], "timing_instruments.csv"),
  row.names = FALSE, quote = FALSE)

cat(R.version.string, "; plm ", as.character(packageVersion("plm")),
  "; source records ", nrow(source), "; retained equations 751",
  "; instrument columns ", paste(expected_instruments, collapse = "/"), "\n",
  sep = "")

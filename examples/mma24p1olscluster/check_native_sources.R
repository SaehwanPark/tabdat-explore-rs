# Development-only audit. Inputs are the original publisher directory
# and a fresh output directory with JSONL, release 118 DTA and CSV files.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 2L)
source_dir <- args[1]
out <- args[2]
pinned <- c(
  "vietnam_ex1.dta" = "0ea6639f93a5bc3f53bcbd26b6865ad6908a04f41ab04d90e7c9aa4b7e9787bf",
  "vietnam_ex1.asc" = "74cb37e8c14609e382d334e368a54f63bccd4e952d02bcbf535baf19115d4061",
  "mma24p1olscluster.txt" = "5e74c8de58eaf833b0070d68b289d61fad43831f3eb8b57c06818a6bf549837e",
  "vietnam_ex2.dta" = "284a5dd732926fe6ee02157012b17d8751523b89f1dd2f652a6f4dd021f3dac3",
  "vietnam_ex2.asc" = "e876f8ee17791881c6378de2761436e1e72e1eda84347089a9dc365ed290c85d",
  "mma24p2poiscluster.txt" = "b86983173c9c712d10df522a0d3ce566fd7c03b77d9f9739b9e776c44223d33e"
)
stopifnot(all(tools::sha256sum(file.path(source_dir, names(pinned))) == pinned))

f32 <- function(x) {
  value <- readBin(writeBin(as.double(x), raw(), size = 4L), "double", n = length(x), size = 4L)
  value[is.na(x)] <- NA_real_
  value
}
close_numeric <- function(x, reference, key, a = 1e-10, b = 1e-12) {
  if (length(x) != length(reference) || !identical(dim(x), dim(reference)) ||
      !all(is.finite(x)) || !all(is.finite(reference)) ||
      any(abs(x - reference) > a + b * abs(reference))) stop("numeric mismatch in ", key)
}
check_printed <- function(x, tokens, key) {
  digits <- ifelse(grepl(".", tokens, fixed = TRUE), nchar(sub("^.*\\.", "", tokens)), 0L)
  if (length(x) != length(tokens) || !all(is.finite(x)) ||
      any(abs(x - as.numeric(tokens)) > 0.500001 * 10^(-digits))) stop("rounding mismatch in ", key)
}
summary_block <- function(report, data, log_lines, historical = data) {
  rows <- report$rows
  lines <- grep("^ *\\w+ +\\| +[0-9]", log_lines, value = TRUE)
  stopifnot(identical(rows$variable, names(data)), length(lines) == ncol(data))
  four <- function(x) c(mean(x), sd(x), min(x), max(x))
  for (j in seq_along(data)) {
    values <- data[[j]]
    ok <- !is.na(values)
    printed <- strsplit(trimws(lines[j]), "[[:space:]]+")[[1]]
    key <- names(data)[j]
    stopifnot(printed[1] == key, as.integer(printed[3]) == sum(ok), rows$count[j] == sum(ok))
    native <- as.numeric(rows[j, c("mean", "std_dev", "minimum", "maximum")])
    close_numeric(native, four(values[ok]), key)
    check_printed(four(historical[[j]][ok]), printed[4:7], key)
  }
}

# Compare raw values against both representations. The text file has
# rounded numbers, quoted categories and dot missing codes across line wraps.
check_export <- function(csv_path, ascii_path, expected) {
  csv <- read.csv(csv_path, na.strings = "", colClasses = "character")
  raw <- scan(ascii_path, what = "", quote = '"', quiet = TRUE, na.strings = ".")
  stopifnot(identical(names(csv), names(expected)), identical(dim(csv), dim(expected)),
            length(raw) == nrow(csv) * ncol(csv))
  ascii <- matrix(raw, ncol = ncol(csv), byrow = TRUE)
  for (j in seq_along(expected)) {
    values <- expected[[j]]
    col <- csv[[j]]
    stopifnot(identical(is.na(col), is.na(values)), identical(is.na(ascii[,j]), is.na(values)))
    if (is.character(values)) {
      stopifnot(identical(col, values), identical(ascii[,j], values))
    } else {
      # DuckDB writes shortest round-trip strings for each original float.
      stopifnot(identical(f32(as.numeric(col)), as.numeric(values)))
      ok <- !is.na(values)
      check_printed(values[ok], ascii[ok, j], names(expected)[j])
    }
  }
}

check_archive <- function(x, d, path, reports) {
  y <- readstata13::read.dta13(path, convert.factors = FALSE)
  stopifnot(identical(names(d), names(y)), identical(dim(d), dim(y)), attr(y, "version") == 118L)
  for (key in names(d)) {
    if (key == "HHEXP") {
      # EXP can differ in the last few binary64 bits between platforms.
      close_numeric(y[[key]], d[[key]], key, 0, 2e-15)
    } else {
      stopifnot(identical(as.numeric(d[[key]]), as.numeric(y[[key]])))
    }
  }
  type_codes <- 65530L - (attr(x, "types") - 251L)
  if ("HHEXP" %in% names(y)) type_codes <- c(type_codes, 65526L)
  orig <- seq_along(x)
  # Renames can reorder the dictionaries. Check every named mapping and attachment.
  dictionaries <- function(data) {
    sets <- attr(data, "label.table")
    if (length(sets)) sets[sort(names(sets))] else list()
  }
  stopifnot(identical(as.integer(attr(y, "types")), as.integer(type_codes)),
            identical(attr(x, "var.labels"), attr(y, "var.labels")[orig]),
            identical(unname(attr(x, "val.labels")), unname(attr(y, "val.labels")[orig])),
            identical(dictionaries(x), dictionaries(y)))
  sig <- reports("DatasignatureResult")
  stopifnot(length(sig) == 2L, identical(sig[[1]], sig[[2]]),
            identical(reports("SaveResult")[[1]]$dataset, reports("LoadResult")[[2]]$dataset))
  labels <- reports("LabelResult")[[2]]$metadata
  if ("HHEXP" %in% names(y)) {
    stopifnot(identical(labels$attachments[,1], c("EDUC", "FARM")),
              identical(labels$attachments[,2], c("diploma", "loaiho")),
              nrow(labels$variable_labels) == 6L)
  } else stopifnot(is.null(labels))
}

check_fit <- function(d, reports, household) {
  fields <- if (household) {
    c("LNEXP12M", "LNHHEXP", "AGE", "SEX", "HHSIZE", "FARM", "EDUC")
  } else {
    c("PHARVIS", "LNHHEXP", "INSURANCE", "SEX", "AGE", "MARRIED",
      "ILLDAYS", "ACTDAYS", "INJURY", "ILLNESS", "EDUC")
  }
  ok <- complete.cases(d[c(fields, "COMMUNE")])
  y <- d[[fields[1]]][ok]
  x <- cbind(intercept = 1, as.matrix(d[ok, fields[-1]]))
  groups <- d$COMMUNE[ok]
  n <- nrow(x)
  k <- ncol(x)
  g <- length(unique(groups))
  stopifnot(g == 194L)
  if (household) {
    fit <- reports("RegressionResult")[[1]]
    stopifnot(identical(ok, !is.na(d$LNEXP12M)), n == 5006L,
              fit$covariance == "cluster(COMMUNE)")
    b <- lm.fit(x, y)$coefficients
    mu <- drop(x %*% b)
    bread <- solve(crossprod(x))
    correction <- (g/(g-1)) * (n-1)/(n-k)
    crit <- qt(0.975, g-1)
    pvalue <- function(z) 2 * pt(-abs(z), g-1)
  } else {
    fit <- reports("PoissonResult")[[1]]
    stopifnot(n == 27765L, fit$covariance == "cluster_sandwich_g_over_g_minus_1",
              fit$reference_distribution == "asymptotic_standard_normal",
              identical(fit$sample$retained_indices, which(ok) - 1L),
              identical(fit$sample$cluster_groups, as.character(groups)))
    model <- glm.fit(x, y, family = poisson(), control = glm.control(epsilon = 1e-12))
    stopifnot(model$converged)
    b <- model$coefficients
    mu <- model$fitted.values
    bread <- solve(crossprod(x, x * mu))
    correction <- g/(g-1)
    crit <- qnorm(0.975)
    pvalue <- function(z) 2 * pnorm(-abs(z))
  }
  scores <- rowsum(x * (y-mu), groups)
  v <- correction * bread %*% crossprod(scores) %*% bread
  se <- sqrt(diag(v))
  z <- b / se
  reference <- fit$coefficients
  stopifnot(fit$observation_count == n, fit$sample$total_observations == nrow(d),
            fit$sample$dropped_observations == sum(!ok),
            identical(fit$predictors, fields[-1]), identical(fit$outcome, fields[1]),
            identical(reference$name, colnames(x)),
            identical(fit$covariance_parameter_names, colnames(x)))
  compare <- function(a, b, key) close_numeric(a, b, key, 1e-10, 1e-10)
  compare(reference$value, b, "coefficient")
  compare(fit$covariance_matrix, v, "covariance")
  compare(reference$standard_error, se, "standard error")
  compare(reference$statistic, z, "statistic")
  compare(reference$p_value, pvalue(z), "p-value")
  if (!household) {
    compare(reference$confidence_lower, b-crit*se, "lower limit")
    compare(reference$confidence_upper, b+crit*se, "upper limit")
  }
  contrast <- reports("LincomResult")[[1]]
  stopifnot(contrast$label == "LNHHEXP", contrast$ci_level == 95,
            if (household) contrast$df_residual == 193L else is.null(contrast$df_residual))
  compare(c(contrast$estimate, contrast$standard_error, contrast$statistic,
            contrast$p_value, contrast$ci_lower, contrast$ci_upper),
          c(b[2], se[2], z[2], pvalue(z[2]), b[2]-crit*se[2], b[2]+crit*se[2]), "contrast")
  cat(n, "rows,", g, "communes, maximum absolute coefficient and covariance errors",
      max(abs(b-reference$value)), max(abs(v-fit$covariance_matrix)), "\n")
}

for (i in 1:2) {
  household <- i == 1L
  name <- c("households", "individuals")[i]
  program <- c("mma24p1olscluster", "mma24p2poiscluster")[i]
  src <- file.path(source_dir, paste0("vietnam_ex", i))
  x <- readstata13::read.dta13(paste0(src, ".dta"), convert.factors = FALSE)
  log <- readLines(file.path(source_dir, paste0(program, ".txt")), warn = FALSE)
  output <- file.path(out, name)
  events <- lapply(readLines(paste0(output, ".jsonl")), jsonlite::fromJSON)
  stopifnot(all(vapply(events, function(e) e$schema_version == 1L && is.null(e$error), logical(1))))
  get_reports <- function(kind) {
    lapply(Filter(function(e) identical(e$result_type, kind), events), function(e) e$data)
  }
  describe <- get_reports("DescribeResult")[[1]]$dataset
  types <- c("TINYINT", "SMALLINT", "INTEGER", "FLOAT", "DOUBLE")[attr(x, "types") - 250L]
  stopifnot(attr(x, "version") == 113L, identical(describe$columns$name, names(x)),
            identical(describe$columns$data_type, types),
            describe$row_count == nrow(x), nrow(x) == c(5999, 27766)[i])
  descriptors <- grep("^\\w+ +(int|long|float|byte) +%", log, value = TRUE)
  stopifnot(length(descriptors) == ncol(x))
  for (j in seq_along(x)) {
    kind <- c("byte", "int", "long", "float")[attr(x, "types")[j]-250L]
    fields <- c(names(x)[j], kind, attr(x, "formats")[j], attr(x, "val.labels")[j],
                attr(x, "var.labels")[j])
    actual <- gsub("[[:space:]]+", " ", trimws(descriptors[j]))
    stopifnot(actual == paste(fields[nzchar(fields)], collapse = " "))
  }
  summaries <- get_reports("SummarizeResult")
  summary_block(summaries[[1]], x, log[if (household) 83:97 else 92:110])
  d <- x
  names(d) <- if (household) {
    c("SEX", "AGE", "EDUC", "FARM", "HHSIZE", "COMMUNE", "LNHHEXP", "LNEXP12M")
  } else {
    c("EDUC", "SEX", "AGE", "MARRIED", "ILLNESS", "INJURY", "ILLDAYS", "ACTDAYS",
      "PHARVIS", "INSURANCE", "LNHHEXP", "COMMUNE")
  }
  if (household) {
    d$HHEXP <- exp(d$LNHHEXP)
    order <- c("LNEXP12M", "AGE", "SEX", "HHSIZE", "FARM", "EDUC", "HHEXP", "LNHHEXP", "COMMUNE")
    historical <- d[order]
    historical$HHEXP <- f32(historical$HHEXP)
    summary_block(summaries[[2]], d[order], log[120:135], historical)
    text <- d[setdiff(order, "HHEXP")]
    table_labels <- attr(x, "label.table")
    for (key in c("FARM", "EDUC")) {
      dict <- table_labels[[if (key == "FARM") "loaiho" else "diploma"]]
      text[[key]] <- names(dict)[match(text[[key]], dict)]
      stopifnot(!anyNA(text[[key]]))
    }
  } else {
    order <- c("PHARVIS", "LNHHEXP", "AGE", "SEX", "MARRIED", "EDUC", "ILLNESS", "INJURY",
               "ILLDAYS", "ACTDAYS", "INSURANCE", "COMMUNE")
    text <- d[order]
    summary_block(summaries[[2]], text, log[128:146])
    stopifnot(identical(which(!complete.cases(d)), 27734L), all(is.na(d[27734, ])))
    detail <- get_reports("SummarizeDetailResult")[[1]]
    pct <- detail$rows$percentiles[[1]]
    stopifnot(detail$quantile_method == "linear_type_7")
    close_numeric(pct$value, quantile(d$LNHHEXP, pct$percentile / 100, na.rm = TRUE, names = FALSE), "percentiles")
    freq <- get_reports("TabulateResult")[[1]]$rows
    counts <- table(d$PHARVIS)
    stopifnot(all(freq[,1] == as.numeric(names(counts))), all(freq[,2] == counts))
    close_numeric(freq[,3], 100 * as.numeric(counts) / sum(counts), "percent")
  }
  check_archive(x, d, paste0(output, ".dta"), get_reports)
  check_fit(d, get_reports, household)
  check_export(paste0(output, ".csv"), paste0(src, ".asc"), text)
  cat(name, "source descriptions, summaries, labels, missing positions and CSV agree\n")
}

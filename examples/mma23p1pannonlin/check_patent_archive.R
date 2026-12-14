# Independent, opt-in check of the original source scale, storage and reports.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 3L)
source_file <- args[1]
log_file <- args[2]
root <- args[3]
stopifnot(
  tools::sha256sum(source_file) == "87525a1ae9112c235326bf3197cb57dced73c6f166d84e261395a737a390fee8",
  tools::sha256sum(log_file) == "92f68c76063cf083217724f1b1b45cfaf8ae7a8c7ce0b4a1d5f62accd86dc208"
)
ref_log <- readLines(log_file, warn = FALSE)
records <- lapply(readLines(file.path(root, "report.jsonl")), jsonlite::fromJSON)
report <- function(name) {
  matches <- Filter(function(x) identical(x$result_type, name), records)
  lapply(matches, function(x) x$data)
}
stopifnot(all(vapply(records, function(x) x$schema_version == 1L && is.null(x$error), logical(1))))
f32 <- function(x) {
  value <- readBin(writeBin(as.double(x), raw(), size = 4L), "double", n = length(x), size = 4L)
  # readBin can return NaN for a missing bit pattern narrowed to float.
  value[is.na(x)] <- NA_real_
  value
}
# Independent positional indexing. The source has 25 tokens per firm.
tokens <- scan(source_file, what = numeric(), na.strings = ".", quiet = TRUE)
stopifnot(length(tokens) == 346 * 25)
w <- as.data.frame(matrix(f32(tokens), ncol = 25, byrow = TRUE))
names(w) <- c("CUSIP", "ARDSSIC", "SCISECT", "LOGK", "SUMPAT",
              paste0("LOGR", 70:79), paste0("PAT", 70:79))
w$id <- seq_len(nrow(w))
csv <- read.csv(file.path(root, "patents_wide.csv"))
stopifnot(identical(names(csv), names(w)), nrow(csv) == nrow(w))
for (key in names(w)) stopifnot(identical(f32(csv[[key]]), as.numeric(w[[key]])))

firm <- rep(w$id, each = 10L)
t <- rep(0:9, nrow(w))
logr <- as.matrix(w[6:15])
pat <- as.matrix(w[16:25])
index <- cbind(firm, t + 1L)
long <- data.frame(id = firm, year = 70 + t, w[firm, 1:5],
                   LOGR = logr[index], PAT = pat[index])
derived <- long
derived$NEWPAT <- ifelse(long$PAT == 0, 0.5, long$PAT)
derived$LPAT <- f32(log(derived$NEWPAT))
derived$DPAT <- as.numeric(long$PAT > 0)
derived$RANDD <- f32(exp(long$LOGR))
for (k in 1:5) {
  derived[[paste0("LOGRL", k)]] <- logr[cbind(firm, ifelse(t < k, NA_integer_, t + 1L - k))]
}
for (k in 2:5) derived[[paste0("dyear", k)]] <- as.numeric(long$year == 74 + k)
final <- derived
final$NEWPAT <- NULL
stopifnot(nrow(final) == 3460, sum(is.na(final$ARDSSIC)) == 100,
          sum(is.na(final$LOGRL5)) == 1730)

saved <- readstata13::read.dta13(file.path(root, "patr7079.dta"), convert.factors = FALSE)
stopifnot(identical(names(saved), names(final)), identical(dim(saved), dim(final)),
          attr(saved, "version") == 118, attr(saved, "byteorder") == "LSF",
          all(attr(saved, "types") == ifelse(names(final) == "year", 65530L, 65527L)))
for (key in names(final)) {
  if (!identical(as.numeric(saved[[key]]), as.numeric(final[[key]]))) stop("DTA mismatch in ", key)
}
labels <- c(id = "id", LOGR = "Ln(R&D)", PAT = "Patents", LPAT = "Ln(Patents)",
            DPAT = "Patent Indicator", RANDD = "R&D", LOGRL1 = "Ln(R&D) lagged once",
            LOGRL2 = "Ln(R&D) lagged twice", LOGRL3 = "Ln(R&D) lagged three times",
            LOGRL4 = "Ln(R&D) lagged four times", LOGRL5 = "Ln(R&D) lagged five times")
expected_labels <- unname(labels[names(final)])
expected_labels[is.na(expected_labels)] <- ""
stopifnot(identical(attr(saved, "var.labels"), expected_labels))
restored <- tail(report("LabelResult"), 1)[[1]]
pairs <- restored$metadata$variable_labels
stopifnot(identical(restored$action, "list"), nrow(pairs) == 11L,
          setequal(pairs[,1], names(labels)), identical(pairs[,2], unname(labels[pairs[,1]])))
cat("346 wide records and 3,460 x 21 Stata cells including missing values, storage and labels agree\n")

# Check storage and variable order, the four native summary stages and the
# published display. The source log has no fourth describe after dropping NEWPAT.
pieces <- function(line) strsplit(trimws(line), "[[:space:]]+")[[1]]
rounded <- function(values, tokens, name) {
  digits <- ifelse(grepl(".", tokens, fixed = TRUE), nchar(sub("^.*\\.", "", tokens)), 0L)
  stopifnot(length(values) == length(tokens), all(is.finite(values)))
  if (any(abs(values - as.numeric(tokens)) > 0.500001 * 10^(-digits))) {
    stop("published rounding mismatch for ", name)
  }
}
check_values <- function(actual, expected, key) {
  if (length(actual) != length(expected) || !all(is.finite(actual)) ||
      any(abs(actual - expected) > 1e-10 + 1e-12 * abs(expected))) {
    stop("numerical mismatch in ", key)
  }
}
descriptions <- report("DescribeResult")
summaries <- report("SummarizeResult")
stopifnot(length(summaries) == 4L, length(descriptions) == 4L)
frames <- list(w, long, derived, final)
for (stage in seq_along(frames)) {
  d <- frames[[stage]]
  schema <- descriptions[[stage]]$dataset
  storage <- ifelse(names(d) == "year", "TINYINT", "FLOAT")
  stopifnot(identical(schema$columns$name, names(d)), identical(schema$columns$data_type, storage),
            schema$row_count == nrow(d))
  if (stage <= 3L) {
    section <- ref_log[list(114:151, 206:226, 325:358)[[stage]]]
    fields <- grep("^\\w+ +(float|byte) +%", section, value = TRUE)
    stopifnot(identical(vapply(fields, function(s) pieces(s)[1], "", USE.NAMES = FALSE), names(d)),
              identical(vapply(fields, function(s) pieces(s)[2], "", USE.NAMES = FALSE),
                        ifelse(storage == "FLOAT", "float", "byte")))
    observed <- trimws(sub("^\\w+ +(float|byte) +[^ ]+", "", fields))
    expected <- if (stage == 3L) labels[names(d)] else c(id = "id")[names(d)]
    expected[is.na(expected)] <- ""
    stopifnot(identical(observed, unname(expected)))
  }
  rows <- summaries[[stage]]$rows
  lines <- ref_log[list(152:190, 227:243, 359:389, 395:423)[[stage]]]
  printed <- grep("^ *\\w+ +\\| +[0-9]", lines, value = TRUE)
  stopifnot(length(printed) == ncol(d), identical(rows$variable, names(d)))
  for (j in seq_along(d)) {
    x <- d[[j]][!is.na(d[[j]])]
    tokens <- pieces(printed[j])
    key <- names(d)[j]
    stopifnot(tokens[1] == key, tokens[2] == "|",
              as.integer(tokens[3]) == length(x), rows$count[j] == length(x))
    reference <- c(mean(x), sd(x), min(x), max(x))
    native <- as.numeric(rows[j, c("mean", "std_dev", "minimum", "maximum")])
    check_values(native, reference, key)
    rounded(native, tokens[4:7], key)
  }
}
cat("Verified four ordered schemas, three published describes and 78 summary rows\n")

xt <- report("XtSumResult")[[1]]
rows <- xt$rows
starts <- grep("^\\w+ +overall +\\|", ref_log)
stopifnot(xt$id_variable == "id", identical(rows$variable, names(final)), length(starts) == 21L)
spread <- function(x) c(sd(x), min(x), max(x))
for (j in seq_along(final)) {
  key <- names(final)[j]
  x <- final[[j]]
  ok <- !is.na(x)
  ids <- final$id[ok]
  x <- x[ok]
  b <- tapply(x, ids, mean)
  within <- x - b[as.character(ids)] + mean(x)
  expected <- c(mean(x), spread(x), spread(b), spread(within))
  fields <- c("overall_mean", "overall_sd", "overall_min", "overall_max",
              "between_sd", "between_min", "between_max", "within_sd", "within_min", "within_max")
  native <- as.numeric(rows[j, fields])
  check_values(native, expected, key)
  printed <- ref_log[starts[j] + 0:2]
  stopifnot(pieces(printed[1])[1] == key)
  values <- unlist(lapply(strsplit(printed, "|", fixed = TRUE), function(line) pieces(line[2])))
  rounded(native, values, key)
  counts <- as.integer(sub("^.*= *", "", printed))
  stopifnot(identical(counts, c(length(x), length(b), as.integer(length(x)/length(b)))),
            rows$overall_n[j] == length(x), rows$between_n[j] == length(b),
            rows$within_n[j] == length(x), rows$mean_t[j] == length(x)/length(b))
}
stopifnot(identical(report("SaveResult")[[1]]$dataset, report("LoadResult")[[2]]$dataset),
          report("KeepResult")[[1]]$dataset$row_count == 1730,
          tail(report("TableResult"), 1)[[1]]$rows[1, 1] == 1730)
cat("Verified 21 panel decompositions and the 1,730-row lag-complete sample\n")

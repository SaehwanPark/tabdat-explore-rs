# Optional independent reader. Run from the repository root with readstata13.
args <- commandArgs(trailingOnly = TRUE)
stopifnot(length(args) == 1L)
exe <- normalizePath(args[1], mustWork = TRUE)
src <- normalizePath("crates/tabdat-runtime/tests/fixtures/stata_labels_v110.dta",
                     mustWork = TRUE)
scratch <- tempfile("stata-save-")
dir.create(scratch)
check <- function() {
  old <- setwd(scratch)
  on.exit({
    setwd(old)
    unlink(scratch, recursive = TRUE)
  })
  writeLines(c(
    sprintf('use "%s"', src),
    'label variable rate "비율"',
    'label define other 2 "두 번째" -9 "기타"',
    'save labelled.dta',
    'sql select true as flag, 100::tinyint as b, 32740::smallint as i, 2147483620::integer as j, 9007199254740992::bigint as k, 3.5::float as r, repeat(\'가\',681)||\'ab\' as note union all select false,101::tinyint,32741::smallint,2147483621::integer,(-9007199254740992)::bigint,0.25::float,NULL into edge',
    'save edge.dta'
  ), "save.td", useBytes = TRUE)
  out <- system2(exe, c("--text", "-f", "save.td"), stdout = TRUE, stderr = TRUE)
  if (!is.null(attr(out, "status"))) stop(paste(out, collapse = "\n"))

  x <- readstata13::read.dta13("labelled.dta", convert.factors = FALSE)
  sets <- attr(x, "label.table")
  stopifnot(
    attr(x, "version") == 118, attr(x, "byteorder") == "LSF",
    identical(names(x), c("id", "status", "note", "rate")),
    all(x$id == c(2, 1, 3)), identical(as.integer(x$status), c(2L, 1L, NA_integer_)),
    identical(x$note, c("observed", "known", "other")),
    identical(x$rate, c(1.25, NA, 3.5)),
    identical(attr(x, "var.labels"), c("Source identifier", "Employment status", "Recorded note", "비율")),
    identical(unname(attr(x, "val.labels")), c("", "status", "", "")),
    identical(sets$status, c("full time" = 1L, "part time" = 2L)),
    identical(sets$other, c("기타" = -9L, "두 번째" = 2L))
  )

  y <- readstata13::read.dta13("edge.dta", convert.factors = FALSE)
  stopifnot(
    all(attr(y, "types") == c(65530, 65529, 65528, 65526, 65526, 65527, 2045)),
    all(y$flag == c(1, 0)), all(y$b == c(100, 101)), all(y$i == c(32740, 32741)),
    all(y$j == c(2147483620, 2147483621)), all(y$k == c(2^53, -2^53)),
    all(y$r == c(3.5, 0.25)),
    y$note[1] == paste0(strrep("가", 681), "ab"), y$note[2] == ""
  )
  cat("Stata 118 labels, order, missingness, storage and boundary values verified with readstata13",
      as.character(packageVersion("readstata13")), "\n")
}
check()

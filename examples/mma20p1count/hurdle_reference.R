# Rscript hurdle_reference.R randdata.dta OUTPUT_DIRECTORY
options(digits = 17)
args <- commandArgs(TRUE)
stopifnot(length(args) == 2L)
script <- sub("^--file=", "", grep("^--file=", commandArgs(), value = TRUE)[1])
source(file.path(dirname(script), "../../crates/tabdat-stats/tests/fixtures/zero_inflated/reference.R"))
source(file.path(dirname(script), "../../crates/tabdat-stats/tests/fixtures/hurdle/reference.R"))
out <- args[2]
dir.create(out, recursive = TRUE, showWarnings = FALSE)
r <- foreign::read.dta(args[1], convert.factors = FALSE)
count <- c("logc", "idp", "lpi", "fmde", "physlm", "disea", "hlthg", "hlthf", "hlthp",
           "linc", "lfam", "educdec", "xage", "female", "child", "fchild", "black")
positive <- c("logc", "idp", "physlm", "female", "child")
raw <- data.frame(source_row = seq_len(nrow(r)), person = r$zper, study_year = r$year,
                  y = r$mdvis, r[count])
d <- na.omit(raw)
d$unit <- d$person
missing <- which(!complete.cases(raw))
stopifnot(nrow(raw) == 20190L, identical(missing, c(9746L, 10153L, 10400L, 10859L)),
          identical(missing, which(is.na(raw$educdec))), nrow(d) == 20186L,
          !anyDuplicated(d[c("person", "study_year")]), length(unique(d$unit)) == 5908L,
          sum(d$y == 0) == 6308L, sum(d$y) == 57746L, max(d$y) == 77)
exact <- function(x) ifelse(is.na(x), "", sprintf("%.17g", x))
write.csv(as.data.frame(lapply(raw, exact)), file.path(out, "source.csv"),
          row.names = FALSE, quote = FALSE)


for (dist in c("poisson","negbin")) {
  fit <- hurdle_fit(d,count,positive,dist)
  if (dist=="negbin") fit$stats <- c(fit$stats,alpha=exp(tail(fit$b,1)))
  write_zi_fit(dist,fit,out)
  cat(dist,fit$stats,"delta",fit$delta,"\n")
}
cat(R.version.string,"pscl",as.character(packageVersion("pscl")),
    "numDeriv",as.character(packageVersion("numDeriv")),"\n")

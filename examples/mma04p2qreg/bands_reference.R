# Independent sup-t calibration from common quantreg 6.1 simplex refits.
# Rscript bands_reference.R data row_draws.csv cluster_draws.csv output-directory
a <- commandArgs(TRUE)
stopifnot(length(a) == 4)
dir.create(a[4], showWarnings = FALSE, recursive = TRUE)
real <- endsWith(a[1], ".dta")
if (real) {
  source <- foreign::read.dta(a[1], convert.factors = FALSE)
  d <- data.frame(row = seq_len(nrow(source)), lnmed = source$lhhex12m,
                  lntotal = source$lhhexp1, commune = source$commune)
  model <- lnmed ~ lntotal
  term <- "lntotal"
  group <- "commune"
  grid <- (1:19) / 20
  subset_grid <- c(.05, .1, .25, .5, .75, .9, .95)
  b <- 200L
} else {
  d <- read.csv(a[1])
  model <- y ~ x + z
  term <- "z"
  group <- "group"
  grid <- subset_grid <- c(.25, .5, .75)
  b <- 80L
}
read_indices <- function(path, n) {
  tab <- read.csv(path)
  if ("indices" %in% names(tab)) {
    stopifnot(identical(tab$replication, seq_len(b)))
    ix <- lapply(tab$indices, function(s) as.integer(strsplit(s, ":", fixed = TRUE)[[1]]) + 1L)
  } else {
    stopifnot(identical(tab$replicate, seq_len(b)))
    ix <- lapply(seq_len(b), function(i) as.integer(tab[i, -1]))
  }
  stopifnot(all(lengths(ix) == n), all(unlist(ix) %in% seq_len(n)))
  ix
}
save_table <- function(file, tab) {
  encode <- function(x) if (is.double(x)) sprintf("%.17g", x) else x
  write.csv(lapply(tab, encode), file.path(a[4], file), row.names = FALSE, quote = FALSE)
}
band <- function(tag, taus, point, refits, ols) {
  se <- apply(refits, 2, sd)
  stopifnot(all(se > 0), all(is.finite(refits)))
  scores <- abs(sweep(sweep(refits, 2, point), 2, se, "/"))
  maxima <- apply(scores, 1, max)
  c95 <- unname(quantile(maxima, .95, type = 1))
  out <- data.frame(quantile = taus, estimate = point, standard_error = se,
                    lower = point - c95 * se, upper = point + c95 * se,
                    ols_coefficient = ols, critical_value = c95)
  save_table(paste0(tag, ".csv"), out)
  cat(tag, "critical value", format(c95, digits = 12), "draws within", sum(maxima <= c95),
      "of", b, "\n")
}

for (clustered in c(FALSE, TRUE)) {
  selected <- all.vars(model)
  if (clustered) selected <- c(selected, group)
  s <- d[complete.cases(d[selected]), ]
  if (clustered) {
    id <- s[[group]]
    units <- split(seq_along(id), factor(id, levels = unique(id)))
    ix <- read_indices(a[3], length(units))
    rows <- lapply(ix, function(keys) unlist(units[keys], use.names = FALSE))
    taus <- subset_grid
    tag <- "cluster"
    stopifnot(length(units) == (if (real) 194L else 20L))
    save_table("counts.csv", data.frame(n = lengths(rows)))
  } else {
    rows <- read_indices(a[2], nrow(s))
    taus <- grid
    tag <- "iid"
  }
  stopifnot(nrow(s) == (if (real) 5006L else if (clustered) 100L else 101L))
  coeff <- function(data) {
    unname(coef(quantreg::rq(model, tau = taus, data = data, method = "br"))[term, ])
  }
  point <- coeff(s)
  refits <- t(vapply(rows, function(ix) coeff(s[ix, ]), numeric(length(taus))))
  ols <- unname(coef(lm(model, data = s))[term])
  band(tag, taus, point, refits, ols)
  if (real && !clustered) {
    j <- match(subset_grid, taus)
    band("matched", subset_grid, point[j], refits[, j], ols)
  }
}
cat(R.version.string, "quantreg", as.character(packageVersion("quantreg")), "\n")

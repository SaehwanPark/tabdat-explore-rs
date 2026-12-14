#!/usr/bin/env Rscript
# Independent reconstruction of the Table 26.2 designs. Run against one output directory.
args <- commandArgs(TRUE)
stopifnot(length(args) == 1L)
read <- function(name) read.csv(file.path(args[1], paste0("power_", name, ".csv")),
                                stringsAsFactors = FALSE, check.names = FALSE)
cfg <- read("design")
stopifnot(nrow(cfg) == 1L)
n <- cfg$observations
m <- cfg$replications
stopifnot(n >= 10, n <= 1000, m >= 2, m <= 100, cfg$seed > 0, cfg$seed < 2147483647)
checks <- 0L
compare <- function(label, x, y, tolerance, relative = FALSE) {
  stopifnot(identical(dim(x), dim(y)), length(x) == length(y), all(is.finite(x)), all(is.finite(y)))
  delta <- abs(x - y)
  if (relative) delta <- delta / pmax(abs(y), .Machine$double.xmin)
  if (max(delta) > tolerance) {
    j <- which.max(delta)
    stop(sprintf("%s mismatch at %d, %.17g against %.17g, error %.4g", label, j, x[j], y[j], delta[j]))
  }
  checks <<- checks + length(x)
  cat(label, length(x), "max error", format(max(delta), digits = 4), "\n")
}

# A sequential recurrence independently verifies the SQL jumps. Products
# stay below 2^53. Draws are in replication, row and then variable order.
state <- as.double(cfg$seed)
states <- numeric(4 * n * m)
for (j in seq_along(states)) {
  state <- (state * 16807) %% 2147483647
  states[j] <- state
}
u <- matrix(states / 2147483647, ncol = 4, byrow = TRUE)
multiplier <- qnorm(u[,2], 10, .01)
ex <- qnorm(u[,3])
ey <- qnorm(u[,4])
shocks <- read("shocks")
stopifnot(nrow(shocks) == n*m, all(shocks$seed == cfg$seed),
          identical(shocks$replicate, rep(seq_len(m), each = n)),
          identical(shocks$row_id, rep(seq_len(n), times = m)))
compare("draws", as.matrix(shocks[,4:7]), cbind(u[,1], multiplier, ex, ey), 5e-13)

heading <- c(.00025, .0025, .025, .25, 2.5, 25)
text <- c(.001, .01, .1, 1, 5, 10, 50, 100, 1000, 5000)
fixed <- sort(c(0, heading, text))
r <- rep(c(fixed, text), each = 2)
signal <- rep(c("fixed", "varying"), 2 * c(length(fixed), length(text)))
sd_y <- rep(c(0, .25), length(r)/2)
grid <- ifelse(r == 0, "baseline", ifelse(r %in% heading, "heading", "text"))
k <- length(r)
fits <- read("fits")
report <- read("summary")
stopifnot(k == 54L, nrow(fits) == k*m, nrow(report) == k,
          all(report$replications == m), identical(fits$replicate, rep(seq_len(m), each = k)))
for (d in list(fits, report)) {
  times <- nrow(d) / k
  stopifnot(all(d$observations == n), all(d$seed == cfg$seed),
            identical(d$grid, rep(grid, times)), identical(d$ratio, rep(r, times)),
            identical(d$signal, rep(signal, times)), identical(d$sd_y, rep(sd_y, times)))
}

est <- matrix(NA_real_, nrow(fits), 4)
for (i in seq_len(m)) {
  ids <- (i-1)*n + seq_len(n)
  for (j in seq_len(k)) {
    varying <- signal[j] == "varying"
    x0 <- if (varying) 100.5 + (u[ids,1] - .5)/sqrt(r[j]) else 100 + u[ids,1]
    x <- x0 + ex[ids] * sqrt(if (varying) 1/12 else r[j]/12)
    y <- 4 * x0^.4 * multiplier[ids] + sd_y[j]*ey[ids]
    stopifnot(all(x > 0), all(y > 0))
    b <- lm.fit(cbind(1, log(x)), log(y))$coefficients
    # At ratio 5000 the true predictor can have a log SD near 4e-5.
    # Shift the log origin before fitting, preserving the slope with an intercept.
    tx <- log1p((x0 - 100.5)/100.5)
    ty <- log1p((y - 250)/250)
    latent <- lm.fit(cbind(1, tx), ty)$coefficients[2]
    est[(i-1)*k+j,] <- c(b, latent, b[2]-latent)
    if (i == 1 && !varying && r[j] == .25 && sd_y[j] == .25) {
      model <- lm(log(y) ~ log(x))
      example <- cbind(x0, x, y, log(x), log(y), predict(model, interval = "confidence"))
    }
  }
}
compare("measured coefficients", as.matrix(fits[,c("intercept", "slope")]), est[,1:2], 2e-11)
compare("latent and changes", as.matrix(fits[,c("latent_slope", "paired_change")]), est[,3:4], 2e-10)
mcse <- function(v) sd(v) / sqrt(m)
summary_expected <- t(vapply(seq_len(k), function(j) {
  f <- est[seq(j, nrow(est), by = k),]
  c(mean(f[,1]), mean(f[,2]), mcse(f[,2]), mean(f[,3]), mean(f[,4]), mcse(f[,4]), .4/(1+r[j]))
}, numeric(7)))
compare("Monte Carlo summaries", as.matrix(report[,8:14]), summary_expected, 2e-10)

table <- read("heading")
j <- which(grid == "heading" & sd_y == .25)
printed <- c(.393, .383, .341, .217, .063, .020)
compare("heading", as.matrix(table), cbind(heading, log10(heading), printed, summary_expected[j,2],
        summary_expected[j,2] - printed, summary_expected[j,3], summary_expected[j-1,2],
        summary_expected[j,5:6]), 2e-11)
fixed_text <- which(grid == "text" & sd_y == .25 & signal == "fixed")
vary_text <- which(grid == "text" & sd_y == .25 & signal == "varying")
slopes <- matrix(est[,2], k, m)
diffs <- slopes[vary_text,] - slopes[fixed_text,]
delta <- rowMeans(diffs)
se <- apply(diffs, 1, mcse)
compare("text", as.matrix(read("text")), cbind(text, log10(text), rowMeans(slopes[fixed_text,]),
        rowMeans(slopes[vary_text,]), .4/(1+text), delta, se, delta-2*se, delta+2*se), 2e-11)

one <- read("example")
stopifnot(identical(one$row_id, seq_len(n)))
compare("first replication", as.matrix(one[,-1]), example, 2e-11)
events <- lapply(readLines(file.path(args[1], "results.jsonl")), jsonlite::fromJSON)
regressions <- Filter(function(e) e$result_type == "RegressionResult", events)
stopifnot(length(regressions) == 1L)
fit <- regressions[[1]]$data
stopifnot(fit$observation_count == n, fit$df_residual == n-2,
          fit$sample$dropped_observations == 0, fit$covariance == "nonrobust",
          identical(fit$coefficients$name, c("intercept", "ln_x")))
s <- summary(model)
compare("fit", c(fit$coefficients$value, fit$coefficients$standard_error, fit$coefficients$statistic,
        fit$r_squared, fit$adjusted_r_squared, fit$root_mse, fit$log_likelihood),
        c(s$coefficients[,1:3], s$r.squared, s$adj.r.squared, s$sigma, as.numeric(logLik(model))), 2e-9)
compare("covariance", fit$covariance_matrix, unname(vcov(model)), 2e-10)
compare("relative t tails", fit$coefficients$p_value, s$coefficients[,4], 2e-9, TRUE)
# Compare embedded data and every rendered vertex on both line charts.
for (name in c("heading", "text")) {
  source <- read(name)
  svg <- xml2::read_xml(file.path(args[1], paste0("power_", name, ".svg")))
  lines <- xml2::xml_find_all(svg, "//*[@class='line-series']")
  columns <- if (name == "heading") c("simulated", "no_y_noise", "printed") else c("shift", "lower", "upper")
  stopifnot(identical(xml2::xml_attr(lines, "data-variable"), columns))
  attr_num <- function(key) as.numeric(xml2::xml_attr(svg, paste0("data-", key)))
  coord <- function(v, axis) {
    lo <- attr_num(paste0(axis, "-min"))
    hi <- attr_num(paste0(axis, "-max"))
    (v-lo)/(hi-lo)
  }
  for (j in seq_along(columns)) {
    get_values <- function(key) as.numeric(strsplit(xml2::xml_attr(lines[[j]], key), ",", fixed = TRUE)[[1]])
    x <- source$log_ratio
    y <- source[[columns[j]]]
    stopifnot(all(get_values("data-row-indices") == seq_along(x)-1),
              identical(get_values("data-x-values"), x), identical(get_values("data-y-values"), y))
    path <- xml2::xml_attr(lines[[j]], "d")
    stopifnot(startsWith(path, "M"), lengths(regmatches(path, gregexpr("M", path))) == 1)
    vertices <- scan(text = gsub("[ML]", " ", path), what = numeric(), quiet = TRUE)
    px <- attr_num("plot-left") + coord(x, "x")*attr_num("plot-width")
    py <- attr_num("plot-top") + (1-coord(y, "y"))*attr_num("plot-height")
    compare(columns[j], vertices, as.vector(rbind(px,py)), 1e-9)
  }
}
cat(R.version.string, checks, "numbers checked\n")

# Independent Base R reference for the Chapter 11 exponential bootstrap.
# Usage: Rscript reference.R SOURCE_CSV DRAWS_CSV FRESH_REFERENCE_DIRECTORY
args <- commandArgs(TRUE)
stopifnot(
  length(args) == 3,
  file.exists(args[1]),
  file.exists(args[2]),
  !file.exists(args[3])
)

source <- read.csv(args[1], check.names = FALSE, stringsAsFactors = FALSE)
draws <- read.csv(args[2], check.names = FALSE, stringsAsFactors = FALSE)
stopifnot(
  identical(names(source), c("source_row", "duration", "x", "z")),
  identical(names(draws), c("replication", "position", "source_row")),
  nrow(source) > 0L,
  nrow(draws) > 0L,
  all(vapply(source, is.numeric, logical(1))),
  all(vapply(draws, is.numeric, logical(1))),
  all(is.finite(as.matrix(source))),
  all(is.finite(as.matrix(draws)))
)

n <- nrow(source)
stopifnot(
  all(source$source_row == floor(source$source_row)),
  all(source$source_row == seq_len(n)),
  all(source$duration > 0),
  all(draws$replication == floor(draws$replication)),
  all(draws$position == floor(draws$position)),
  all(draws$source_row == floor(draws$source_row)),
  all(draws$replication >= 1),
  all(draws$position >= 1 & draws$position <= n),
  all(draws$source_row >= 1 & draws$source_row <= n)
)

replications <- max(draws$replication)
stopifnot(
  sort(unique(draws$replication)) == seq_len(replications),
  nrow(draws) == n * replications,
  all(draws$replication == rep(seq_len(replications), each = n)),
  all(draws$position == rep(seq_len(n), times = replications))
)

fit_exponential <- function(sample) {
  count <- nrow(sample)
  fit <- glm(
    rep(1, count) ~ x + z + offset(log(duration)),
    data = sample,
    family = poisson(),
    control = glm.control(epsilon = 1e-12)
  )
  stopifnot(identical(as.integer(fit$rank), 3L))
  design <- model.matrix(fit)
  offset <- log(sample$duration)
  poisson_coefficient <- unname(coef(fit))
  # Refine glm's IRLS iterate with the direct Poisson score and observed
  # information. This keeps the reference independent while matching the
  # converged beta and covariance rather than the last weighted least-squares
  # covariance update retained by glm.
  for (iteration in seq_len(8)) {
    eta <- drop(design %*% poisson_coefficient) + offset
    mu <- exp(eta)
    score <- drop(crossprod(design, 1 - mu))
    information <- crossprod(design * sqrt(mu))
    step <- solve(information, score)
    poisson_coefficient <- poisson_coefficient + step
    if (max(abs(step)) < 1e-13) {
      break
    }
  }
  eta <- drop(design %*% poisson_coefficient) + offset
  mu <- exp(eta)
  information <- crossprod(design * sqrt(mu))
  stopifnot(
    all(is.finite(poisson_coefficient)),
    all(is.finite(mu)),
    max(abs(drop(crossprod(design, 1 - mu)))) < 1e-10
  )
  coefficient_order <- c("x", "z", "(Intercept)")
  coefficient_index <- match(coefficient_order, colnames(design))
  coefficient <- -poisson_coefficient[coefficient_index]
  standard_error <- sqrt(diag(solve(information)))[coefficient_index]
  stopifnot(
    isTRUE(fit$converged),
    all(is.finite(coefficient)),
    all(is.finite(standard_error))
  )
  list(
    coefficient = coefficient,
    standard_error = standard_error,
    normalized_log_likelihood = sum(eta - mu),
    duration_log_likelihood = sum(eta - mu) - sum(log(sample$duration))
  )
}

baseline_fit <- fit_exponential(source)
baseline <- data.frame(
  parameter = c("x", "z", "intercept"),
  estimate = baseline_fit$coefficient,
  standard_error = baseline_fit$standard_error,
  stringsAsFactors = FALSE
)

replicate_rows <- vector("list", replications)
for (replication in seq_len(replications)) {
  first <- (replication - 1L) * n + 1L
  last <- replication * n
  source_rows <- as.integer(draws$source_row[first:last])
  replicate_fit <- fit_exponential(source[source_rows, , drop = FALSE])
  replicate_rows[[replication]] <- data.frame(
    replication = replication,
    bx = replicate_fit$coefficient[1L],
    bz = replicate_fit$coefficient[2L],
    se_x = replicate_fit$standard_error[1L],
    se_z = replicate_fit$standard_error[2L],
    t_x = (replicate_fit$coefficient[1L] - baseline_fit$coefficient[1L]) /
      replicate_fit$standard_error[1L],
    t_z = (replicate_fit$coefficient[2L] - baseline_fit$coefficient[2L]) /
      replicate_fit$standard_error[2L],
    stringsAsFactors = FALSE
  )
}
replicate_table <- do.call(rbind, replicate_rows)
stopifnot(all(is.finite(as.matrix(replicate_table))))

type2_quantiles <- function(values, probabilities) {
  as.numeric(quantile(values, probs = probabilities, type = 2, names = FALSE))
}

table_row <- function(quantity, values) {
  probabilities <- c(.01, .05, .10, .25, .50, .75, .90, .95, .99, .025, .975)
  quantiles <- type2_quantiles(values, probabilities)
  data.frame(
    quantity = quantity,
    mean = mean(values),
    sd = sd(values),
    min = min(values),
    p01 = quantiles[1L],
    p05 = quantiles[2L],
    p10 = quantiles[3L],
    p25 = quantiles[4L],
    p50 = quantiles[5L],
    p75 = quantiles[6L],
    p90 = quantiles[7L],
    p95 = quantiles[8L],
    p99 = quantiles[9L],
    max = max(values),
    p025 = quantiles[10L],
    p975 = quantiles[11L],
    stringsAsFactors = FALSE
  )
}

table <- rbind(
  table_row("coefficient_z", replicate_table$bz),
  table_row("pivot_z", replicate_table$t_z)
)

bz <- baseline_fit$coefficient[2L]
sez <- baseline_fit$standard_error[2L]
bootstrap_se <- sd(replicate_table$bz)
bias <- mean(replicate_table$bz) - bz
wald <- bz / bootstrap_se
t_observed <- bz / sez
t_abs_cutoff <- type2_quantiles(abs(replicate_table$t_z), .95)
pivot_quantiles <- type2_quantiles(replicate_table$t_z, c(.025, .975))
coefficient_quantiles <- type2_quantiles(replicate_table$bz, c(.025, .975))
intervals <- data.frame(
  bootstrap_se = bootstrap_se,
  bias = bias,
  wald = wald,
  t_observed = t_observed,
  t_abs_cutoff = t_abs_cutoff,
  percentile_lower = coefficient_quantiles[1L],
  percentile_upper = coefficient_quantiles[2L],
  bootstrap_t_lower = bz - pivot_quantiles[2L] * sez,
  bootstrap_t_upper = bz - pivot_quantiles[1L] * sez,
  author_plus_lower = bz + pivot_quantiles[1L] * sez,
  author_plus_upper = bz + pivot_quantiles[2L] * sez
)

# Figure 11.1 uses a variance-one Epanechnikov kernel on the studentized z
# coefficient. The bandwidth and 50-point grid follow density.td exactly.
pivots <- replicate_table$t_z
stopifnot(
  length(pivots) >= 2L,
  length(pivots) <= 2000L,
  all(is.finite(pivots)),
  is.finite(sd(pivots)),
  sd(pivots) > 0
)
pivot_iqr <- diff(quantile(pivots, probs = c(.25, .75), type = 7, names = FALSE))
pivot_scale <- if (pivot_iqr > 0) min(sd(pivots), pivot_iqr / 1.349) else sd(pivots)
bandwidth <- 0.9 * pivot_scale / length(pivots)^0.2
grid <- min(pivots) + (max(pivots) - min(pivots)) * (0:49) / 49
kde <- vapply(
  grid,
  function(point) {
    mean(pmax(0, 1 - ((point - pivots) / bandwidth)^2 / 5)) *
      3 / (4 * sqrt(5) * bandwidth)
  },
  numeric(1)
)
density <- data.frame(
  pivot = grid,
  kde = kde,
  standard_normal = dnorm(grid),
  bandwidth = bandwidth
)

run <- data.frame(
  observations = n,
  replications = replications,
  seed = 20001,
  normalized_log_likelihood = baseline_fit$normalized_log_likelihood,
  duration_log_likelihood = baseline_fit$duration_log_likelihood
)

write_numeric <- function(data, path) {
  formatted <- as.data.frame(lapply(
    data,
    function(column) if (is.numeric(column)) sprintf("%.17g", column) else column
  ))
  write.table(
    formatted, path, sep = ",", quote = FALSE, row.names = FALSE,
    col.names = TRUE
  )
}

dir.create(args[3])
write_numeric(baseline, file.path(args[3], "baseline.csv"))
write_numeric(run, file.path(args[3], "run.csv"))
write_numeric(replicate_table, file.path(args[3], "replicates.csv"))
write_numeric(table, file.path(args[3], "table.csv"))
write_numeric(intervals, file.path(args[3], "intervals.csv"))
write_numeric(density, file.path(args[3], "density.csv"))
cat(
  "observations", n, "replications", replications,
  "normalized LL", baseline_fit$normalized_log_likelihood,
  "duration LL", baseline_fit$duration_log_likelihood, "\n"
)

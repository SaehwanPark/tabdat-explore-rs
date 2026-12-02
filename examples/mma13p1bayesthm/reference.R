# Independent normal-mean update and density evaluation for Figure 13.1.
args <- commandArgs(TRUE)
stopifnot(length(args) == 2, !file.exists(args[2]))
prior <- read.csv(args[1], check.names = FALSE)
stopifnot(
  nrow(prior) == 1, all(is.finite(as.matrix(prior))),
  prior$sample_size > 0, prior$sample_size == floor(prior$sample_size),
  prior$observation_variance > 0, prior$prior_variance > 0
)

likelihood_variance <- prior$observation_variance / prior$sample_size
joint_variance <- likelihood_variance + prior$prior_variance
posterior_mean <- (prior$prior_mean * likelihood_variance +
  prior$sample_mean * prior$prior_variance) / joint_variance
posterior_variance <- likelihood_variance * prior$prior_variance / joint_variance
summary <- cbind(prior, likelihood_variance, posterior_mean, posterior_variance)

theta <- seq_len(150) / 10
curves <- data.frame(
  theta = theta,
  likelihood = dnorm(theta, prior$sample_mean, sqrt(likelihood_variance)),
  prior = dnorm(theta, prior$prior_mean, sqrt(prior$prior_variance)),
  posterior = dnorm(theta, posterior_mean, sqrt(posterior_variance))
)
stopifnot(dir.create(args[2]))
write_numeric <- function(data, name) {
  values <- as.data.frame(lapply(data, function(x) sprintf("%.17g", x)))
  write.table(values, file.path(args[2], name), sep = ",", quote = FALSE, row.names = FALSE)
}
write_numeric(summary, "normal_summary.csv")
write_numeric(curves, "normal_curves.csv")

//! Exponential PH with independent mean-one frailty (inverse-Gaussian or gamma).
use super::*;
use crate::{
  InverseGaussianFrailty,
  distributions::chi_square_tail,
  estimates::normal_inference,
  gaussian_mle::Solution,
  inverse_gaussian::{self as ig, Baseline, FrailtyDistribution},
  matrix::joint_score_sandwich,
};

/// Joint ML of PH coefficients and log variance. A cluster key changes the
/// sandwich units only. Each spell still has its own latent multiplier.
pub fn fit_exponential_inverse_gaussian(
  problem: &EstimationProblem,
  failure_variable: &str,
  events: &[f64],
  robust: bool,
  cluster_variable: Option<&str>,
) -> Result<ExponentialResult, StatsError> {
  fit_exponential_frailty(
    problem,
    failure_variable,
    events,
    robust,
    cluster_variable,
    FrailtyDistribution::InverseGaussian,
  )
}

/// Joint ML of PH coefficients and log variance under unshared mean-one gamma frailty.
pub fn fit_exponential_gamma(
  problem: &EstimationProblem,
  failure_variable: &str,
  events: &[f64],
  robust: bool,
  cluster_variable: Option<&str>,
) -> Result<ExponentialResult, StatsError> {
  fit_exponential_frailty(
    problem,
    failure_variable,
    events,
    robust,
    cluster_variable,
    FrailtyDistribution::Gamma,
  )
}

fn fit_exponential_frailty(
  problem: &EstimationProblem,
  failure_variable: &str,
  events: &[f64],
  robust: bool,
  cluster_variable: Option<&str>,
  dist: FrailtyDistribution,
) -> Result<ExponentialResult, StatsError> {
  problem.validate()?;
  let n = problem.observation_count();
  let k = problem.parameter_count();
  let p = k + 1;
  if n > MAX_EXPONENTIAL_OBSERVATIONS
    || p > MAX_EXPONENTIAL_PARAMETERS
    || n <= p
    || n * p * p > MAX_EXPONENTIAL_WORK
  {
    return Err(invalid(
      "including lnfrailty, requires N<=10000, P<=64, N>P and N*P^2<=20000000",
    ));
  }
  let names = problem.parameter_names();
  if names.iter().any(|s| s.eq_ignore_ascii_case("lnfrailty"))
    || names.iter().collect::<BTreeSet<_>>().len() != k
  {
    return Err(invalid(
      "parameter names must be unique and lnfrailty is reserved",
    ));
  }
  // The ordinary fit supplies the exact support, sample and exposure
  // checks and the nested likelihood at the zero-variance boundary.
  let mut fit = fit_exponential(problem, failure_variable, events, robust, cluster_variable)?;
  let mut x: Vec<Vec<f64>> = problem
    .design_matrix
    .iter()
    .map(|row| {
      problem
        .include_intercept
        .then_some(1.)
        .into_iter()
        .chain(row.iter().copied())
        .collect()
    })
    .collect();
  let root_n = (n as f64).sqrt();
  let mut scales = vec![0.0_f64; p];
  for row in &x {
    for (scale, value) in scales.iter_mut().zip(row) {
      *scale = scale.hypot(value / root_n);
    }
  }
  scales[k] = 1.;
  if scales.iter().any(|s| !s.is_finite() || *s == 0.) {
    return Err(invalid("zero or unrepresentable predictor scale"));
  }
  for row in &mut x {
    for (v, s) in row.iter_mut().zip(&scales) {
      *v /= s;
    }
  }
  let start: Vec<_> = fit
    .coefficients
    .iter()
    .zip(&scales)
    .map(|(b, s)| b.value * s)
    .collect();
  let logs: Vec<_> = problem.response.iter().map(|t| t.ln()).collect();
  let solution = ig::optimize(
    dist,
    &x,
    &logs,
    events,
    Baseline::Exponential,
    200,
    (&start, fit.normalized_log_likelihood),
    problem.include_intercept,
  )?
  .ok_or_else(|| failed("no regular positive frailty variance; zero-variance boundary"))?;
  let normalized = solution.evaluation.log_likelihood;
  let log_variance = solution.theta[k];
  let df = fit.likelihood_ratio_df;
  let (null, null_variance) = if df == 0 {
    (normalized, log_variance.exp())
  } else {
    fit_null(dist, &fit, &logs, events)?
  };
  let lr = 2. * (normalized - null);
  if !lr.is_finite() || lr < -64. * f64::EPSILON * (1. + normalized.abs() + null.abs()) {
    return Err(failed(
      "full likelihood is below the same-sample frailty null",
    ));
  }
  let groups = fit
    .sample
    .as_ref()
    .and_then(|s| s.cluster_groups.as_deref());
  let mut covariance = if fit.robust {
    let scores = spell_scores(dist, &solution, &x, &logs, events);
    joint_score_sandwich(&solution.inverse, &scores, groups)
  } else {
    solution.inverse
  };
  for (i, row) in covariance.iter_mut().enumerate() {
    for (j, v) in row.iter_mut().enumerate() {
      *v = (*v / scales[i]) / scales[j];
      if !v.is_finite() {
        return Err(failed("unrepresentable joint frailty covariance"));
      }
    }
  }
  let beta: Vec<_> = solution.theta[..k]
    .iter()
    .zip(&scales)
    .map(|(b, s)| b / s)
    .collect();
  fit.coefficients = names
    .into_iter()
    .enumerate()
    .map(|(i, name)| {
      normal_inference(name, beta[i], covariance[i][i])
        .ok_or_else(|| failed("invalid coefficient uncertainty"))
    })
    .collect::<Result<_, _>>()?;
  let report =
    InverseGaussianFrailty::report_for(dist, log_variance, covariance[k][k], null_variance)?;
  match dist {
    FrailtyDistribution::InverseGaussian => fit.inverse_gaussian_frailty = Some(report),
    FrailtyDistribution::Gamma => fit.gamma_frailty = Some(report),
  }
  fit.omnibus_wald = omnibus_wald(
    &beta,
    &covariance,
    fit.include_intercept,
    fit.cluster.as_ref().map(|c| c.group_count),
  );
  fit.covariance_matrix = covariance;
  let (mut adjustment, mut correction) = (0., 0.);
  for (t, &event) in logs.iter().zip(events) {
    if event == 1. {
      add_compensated(&mut adjustment, &mut correction, *t);
    }
  }
  fit.log_likelihood = normalized - adjustment;
  fit.normalized_log_likelihood = normalized;
  fit.null_log_likelihood = null - adjustment;
  fit.null_normalized_log_likelihood = null;
  fit.likelihood_ratio = lr.max(0.);
  fit.likelihood_ratio_p_value = (!fit.robust && df > 0 && null_variance > 0.)
    .then(|| chi_square_tail(fit.likelihood_ratio, df));
  fit.iterations = solution.iterations;
  fit.max_abs_scaled_score = solution.score_bound;
  fit.max_abs_scaled_newton_step = solution.step_bound;
  use ExponentialPredictionKind::*;
  for (i, (row, &t)) in problem
    .design_matrix
    .iter()
    .zip(&problem.response)
    .enumerate()
  {
    fit.fitted_xb[i] = index(&fit, row)?;
    fit.fitted_hazard[i] = exponential_predict_row(&fit, row, Some(t), Hazard)?;
    fit.fitted_cumulative_hazard[i] =
      exponential_predict_row(&fit, row, Some(t), CumulativeHazard)?;
    fit.fitted_survival[i] = (-fit.fitted_cumulative_hazard[i]).exp();
  }
  Ok(fit)
}

fn fit_null(
  dist: FrailtyDistribution,
  fit: &ExponentialResult,
  logs: &[f64],
  events: &[f64],
) -> Result<(f64, f64), StatsError> {
  // Refit the variance under zero slopes. For noconstant, the PH index is
  // fixed at zero and there is just one free coordinate, log variance.
  let mut start = Vec::new();
  if fit.include_intercept {
    let m = logs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let exposure = m + logs.iter().map(|v| (v - m).exp()).sum::<f64>().ln();
    start.push((fit.failure_count as f64).ln() - exposure);
  }
  let x = vec![vec![1.; start.len()]; logs.len()];
  let boundary = fit.null_normalized_log_likelihood;
  let candidate = ig::optimize(
    dist,
    &x,
    logs,
    events,
    Baseline::Exponential,
    200,
    (&start, boundary),
    fit.include_intercept,
  )?;
  Ok(match candidate {
    Some(s) => (s.evaluation.log_likelihood, s.theta[start.len()].exp()),
    None => (boundary, 0.),
  })
}

fn spell_scores(
  dist: FrailtyDistribution,
  solution: &Solution,
  x: &[Vec<f64>],
  logs: &[f64],
  events: &[f64],
) -> Vec<Vec<f64>> {
  let log_variance = solution.theta[x[0].len()];
  x.iter()
    .zip(logs)
    .zip(events)
    .map(|((row, t), &event)| {
      let eta: f64 = row.iter().zip(&solution.theta).map(|(v, b)| v * b).sum();
      let (s, f) = ig::scores_dist(dist, eta + t, log_variance, event);
      row.iter().map(|v| v * s).chain([f]).collect()
    })
    .collect()
}

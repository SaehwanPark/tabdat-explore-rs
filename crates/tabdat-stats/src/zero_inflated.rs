//! Two-equation count models with a logit gate. The gate models a
//! structural zero for ZIP/ZINB2 and participation for hurdle counts.
mod design;
mod hurdle;
mod likelihood;
mod optimizer;
mod prediction;

use crate::{
  EstimationProblem, EstimationSample, MAX_NB2_COUNT, Nb2Cluster, PoissonEstimate, StatsError,
  matrix::{add_compensated, joint_score_sandwich},
  multiply, multiply_vector,
  poisson::inference,
  transpose,
};
use design::Design;
pub use hurdle::{HurdlePrediction, hurdle_predict_row};
pub use prediction::{ZeroInflatedPrediction, zero_inflated_predict_row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZeroInflatedLaw {
  Poisson,
  Nb2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZeroInflatedCovariance<'a> {
  ModelBased,
  Robust,
  Cluster(&'a str),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TwoPartCountResult {
  pub law: ZeroInflatedLaw,
  pub outcome: String,
  pub predictors: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub inflate_predictors: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub positive_predictors: Vec<String>,
  pub include_intercept: bool,
  pub observation_count: usize,
  pub sample: Option<EstimationSample>,
  pub robust: bool,
  pub cluster: Option<Nb2Cluster>,
  pub covariance_multiplier: f64,
  pub coefficients: Vec<PoissonEstimate>,
  pub covariance_parameter_names: Vec<String>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub alpha: Option<f64>,
  pub log_likelihood: f64,
  pub log_likelihood_null: Option<f64>,
  pub pseudo_r_squared: Option<f64>,
  pub observed_zeros: usize,
  pub expected_zeros: f64,
  pub pearson_chi2: f64,
  pub aic: f64,
  pub bic: f64,
  pub iterations: usize,
  pub converged_starts: usize,
  pub max_abs_scaled_score: f64,
  pub max_abs_scaled_newton_step: f64,
}

/// Keep the existing public name for zero-inflated fits.
pub use TwoPartCountResult as ZeroInflatedResult;
pub use ZeroInflatedCovariance as TwoPartCountCovariance;
pub use ZeroInflatedLaw as TwoPartCountLaw;

impl TwoPartCountResult {
  pub fn is_hurdle(&self) -> bool {
    !self.positive_predictors.is_empty()
  }

  pub fn gate_predictors(&self) -> &[String] {
    if self.is_hurdle() {
      &self.positive_predictors
    } else {
      &self.inflate_predictors
    }
  }
}

fn invalid(message: &str) -> StatsError {
  StatsError::InvalidEstimation(format!("two-part counts: {message}"))
}

fn failed(message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("two-part counts: {message}"))
}

fn sum(it: impl Iterator<Item = f64>) -> f64 {
  let (mut total, mut correction) = (0.0, 0.0);
  for v in it {
    add_compensated(&mut total, &mut correction, v);
  }
  total
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
  sum(a.iter().zip(b).map(|(x, y)| x * y))
}

fn cluster_metadata(
  problem: &EstimationProblem,
  mode: ZeroInflatedCovariance<'_>,
) -> Result<Option<Nb2Cluster>, StatsError> {
  let groups = problem
    .sample
    .as_ref()
    .and_then(|s| s.cluster_groups.as_ref());
  match (mode, groups) {
    (ZeroInflatedCovariance::Cluster(variable), Some(keys))
      if !variable.trim().is_empty() && keys.len() == problem.observation_count() =>
    {
      let group_count = keys.iter().collect::<BTreeSet<_>>().len();
      if group_count < 2 {
        return Err(invalid("requires at least two clusters"));
      }
      Ok(Some(Nb2Cluster {
        variable: variable.to_owned(),
        group_count,
      }))
    }
    (ZeroInflatedCovariance::Cluster(_), _) => Err(invalid(
      "requires a named cluster key aligned with every retained row",
    )),
    (_, Some(_)) => Err(invalid("cluster sample requires clustered inference")),
    (_, None) => Ok(None),
  }
}

fn names(problem: &EstimationProblem, split: usize, nb: bool, hurdle: bool) -> Vec<String> {
  let mut names = Vec::new();
  for (prefix, vars) in [
    ("count", &problem.predictor_names[..split]),
    (
      if hurdle { "positive" } else { "inflate" },
      &problem.predictor_names[split..],
    ),
  ] {
    if problem.include_intercept {
      names.push(format!("{prefix}:{}", problem.intercept_name));
    }
    names.extend(vars.iter().map(|v| format!("{prefix}:{v}")));
  }
  if nb {
    names.push("lnalpha".into());
  }
  names
}

/// The first count_predictors columns form the count equation, followed by
/// every inflation predictor. The intercept option applies to both blocks.
/// A repeated variable in different equations has distinct coefficients.
pub fn fit_zero_inflated(
  problem: &EstimationProblem,
  count_predictors: usize,
  law: ZeroInflatedLaw,
  mode: ZeroInflatedCovariance<'_>,
) -> Result<ZeroInflatedResult, StatsError> {
  fit_two_part(problem, count_predictors, law, mode, false)
}

/// Fit the positive-count logit and the zero-truncated count equation.
/// The predictors in the positive logit follow the count columns.
pub fn fit_hurdle(
  problem: &EstimationProblem,
  count_predictors: usize,
  law: TwoPartCountLaw,
  mode: TwoPartCountCovariance<'_>,
) -> Result<TwoPartCountResult, StatsError> {
  fit_two_part(problem, count_predictors, law, mode, true)
}

fn fit_two_part(
  problem: &EstimationProblem,
  count_predictors: usize,
  law: TwoPartCountLaw,
  mode: TwoPartCountCovariance<'_>,
  hurdle: bool,
) -> Result<TwoPartCountResult, StatsError> {
  let design = Design::new(problem, count_predictors, law, hurdle)?;
  let n = problem.observation_count();
  let cluster = cluster_metadata(problem, mode)?;
  let robust = mode == ZeroInflatedCovariance::Robust;
  let fit = design.maximize().ok_or_else(||
    failed("no reliable interior maximum with positive joint information; check separation, weak identification or dispersion at the boundary"))?;
  let p = fit.b.len();
  let (scaled, multiplier) = if robust || cluster.is_some() {
    let evaluation = design
      .evaluate(&fit.b, true)
      .ok_or_else(|| failed("cannot evaluate joint scores"))?;
    let g = cluster.as_ref().map_or(n, |s| s.group_count);
    let groups = problem
      .sample
      .as_ref()
      .and_then(|s| s.cluster_groups.as_deref());
    (
      joint_score_sandwich(&fit.bread, &evaluation.scores, groups),
      g as f64 / (g - 1) as f64,
    )
  } else {
    (fit.bread, 1.0)
  };
  let values = multiply_vector(&design.transform, &fit.b)?;
  let mut covariance = multiply(
    &multiply(&design.transform, &scaled)?,
    &transpose(&design.transform)?,
  )?;
  for i in 1..p {
    let (upper, rest) = covariance.split_at_mut(i);
    for (row, value) in upper.iter_mut().zip(&mut rest[0]) {
      *value = value.midpoint(row[i]);
      row[i] = *value;
    }
  }
  if covariance.iter().flatten().any(|v| !v.is_finite()) {
    return Err(failed("nonfinite joint covariance"));
  }
  let names = names(problem, count_predictors, design.nb, hurdle);
  let coefficients = names
    .iter()
    .enumerate()
    .map(|(j, name)| {
      inference(name.clone(), values[j], covariance[j][j])
        .map_err(|_| failed("nonfinite coefficient or invalid coefficient variance"))
    })
    .collect::<Result<Vec<_>, _>>()?;
  let alpha = design.nb.then(|| fit.b[design.end].exp());
  let (mut expected, mut err_zero, mut pearson, mut err_pearson) = (0.0, 0.0, 0.0, 0.0);
  for (row, &y) in design.rows.iter().zip(&problem.response) {
    let (xb, zg) = design.indexes(row, &fit.b);
    let (zero, mean, variance) = if hurdle {
      let p = HurdlePrediction::new(xb, zg, alpha)?;
      (p.zero_probability, p.mean, p.variance)
    } else {
      let p = ZeroInflatedPrediction::new(xb, zg, alpha)?;
      (p.zero_probability, p.mean, p.variance)
    };
    add_compensated(&mut expected, &mut err_zero, zero);
    add_compensated(
      &mut pearson,
      &mut err_pearson,
      ((y - mean) / variance.sqrt()).powi(2),
    );
  }
  if !pearson.is_finite() || !expected.is_finite() {
    return Err(failed("fit summaries overflowed"));
  }
  let null = design.null_likelihood().filter(|&ll| ll < 0.0);
  if null.is_some_and(|ll| ll - fit.ll > 1e-10 * (1.0 + ll.abs())) {
    return Err(failed("fit is worse than the two-intercept restriction"));
  }
  let gate = problem.predictor_names[count_predictors..].to_vec();
  let (inflate_predictors, positive_predictors) = if hurdle {
    (Vec::new(), gate)
  } else {
    (gate, Vec::new())
  };
  Ok(TwoPartCountResult {
    law,
    outcome: problem.outcome.clone(),
    predictors: problem.predictor_names[..count_predictors].to_vec(),
    inflate_predictors,
    positive_predictors,
    include_intercept: problem.include_intercept,
    observation_count: n,
    sample: problem.sample.clone(),
    robust,
    cluster,
    covariance_multiplier: multiplier,
    coefficients,
    covariance_parameter_names: names,
    covariance_matrix: covariance,
    alpha,
    log_likelihood: fit.ll,
    log_likelihood_null: null,
    pseudo_r_squared: null.map(|ll| 1.0 - fit.ll / ll),
    observed_zeros: design.y.iter().filter(|&&y| y == 0).count(),
    expected_zeros: expected,
    pearson_chi2: pearson,
    aic: 2.0 * (p as f64 - fit.ll),
    bic: (n as f64).ln() * p as f64 - 2.0 * fit.ll,
    iterations: fit.iterations,
    converged_starts: fit.converged_starts,
    max_abs_scaled_score: fit.score,
    max_abs_scaled_newton_step: fit.step,
  })
}

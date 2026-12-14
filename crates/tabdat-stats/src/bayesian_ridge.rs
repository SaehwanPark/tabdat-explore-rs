//! Gaussian empirical Bayes in the supplied predictor units.
//! Use one orthogonal decomposition for all precision updates. The
//! unpenalized intercept is a plug-in constant, outside the slope posterior.
use crate::{
  CoefficientEstimate, EstimationProblem, EstimationSample, StatsError,
  condition::orthogonalize,
  distributions::normal_quantile,
  panel_means::average,
  penalized::{dot, invalid, sum},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const MAX_STEPS: usize = 10_000;
const MAX_ITERATION_CELLS: usize = 100_000_000;
const PRIOR_TERM: f64 = 2e-6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PosteriorSlope {
  pub name: String,
  pub mean: f64,
  pub sd: f64,
  pub lower: f64,
  pub upper: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BayesianRidgeResult {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub include_intercept: bool,
  pub observation_count: usize,
  pub sample: Option<EstimationSample>,
  pub n_iter: usize,
  pub max_iterations: usize,
  pub tolerance: f64,
  pub converged: bool,
  pub last_slope_change: Option<f64>,
  /// Noise precision.
  pub alpha: f64,
  /// Common isotropic prior precision for slopes.
  pub lambda_: f64,
  pub effective_slope_parameters: f64,
  pub residual_sum_of_squares: f64,
  pub r_squared: Option<f64>,
  /// Point estimates in command order, with any intercept first.
  pub coefficients: Vec<CoefficientEstimate>,
  /// Conditional on the estimated precisions. Slopes only.
  pub posterior: Vec<PosteriorSlope>,
  pub posterior_covariance: Vec<Vec<f64>>,
}

/// Orthogonal design shared by fixed and empirical ridge penalties.
pub(crate) struct Spectrum {
  x_mean: Vec<f64>,
  y_mean: f64,
  axes: Vec<Vec<f64>>,
  squares: Vec<f64>,
  scores: Vec<f64>,
  unresolved_square: f64,
}

struct Step {
  slopes: Vec<f64>,
  intercept: f64,
  effective: f64,
  rss: f64,
  inverse: Vec<f64>,
}

fn failed(reason: &str) -> StatsError {
  StatsError::EstimationFailed(reason.into())
}

impl Spectrum {
  pub(crate) fn new(problem: &EstimationProblem, y_bar: f64) -> Result<Self, StatsError> {
    let x = &problem.design_matrix;
    let p = problem.predictor_names.len();
    let mut x_mean = vec![0.; p];
    let mut columns = Vec::with_capacity(p);
    let mut scale = 0_f64;
    for (j, m) in x_mean.iter_mut().enumerate() {
      if problem.include_intercept {
        *m = average(x.iter().map(|r| r[j]))?;
      }
      let col = x.iter().map(|r| r[j] - *m).collect::<Vec<_>>();
      scale = scale.max(col.iter().map(|v| v.abs()).fold(0., f64::max));
      columns.push(col);
    }
    // Scale all columns together. Separate normalization would change
    // the meaning of the common Gaussian prior.
    if scale == 0. {
      scale = 1.;
    }
    let floor = f64::EPSILON * x.len() as f64;
    for column in &mut columns {
      let varying = column.iter().any(|v| *v != 0.);
      for v in &mut *column {
        *v /= scale;
      }
      // A tiny input direction must not silently become an exact zero
      // during scaling or get skipped by the first Jacobi sweep.
      if varying && dot(column, column) <= floor * floor {
        return Err(failed(
          "predictor scale falls below the numerical resolution of the design",
        ));
      }
    }
    let axes = orthogonalize(&mut columns, 80)?;
    let y_mean = if problem.include_intercept { y_bar } else { 0. };
    let y = problem
      .response
      .iter()
      .map(|v| v - y_mean)
      .collect::<Vec<_>>();
    let mut squares = Vec::with_capacity(p);
    let mut scores = Vec::with_capacity(p);
    let mut unresolved_square = 0_f64;
    for col in columns {
      let norm = dot(&col, &col).sqrt();
      let eigen = (scale * norm).powi(2);
      let score = scale * dot(&col, &y);
      if !eigen.is_finite() || !score.is_finite() || eigen == 0. && norm != 0. {
        return Err(failed("unrepresentable design spectrum"));
      }
      if norm <= floor {
        unresolved_square = unresolved_square.max(eigen);
      }
      squares.push(eigen);
      scores.push(score);
    }
    Ok(Self {
      x_mean,
      y_mean,
      axes,
      squares,
      scores,
      unresolved_square,
    })
  }

  // After rotation, any unresolved near-null axes must have negligible
  // energy relative to the regularization used for the slope posterior.
  fn check_resolution(&self, penalty: f64) -> Result<(), StatsError> {
    if self.unresolved_square > f64::EPSILON * penalty {
      return Err(failed(
        "ridge penalty does not resolve a near-null design direction",
      ));
    }
    Ok(())
  }

  fn solve(&self, problem: &EstimationProblem, penalty: f64) -> Result<Step, StatsError> {
    let p = self.axes.len();
    let inverse = self
      .squares
      .iter()
      .map(|s| 1. / (s + penalty))
      .collect::<Vec<_>>();
    if !penalty.is_finite() || penalty <= 0. || inverse.iter().any(|v| !v.is_finite() || *v <= 0.) {
      return Err(failed("unrepresentable ridge precision"));
    }
    let effective = dot(&self.squares, &inverse);
    let slopes = (0..p)
      .map(|j| sum((0..p).map(|i| self.axes[i][j] * (self.scores[i] * inverse[i]))))
      .collect::<Vec<_>>();
    let intercept = self.y_mean - dot(&self.x_mean, &slopes);
    // Recompute the residuals in observation space to retain precision near
    // exact fits. Subtracting two large quadratic forms loses the noise scale.
    let rss = sum(
      problem
        .design_matrix
        .iter()
        .zip(&problem.response)
        .map(|(row, y)| {
          let fitted = sum(
            row
              .iter()
              .zip(&self.x_mean)
              .zip(&slopes)
              .map(|((x, m), b)| (x - m) * b),
          );
          ((y - self.y_mean) - fitted).powi(2)
        }),
    );
    if !rss.is_finite() || !intercept.is_finite() || !effective.is_finite() {
      return Err(failed("ridge fit overflowed"));
    }
    Ok(Step {
      slopes,
      intercept,
      effective,
      rss,
      inverse,
    })
  }

  /// Solve a fixed penalty on the unscaled RSS, without a prior update.
  pub(crate) fn ridge_slopes(
    &self,
    problem: &EstimationProblem,
    penalty: f64,
  ) -> Result<Vec<f64>, StatsError> {
    self.check_resolution(penalty)?;
    let step = self.solve(problem, penalty)?;
    Ok(step.slopes)
  }

  fn covariance(&self, inverse: &[f64], alpha: f64) -> Result<Vec<Vec<f64>>, StatsError> {
    let p = self.axes.len();
    let mut cov = vec![vec![0.; p]; p];
    for j in 0..p {
      for k in 0..=j {
        let v = sum(
          self
            .axes
            .iter()
            .zip(inverse)
            .map(|(axis, d)| axis[j] * axis[k] * (d / alpha)),
        );
        if !v.is_finite() || (j == k && v <= 0.) {
          return Err(failed("invalid posterior covariance"));
        }
        cov[j][k] = v;
        cov[k][j] = v;
      }
    }
    Ok(cov)
  }
}

/// MacKay fixed-point updates with both shape/rate adjustments equal to
/// 1e-6. Stop on the L1 slope change. Always recompute the reported mean
/// and covariance with the final precision pair, including at the step cap.
pub fn fit_bayesian_ridge(
  problem: &EstimationProblem,
  max_iterations: usize,
  tolerance: f64,
) -> Result<BayesianRidgeResult, StatsError> {
  problem.validate()?;
  let n = problem.observation_count();
  let names = &problem.predictor_names;
  let p = names.len();
  if !(2..=100_000).contains(&n) || !(1..=64).contains(&p) || n * p * p > 20_000_000 {
    return Err(invalid(
      "requires 2..100000 rows, 1..64 predictors and N*P²<=20000000",
    ));
  }
  if problem.weights.is_some()
    || problem
      .sample
      .as_ref()
      .is_some_and(|s| s.weights.is_some() || s.cluster_groups.is_some())
  {
    return Err(invalid("weights and cluster keys are unsupported"));
  }
  if !(1..=MAX_STEPS).contains(&max_iterations) || !tolerance.is_finite() || tolerance <= 0. {
    return Err(invalid(
      "n_iter must be in 1..10000 and tol must be finite and positive",
    ));
  }
  if names.iter().collect::<BTreeSet<_>>().len() != p
    || names.contains(&problem.outcome)
    || problem.include_intercept && names.contains(&problem.intercept_name)
  {
    return Err(invalid(
      "requires distinct predictor names separate from the outcome and intercept",
    ));
  }
  let y_bar = average(problem.response.iter().copied())?;
  let tss = sum(problem.response.iter().map(|v| (v - y_bar).powi(2)));
  if !tss.is_finite() {
    return Err(failed("response variation overflowed"));
  }
  let design = Spectrum::new(problem, y_bar)?;
  let mut alpha = 1. / (tss / n as f64 + f64::EPSILON);
  let mut lambda = 1.;
  let mut previous: Option<Vec<f64>> = None;
  let mut change = None;
  let mut converged = false;
  let mut steps = 0;
  for i in 1..=max_iterations {
    if (i + 1).saturating_mul(n * p + p * p) > MAX_ITERATION_CELLS {
      return Err(failed("iteration work exceeds 100000000 cells"));
    }
    // With a zero centered response the first noise precision is 1/eps.
    // All slope scores are exactly zero, regardless of rank or penalty.
    // Check every substantive update and always check the final covariance.
    if i > 1 || tss != 0. || (!problem.include_intercept && y_bar != 0.) {
      design.check_resolution(lambda / alpha)?;
    }
    let step = design.solve(problem, lambda / alpha)?;
    lambda = (step.effective + PRIOR_TERM) / (dot(&step.slopes, &step.slopes) + PRIOR_TERM);
    alpha = (n as f64 - step.effective + PRIOR_TERM) / (step.rss + PRIOR_TERM);
    if !lambda.is_finite() || !alpha.is_finite() || lambda <= 0. || alpha <= 0. {
      return Err(failed("invalid evidence precision update"));
    }
    steps = i;
    if let Some(old) = previous {
      let delta = sum(step.slopes.iter().zip(old).map(|(a, b)| (a - b).abs()));
      if !delta.is_finite() {
        return Err(failed("slope change overflowed"));
      }
      change = Some(delta);
      if delta < tolerance {
        converged = true;
        break;
      }
    }
    previous = Some(step.slopes);
  }
  design.check_resolution(lambda / alpha)?;
  let fit = design.solve(problem, lambda / alpha)?;
  let posterior_covariance = design.covariance(&fit.inverse, alpha)?;
  let mut coefficients = Vec::with_capacity(problem.parameter_count());
  if problem.include_intercept {
    coefficients.push(CoefficientEstimate::new(
      &problem.intercept_name,
      fit.intercept,
      None,
      None,
    ));
  }
  let z = normal_quantile(0.975);
  let mut posterior = Vec::with_capacity(p);
  for (j, (name, &b)) in names.iter().zip(&fit.slopes).enumerate() {
    let sd = posterior_covariance[j][j].sqrt();
    let (lower, upper) = (b - z * sd, b + z * sd);
    if !lower.is_finite() || !upper.is_finite() {
      return Err(failed("posterior interval overflowed"));
    }
    coefficients.push(CoefficientEstimate::new(name, b, None, None));
    posterior.push(PosteriorSlope {
      name: name.clone(),
      mean: b,
      sd,
      lower,
      upper,
    });
  }
  let r2 = if tss == 0. {
    f64::from(fit.rss == 0.)
  } else {
    1. - fit.rss / tss
  };
  Ok(BayesianRidgeResult {
    outcome: problem.outcome.clone(),
    predictors: names.clone(),
    include_intercept: problem.include_intercept,
    observation_count: n,
    sample: problem.sample.clone(),
    n_iter: steps,
    max_iterations,
    tolerance,
    converged,
    last_slope_change: change,
    alpha,
    lambda_: lambda,
    effective_slope_parameters: fit.effective,
    residual_sum_of_squares: fit.rss,
    r_squared: r2.is_finite().then_some(r2),
    coefficients,
    posterior,
    posterior_covariance,
  })
}

//! Shuffled, balanced K-fold tuning on the complete estimation sample.
//! Candidate order, folds, scales, and the unweighted mean of validation
//! MSEs follow the original application. Failed fits abort the search.
use crate::{
  EstimationProblem, RegularizedEstimator, RegularizedResult, StatsError, fit_regularized,
  pcg_permutation::cv_permutation,
  penalized::{dot, invalid, sum},
  regularized::{RegularizedPath, validate_problem},
};
use serde::{Deserialize, Serialize};

const ALPHAS: [f64; 8] = [0.0001, 0.001, 0.01, 0.1, 1., 10., 100., 1000.];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CvEstimator {
  Cvlasso,
  Cvridge,
  Cvelasticnet,
}

impl CvEstimator {
  pub fn name(self) -> &'static str {
    match self {
      Self::Cvlasso => "cvlasso",
      Self::Cvridge => "cvridge",
      Self::Cvelasticnet => "cvelasticnet",
    }
  }
  fn fixed(self) -> RegularizedEstimator {
    match self {
      Self::Cvlasso => RegularizedEstimator::Lasso,
      Self::Cvridge => RegularizedEstimator::Ridge,
      Self::Cvelasticnet => RegularizedEstimator::Elasticnet,
    }
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CvCandidate {
  pub alpha: f64,
  pub l1_ratio: Option<f64>,
  pub fold_mse: Vec<f64>,
  pub mean_mse: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegularizedCvResult {
  pub estimator: CvEstimator,
  pub cv: usize,
  pub seed: u64,
  pub fold_sizes: Vec<usize>,
  pub grid: Vec<CvCandidate>,
  /// First minimizing row, indexed from zero in grid order.
  pub selected_index: usize,
  /// Refit on the same complete sample used for splitting.
  pub fit: RegularizedResult,
}

fn grid(estimator: CvEstimator, ratios: &[f64]) -> Result<Vec<CvCandidate>, StatsError> {
  if estimator == CvEstimator::Cvelasticnet {
    if !(1..=16).contains(&ratios.len()) || ratios.iter().any(|r| !(0.0..=1.).contains(r)) {
      return Err(invalid("requires 1..16 l1_ratio values in [0,1]"));
    }
  } else if !ratios.is_empty() {
    return Err(invalid("l1_ratio is only available with cvelasticnet"));
  }
  let mut grid = Vec::new();
  for i in 0..ratios.len().max(1) {
    for alpha in ALPHAS {
      grid.push(CvCandidate {
        alpha,
        l1_ratio: ratios.get(i).copied(),
        fold_mse: Vec::new(),
        mean_mse: 0.,
      });
    }
  }
  Ok(grid)
}

pub fn fit_regularized_cv(
  problem: &EstimationProblem,
  estimator: CvEstimator,
  cv: usize,
  ratios: &[f64],
) -> Result<RegularizedCvResult, StatsError> {
  validate_problem(problem)?;
  let n = problem.observation_count();
  let p = problem.predictor_names.len();
  if !(2..=20).contains(&cv) || cv > n {
    return Err(invalid(
      "requires 2..20 folds and at least one complete row per fold",
    ));
  }
  let mut grid = grid(estimator, ratios)?;
  // validate_problem already bounds N*P^2 and P. Bound aggregate training
  // moments, validation products, and coordinate iterations separately.
  if n * p * p * (cv - 1) > 120_000_000 || n * p * grid.len() > 150_000_000 {
    return Err(invalid("cross-validation work limit exceeded"));
  }
  let fixed = estimator.fixed();
  let order = cv_permutation(n);
  let fold_sizes = (0..cv)
    .map(|i| n / cv + usize::from(i < n % cv))
    .collect::<Vec<_>>();
  let mut start = 0;
  let mut work = 100_000_000;
  for (fold, &size) in fold_sizes.iter().enumerate() {
    let end = start + size;
    let validation = &order[start..end];
    let train = order[..start].iter().chain(&order[end..]).copied();
    let training = EstimationProblem::new(
      &problem.outcome,
      problem.predictor_names.clone(),
      train.clone().map(|i| problem.response[i]).collect(),
      train.map(|i| problem.design_matrix[i].clone()).collect(),
    )?
    .with_intercept(problem.include_intercept)
    .with_intercept_name(&problem.intercept_name);
    let mut path = RegularizedPath::new(&training)?;
    for item in &mut grid {
      let point = path
        .solve(fixed, item.alpha, item.l1_ratio, &mut work)
        .map_err(|err| {
          StatsError::EstimationFailed(format!(
            "fold {}, alpha {}, l1_ratio {:?} failed: {err}",
            fold + 1,
            item.alpha,
            item.l1_ratio
          ))
        })?;
      let mse = sum(validation.iter().map(|&i| {
        let prediction =
          point.intercept.unwrap_or(0.) + dot(&problem.design_matrix[i], &point.slopes);
        (problem.response[i] - prediction).powi(2)
      }))
        / size as f64;
      if !mse.is_finite() {
        return Err(invalid("nonfinite validation MSE"));
      }
      item.fold_mse.push(mse);
    }
    start = end;
  }
  let mut best = f64::INFINITY;
  let mut selected_index = 0;
  for (i, item) in grid.iter_mut().enumerate() {
    item.mean_mse = sum(item.fold_mse.iter().copied()) / cv as f64;
    if !item.mean_mse.is_finite() {
      return Err(invalid("nonfinite mean validation MSE"));
    }
    if item.mean_mse < best {
      selected_index = i;
      best = item.mean_mse;
    }
  }
  let choice = &grid[selected_index];
  let fit = fit_regularized(problem, fixed, choice.alpha, choice.l1_ratio, false)?;
  Ok(RegularizedCvResult {
    estimator,
    cv,
    seed: 42,
    fold_sizes,
    grid,
    selected_index,
    fit,
  })
}

//! Shared guarded Newton solve for smooth likelihoods.
//! Model-specific likelihoods enforce their own support (positive final scale in
//! Gaussian/Weibull families, unrestricted Cox coefficients/Gompertz gamma).
//! Nonconcave fits may damp intermediate steps. Returned inference always uses
//! the undamped observed information.
use crate::StatsError;
use crate::matrix::choice_information_inverse;

pub(crate) struct Evaluation {
  pub log_likelihood: f64,
  pub score: Vec<f64>,
  pub information: Vec<Vec<f64>>,
}
pub(crate) struct Solution {
  pub theta: Vec<f64>,
  pub evaluation: Evaluation,
  pub inverse: Vec<Vec<f64>>,
  pub iterations: usize,
  pub score_bound: f64,
  pub step_bound: f64,
}
pub(crate) fn maximize(
  theta: Vec<f64>,
  n: usize,
  max_iterations: usize,
  family: &str,
  evaluate: impl Fn(&[f64]) -> Result<Evaluation, StatsError>,
) -> Result<Solution, StatsError> {
  maximize_with_curvature(theta, n, max_iterations, family, false, evaluate)
}

pub(crate) fn maximize_nonconcave(
  theta: Vec<f64>,
  n: usize,
  max_iterations: usize,
  family: &str,
  evaluate: impl Fn(&[f64]) -> Result<Evaluation, StatsError>,
) -> Result<Solution, StatsError> {
  maximize_with_curvature(theta, n, max_iterations, family, true, evaluate)
}

fn maximize_with_curvature(
  mut theta: Vec<f64>,
  n: usize,
  max_iterations: usize,
  family: &str,
  allow_damping: bool,
  evaluate: impl Fn(&[f64]) -> Result<Evaluation, StatsError>,
) -> Result<Solution, StatsError> {
  let failed = |message: &str| StatsError::EstimationFailed(format!("{family}: {message}"));
  let n = n as f64;
  // The line search already computed the full gradient and information.
  // Reuse the accepted evaluation, which can include a large risk-set sum.
  let mut e = evaluate(&theta)?;
  for iteration in 1..=max_iterations {
    let average: Vec<Vec<f64>> = e
      .information
      .iter()
      .map(|row| row.iter().map(|v| v / n).collect())
      .collect();
    let (inverse, damped) = match choice_information_inverse(&average) {
      Ok(inverse) => (inverse, false),
      Err(_) if allow_damping => (
        damped_inverse(average)
          .ok_or_else(|| failed("unable to find a positive-curvature step"))?,
        true,
      ),
      Err(_) => {
        return Err(failed(
          "singular or numerically degenerate joint information",
        ));
      }
    };
    let score: Vec<f64> = e.score.iter().map(|v| v / n).collect();
    let step: Vec<f64> = inverse
      .iter()
      .map(|row| row.iter().zip(&score).map(|(a, b)| a * b).sum())
      .collect();
    let score_bound = score.iter().map(|v| v.abs()).fold(0.0, f64::max);
    let step_bound = step
      .iter()
      .zip(&theta)
      .map(|(d, t)| d.abs() / (1.0 + t.abs()))
      .fold(0.0, f64::max);
    if !damped && score_bound <= 1e-10 && step_bound <= 1e-10 {
      return Ok(Solution {
        theta,
        evaluation: e,
        inverse: inverse
          .iter()
          .map(|row| row.iter().map(|v| v / n).collect())
          .collect(),
        iterations: iteration,
        score_bound,
        step_bound,
      });
    }
    let mut alpha = 1.0;
    let mut accepted = None;
    for _ in 0..60 {
      let candidate: Vec<f64> = theta
        .iter()
        .zip(&step)
        .map(|(t, d)| t + alpha * d)
        .collect();
      if let Ok(next) = evaluate(&candidate)
        && next.log_likelihood
          >= e.log_likelihood - 32.0 * f64::EPSILON * (1.0 + e.log_likelihood.abs())
      {
        accepted = Some((candidate, next));
        break;
      }
      alpha *= 0.5;
    }
    (theta, e) = accepted.ok_or_else(|| failed("Newton line search failed"))?;
  }
  Err(failed(
    "iteration limit reached without score/step convergence; no finite regular fit established",
  ))
}

fn damped_inverse(mut information: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
  let scale = information
    .iter()
    .enumerate()
    .map(|(i, row)| row[i].abs())
    .fold(1.0_f64, f64::max);
  let mut previous = 0.0;
  for exponent in -8..=4 {
    let ridge = scale * 10.0_f64.powi(exponent);
    for (i, row) in information.iter_mut().enumerate() {
      row[i] += ridge - previous;
    }
    if let Ok(inverse) = choice_information_inverse(&information) {
      return Some(inverse);
    }
    previous = ridge;
  }
  None
}

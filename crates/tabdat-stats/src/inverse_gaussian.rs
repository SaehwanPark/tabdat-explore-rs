//! Independent mean-one frailty mixing (inverse-Gaussian and gamma) for duration models.
use crate::{
  StatsError,
  gaussian_mle::{Evaluation, Solution},
  matrix::add_compensated,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrailtyDistribution {
  InverseGaussian,
  Gamma,
}

impl FrailtyDistribution {
  fn label(self) -> &'static str {
    match self {
      Self::InverseGaussian => "inverse-Gaussian frailty",
      Self::Gamma => "gamma frailty",
    }
  }
}

fn failed(dist: FrailtyDistribution, message: &str) -> StatsError {
  StatsError::EstimationFailed(format!("{}: {message}", dist.label()))
}

/// Mean-one inverse-Gaussian frailty with one independent draw per spell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InverseGaussianFrailty {
  pub variance: f64,
  pub log_variance: f64,
  pub standard_error: f64,
  pub log_standard_error: f64,
  pub confidence_lower: Option<f64>,
  pub confidence_upper: Option<f64>,
  /// The nuisance variance in the same-sample predictor-only null restriction.
  pub null_variance: f64,
}

impl InverseGaussianFrailty {
  pub(super) fn report_for(
    dist: FrailtyDistribution,
    log_variance: f64,
    log_variance_cov: f64,
    null_variance: f64,
  ) -> Result<Self, StatsError> {
    let estimate =
      crate::estimates::normal_inference("lnfrailty".into(), log_variance, log_variance_cov)
        .ok_or_else(|| failed(dist, "invalid log-variance uncertainty"))?;
    let variance = log_variance.exp();
    let standard_error = variance * estimate.standard_error;
    if !standard_error.is_finite() || !variance.is_finite() || variance <= 0.0 {
      return Err(failed(
        dist,
        "unrepresentable frailty variance or standard error",
      ));
    }
    let interval = estimate
      .confidence_lower
      .zip(estimate.confidence_upper)
      .map(|(lo, hi)| (lo.exp(), hi.exp()))
      .filter(|(lo, hi)| *lo > 0.0 && hi.is_finite());
    Ok(Self {
      variance,
      log_variance,
      standard_error,
      log_standard_error: estimate.standard_error,
      confidence_lower: interval.map(|(lo, _)| lo),
      confidence_upper: interval.map(|(_, hi)| hi),
      null_variance,
    })
  }
}

/// Exponential fixes the Weibull shape at one, removing the entire shape
/// coordinate from the score, observed information and prediction index.
#[derive(Clone, Copy)]
pub(super) enum Baseline {
  Exponential,
  Weibull { log_scale: f64 },
}

const LN_2: f64 = std::f64::consts::LN_2;

pub(super) struct MarginalHazard {
  pub log_cumulative: f64,
  pub log_hazard_adjustment: f64,
}

impl MarginalHazard {
  fn new(dist: FrailtyDistribution, log_h: f64, log_variance: f64) -> Self {
    match dist {
      FrailtyDistribution::InverseGaussian => {
        let log_twice_product = (log_h + log_variance) + LN_2;
        let log_s = 0.5 * (log_twice_product.max(0.0) + (-log_twice_product.abs()).exp().ln_1p());
        // s = sqrt(1 + 2*variance*H). Rationalizing (s - 1)/variance
        // keeps the marginal cumulative hazard accurate as variance goes to zero.
        Self {
          log_cumulative: (log_h - log_s) + (LN_2 - (-log_s).exp().ln_1p()),
          log_hazard_adjustment: -log_s,
        }
      }
      FrailtyDistribution::Gamma => {
        let z = log_h + log_variance;
        let log_1_plus_u = z.max(0.0) + (-z.abs()).exp().ln_1p();
        let log_cumulative = if z < -9.21 {
          let u = z.exp();
          log_h + (u * (-0.5 + u * (1.0 / 3.0 + u * (-0.25 + 0.2 * u)))).ln_1p()
        } else {
          log_1_plus_u.ln() - log_variance
        };
        Self {
          log_cumulative,
          log_hazard_adjustment: -log_1_plus_u,
        }
      }
    }
  }

  pub(super) fn for_prediction_dist(
    dist: FrailtyDistribution,
    log_h: f64,
    log_variance: f64,
  ) -> Result<Self, StatsError> {
    if !log_variance.is_finite() || !log_variance.exp().is_finite() || log_variance.exp() <= 0.0 {
      return Err(failed(dist, "invalid retained frailty variance"));
    }
    let hazard = Self::new(dist, log_h, log_variance);
    if !hazard.log_cumulative.is_finite() || !hazard.log_hazard_adjustment.is_finite() {
      return Err(failed(dist, "unrepresentable marginal frailty log hazard"));
    }
    Ok(hazard)
  }
}

struct RowDerivatives {
  cumulative_hazard: f64,
  log_adjustment: f64,
  log_h_score: f64,
  variance_score: f64,
  log_h_information: f64,
  cross_information: f64,
  variance_information: f64,
}

fn row_derivatives(
  dist: FrailtyDistribution,
  log_h: f64,
  log_variance: f64,
  event: f64,
) -> RowDerivatives {
  let marginal = MarginalHazard::new(dist, log_h, log_variance);
  match dist {
    FrailtyDistribution::InverseGaussian => {
      let log_s = -marginal.log_hazard_adjustment;
      // c is the derivative of marginal H with respect to conditional log(H).
      // r = 1 - 1/s^2 gives the derivative of log(s) with respect to either log input.
      let c = (log_h - log_s).exp();
      let r = -(-2.0 * log_s).exp_m1();
      let survival_difference = c * (0.5 * log_s).tanh();
      let event_curvature = 0.5 * event * r * (-2.0 * log_s).exp();
      let half_rc = 0.5 * r * c;
      RowDerivatives {
        cumulative_hazard: marginal.log_cumulative.exp(),
        log_adjustment: -log_s,
        log_h_score: event * (1.0 - 0.5 * r) - c,
        variance_score: survival_difference - 0.5 * event * r,
        log_h_information: event_curvature + c * (1.0 - 0.5 * r),
        cross_information: event_curvature - half_rc,
        variance_information: event_curvature + survival_difference - half_rc,
      }
    }
    FrailtyDistribution::Gamma => {
      let log_1_plus_u = -marginal.log_hazard_adjustment;
      let z = log_h + log_variance;
      let (q, p) = if z >= 0.0 {
        let e = (-z).exp();
        let q = 1.0 / (1.0 + e);
        (q, q * e)
      } else {
        let e = z.exp();
        let p = 1.0 / (1.0 + e);
        (e * p, p)
      };
      let hp = (log_h - log_1_plus_u).exp();
      let (term1, diff) = if z < -9.21 {
        let u = z.exp();
        let hu = (log_h + z).exp();
        let t1 = hu * (0.5 + u * (-2.0 / 3.0 + u * (0.75 - 0.8 * u)));
        let df = hu * (-0.5 + u * (4.0 / 3.0 + u * (-2.25 + 3.2 * u)));
        (t1, df)
      } else {
        let t1 = (log_1_plus_u - q) * (-log_variance).exp();
        (t1, t1 - hp * q)
      };
      RowDerivatives {
        cumulative_hazard: marginal.log_cumulative.exp(),
        log_adjustment: -log_1_plus_u,
        log_h_score: event * p - hp,
        variance_score: term1 - event * q,
        log_h_information: event * q * p + hp * p,
        cross_information: (event * p - hp) * q,
        variance_information: diff + event * q * p,
      }
    }
  }
}

pub(super) fn scores_dist(
  dist: FrailtyDistribution,
  log_h: f64,
  log_variance: f64,
  event: f64,
) -> (f64, f64) {
  let d = row_derivatives(dist, log_h, log_variance, event);
  (d.log_h_score, d.variance_score)
}

#[allow(clippy::needless_range_loop)]
fn evaluate(
  dist: FrailtyDistribution,
  x: &[Vec<f64>],
  log_time: &[f64],
  events: &[f64],
  baseline: Baseline,
  params: &[f64],
) -> Result<Evaluation, StatsError> {
  let p = params.len();
  let k = x[0].len();
  let last = p - 1;
  let (gamma, log_scale) = match baseline {
    Baseline::Exponential => (1., 1.),
    Baseline::Weibull { log_scale } => (params[k], log_scale),
  };
  let log_variance = params[last];
  if gamma <= 0.0
    || params.iter().any(|v| !v.is_finite())
    || !log_variance.exp().is_finite()
    || log_variance.exp() == 0.0
  {
    return Err(failed(
      dist,
      "shape and frailty variance must be finite and positive",
    ));
  }
  let log_shape = gamma.ln() - log_scale.ln();
  let mut likelihood = 0.0;
  let mut likelihood_error = 0.0;
  let mut score = vec![0.0; p];
  let mut score_error = vec![0.0; p];
  let mut information = vec![vec![0.0; p]; p];
  let mut information_error = vec![vec![0.0; p]; p];
  for ((row, &time), &event) in x.iter().zip(log_time).zip(events) {
    let l = time / log_scale;
    let shape_term = matches!(baseline, Baseline::Weibull { .. }).then_some(&l);
    let eta: f64 = row.iter().zip(params).map(|(v, b)| v * b).sum();
    let log_h = eta + gamma * l;
    let d = row_derivatives(dist, log_h, log_variance, event);
    let contribution = event * (log_shape + log_h + d.log_adjustment) - d.cumulative_hazard;
    add_compensated(&mut likelihood, &mut likelihood_error, contribution);
    for (i, &z_i) in row.iter().chain(shape_term).enumerate() {
      add_compensated(&mut score[i], &mut score_error[i], z_i * d.log_h_score);
      for (j, &z_j) in row.iter().chain(shape_term).take(i + 1).enumerate() {
        add_compensated(
          &mut information[i][j],
          &mut information_error[i][j],
          z_i * z_j * d.log_h_information,
        );
      }
      add_compensated(
        &mut information[last][i],
        &mut information_error[last][i],
        z_i * d.cross_information,
      );
    }
    if shape_term.is_some() {
      add_compensated(&mut score[k], &mut score_error[k], event / gamma);
      add_compensated(
        &mut information[k][k],
        &mut information_error[k][k],
        event / gamma / gamma,
      );
    }
    add_compensated(&mut score[last], &mut score_error[last], d.variance_score);
    add_compensated(
      &mut information[last][last],
      &mut information_error[last][last],
      d.variance_information,
    );
  }
  for i in 0..p {
    for j in 0..i {
      information[j][i] = information[i][j];
    }
  }
  if !likelihood.is_finite()
    || score.iter().any(|v| !v.is_finite())
    || information.iter().flatten().any(|v| !v.is_finite())
  {
    return Err(failed(
      dist,
      "unrepresentable frailty likelihood, score or information",
    ));
  }
  Ok(Evaluation {
    log_likelihood: likelihood,
    score,
    information,
  })
}

#[allow(clippy::too_many_arguments)]
pub(super) fn optimize(
  dist: FrailtyDistribution,
  x: &[Vec<f64>],
  log_time: &[f64],
  events: &[f64],
  baseline: Baseline,
  max_iterations: usize,
  ordinary: (&[f64], f64),
  intercept: bool,
) -> Result<Option<Solution>, StatsError> {
  let event_rate = events.iter().sum::<f64>() / x.len() as f64;
  let (theta, ordinary_likelihood) = ordinary;
  let minimum_improvement = 64.0 * f64::EPSILON * (1.0 + ordinary_likelihood.abs());
  let mut best: Option<Solution> = None;
  let starts = match baseline {
    Baseline::Exponential => [0.25, 1., 8.],
    Baseline::Weibull { .. } => [1.0_f64, 8., 32.],
  };
  for variance in starts {
    let mut start = theta.to_vec();
    if intercept {
      // H = H_marginal + variance*H_marginal^2/2 at a representative spell.
      start[0] += (0.5 * variance * event_rate).ln_1p() / x[0][0];
    }
    start.push(variance.ln());
    if let Ok(candidate) = crate::gaussian_mle::maximize_nonconcave(
      start,
      x.len(),
      max_iterations,
      dist.label(),
      |params| evaluate(dist, x, log_time, events, baseline, params),
    ) && candidate.evaluation.log_likelihood > ordinary_likelihood + minimum_improvement
      && best
        .as_ref()
        .is_none_or(|old| candidate.evaluation.log_likelihood > old.evaluation.log_likelihood)
    {
      best = Some(candidate);
    }
  }
  if best.is_none() {
    let k = x[0].len();
    let boundary_score: f64 = x
      .iter()
      .zip(log_time)
      .zip(events)
      .map(|((row, &time), &event)| {
        let eta: f64 = row.iter().zip(theta).map(|(v, b)| v * b).sum();
        let log_baseline = match baseline {
          Baseline::Exponential => time,
          Baseline::Weibull { log_scale } => theta[k] * (time / log_scale),
        };
        let h = (eta + log_baseline).exp();
        h * (0.5 * h - event)
      })
      .sum();
    // Without an interior candidate, use the boundary only when the profile's
    // one-sided score at the ordinary fit is consistent with zero variance.
    if !boundary_score.is_finite() || boundary_score > 0.0 {
      return Err(failed(
        dist,
        "frailty solver did not establish an interior maximum",
      ));
    }
  }
  Ok(best)
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{EstimationProblem, fit_weibull, fit_weibull_inverse_gaussian};

  #[test]
  fn score_and_observed_information_are_derivatives_of_the_marginal_likelihood() {
    let x = vec![vec![0.7, -0.15], vec![1.2, 0.3], vec![1.5, 0.8]];
    let log_time = [-1.4, 0.8, 2.2];
    let events = [0.0, 1.0, 1.0];
    for dist in [
      FrailtyDistribution::InverseGaussian,
      FrailtyDistribution::Gamma,
    ] {
      for log_variance in [-20.0, -0.6, 1.7, 5.6] {
        for (baseline, params) in [
          (
            Baseline::Weibull { log_scale: 1.3 },
            vec![0.2, -0.4, 1.6, log_variance],
          ),
          (Baseline::Exponential, vec![0.2, -0.4, log_variance]),
        ] {
          let e = evaluate(dist, &x, &log_time, &events, baseline, &params).unwrap();
          let delta = 1e-5;
          for j in 0..params.len() {
            let mut above = params.clone();
            let mut below = params.clone();
            above[j] += delta;
            below[j] -= delta;
            let plus = evaluate(dist, &x, &log_time, &events, baseline, &above).unwrap();
            let minus = evaluate(dist, &x, &log_time, &events, baseline, &below).unwrap();
            let slope = (plus.log_likelihood - minus.log_likelihood) / (2.0 * delta);
            assert!((slope - e.score[j]).abs() < 1e-8, "score coordinate {j}");
            for i in 0..params.len() {
              let curvature = (minus.score[i] - plus.score[i]) / (2.0 * delta);
              assert!(
                (curvature - e.information[i][j]).abs() < 1e-8,
                "observed information coordinate ({i}, {j})",
              );
            }
          }
        }
      }
    }
  }

  #[test]
  fn marginal_hazards_support_small_variance_and_large_conditional_hazards() {
    for dist in [
      FrailtyDistribution::InverseGaussian,
      FrailtyDistribution::Gamma,
    ] {
      for log_h in [-700.0, -1.4, 8.0, 40.0] {
        let result = MarginalHazard::for_prediction_dist(dist, log_h, -700.0).unwrap();
        assert!((result.log_cumulative - log_h).abs() < 1e-13);
        assert!(result.log_hazard_adjustment.abs() < 1e-13);
      }
    }
    let result =
      MarginalHazard::for_prediction_dist(FrailtyDistribution::InverseGaussian, 1000.0, 4.0)
        .unwrap();
    assert!(result.log_cumulative.exp().is_finite());
    assert!((result.log_cumulative - (0.5 * (1000.0 - 4.0 + LN_2))).abs() < 1e-12);
    assert_eq!((-result.log_cumulative.exp()).exp(), 0.0);
    let gamma_result =
      MarginalHazard::for_prediction_dist(FrailtyDistribution::Gamma, 1000.0, 4.0).unwrap();
    assert!(gamma_result.log_cumulative.exp().is_finite());
    assert!(
      ((-gamma_result.log_cumulative.exp()).exp() - (-1004.0 * (-4.0_f64).exp()).exp()).abs()
        < 1e-18
    );
  }

  #[test]
  fn zero_variance_boundary_does_not_produce_joint_wald_inference() {
    let mut time = Vec::new();
    let mut design = Vec::new();
    for i in 0..200 {
      let q = (f64::from(i) + 0.5) / 200.0;
      let cumulative_hazard = -(-q).ln_1p();
      let spell = (1000.0 * cumulative_hazard).ln_1p().ln_1p();
      for group in [0.0, 1.0] {
        time.push(spell);
        design.push(vec![group]);
      }
    }
    let event = vec![1.0; time.len()];
    let problem = EstimationProblem::new("spell", vec!["group".into()], time, design).unwrap();
    let ordinary = fit_weibull(&problem, "died", &event, &Default::default()).unwrap();
    assert!(ordinary.inverse_gaussian_frailty.is_none());
    let error = fit_weibull_inverse_gaussian(&problem, "died", &event, &Default::default())
      .unwrap_err()
      .to_string();
    assert!(error.contains("zero-variance boundary"), "{error}");
  }
}

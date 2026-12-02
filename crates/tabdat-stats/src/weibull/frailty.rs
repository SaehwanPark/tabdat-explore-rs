use super::{Evaluation, Solution, StatsError, add_compensated, failed};

const LN_2: f64 = std::f64::consts::LN_2;

pub(super) struct MarginalHazard {
  pub log_cumulative: f64,
  pub log_hazard_adjustment: f64,
}

impl MarginalHazard {
  fn new(log_h: f64, log_variance: f64) -> Self {
    let log_twice_product = (log_h + log_variance) + LN_2;
    let log_s = 0.5 * (log_twice_product.max(0.0) + (-log_twice_product.abs()).exp().ln_1p());
    // s = sqrt(1 + 2*variance*H). Rationalizing (s - 1)/variance
    // keeps the marginal cumulative hazard accurate as variance goes to zero.
    Self {
      log_cumulative: (log_h - log_s) + (LN_2 - (-log_s).exp().ln_1p()),
      log_hazard_adjustment: -log_s,
    }
  }

  pub(super) fn for_prediction(log_h: f64, log_variance: f64) -> Result<Self, StatsError> {
    if !log_variance.is_finite() || !log_variance.exp().is_finite() || log_variance.exp() <= 0.0 {
      return Err(failed("invalid retained inverse-Gaussian frailty variance"));
    }
    let hazard = Self::new(log_h, log_variance);
    if !hazard.log_cumulative.is_finite() || !hazard.log_hazard_adjustment.is_finite() {
      return Err(failed("unrepresentable marginal frailty log hazard"));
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

fn row_derivatives(log_h: f64, log_variance: f64, event: f64) -> RowDerivatives {
  let marginal = MarginalHazard::new(log_h, log_variance);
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

pub(super) fn scores(log_h: f64, log_variance: f64, event: f64) -> (f64, f64) {
  let d = row_derivatives(log_h, log_variance, event);
  (d.log_h_score, d.variance_score)
}

#[allow(clippy::needless_range_loop)]
fn evaluate(
  x: &[Vec<f64>],
  log_time: &[f64],
  events: &[f64],
  log_scale: f64,
  params: &[f64],
) -> Result<Evaluation, StatsError> {
  let p = params.len();
  let k = p - 2;
  let gamma = params[k];
  let log_variance = params[k + 1];
  if gamma <= 0.0
    || params.iter().any(|v| !v.is_finite())
    || !log_variance.exp().is_finite()
    || log_variance.exp() == 0.0
  {
    return Err(failed(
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
    let eta: f64 = row.iter().zip(params).map(|(v, b)| v * b).sum();
    let log_h = eta + gamma * l;
    let d = row_derivatives(log_h, log_variance, event);
    let contribution = event * (log_shape + log_h + d.log_adjustment) - d.cumulative_hazard;
    add_compensated(&mut likelihood, &mut likelihood_error, contribution);
    for (i, &z_i) in row.iter().chain(std::iter::once(&l)).enumerate() {
      add_compensated(&mut score[i], &mut score_error[i], z_i * d.log_h_score);
      for (j, &z_j) in row
        .iter()
        .chain(std::iter::once(&l))
        .take(i + 1)
        .enumerate()
      {
        add_compensated(
          &mut information[i][j],
          &mut information_error[i][j],
          z_i * z_j * d.log_h_information,
        );
      }
      add_compensated(
        &mut information[k + 1][i],
        &mut information_error[k + 1][i],
        z_i * d.cross_information,
      );
    }
    add_compensated(&mut score[k], &mut score_error[k], event / gamma);
    add_compensated(&mut score[k + 1], &mut score_error[k + 1], d.variance_score);
    add_compensated(
      &mut information[k][k],
      &mut information_error[k][k],
      event / gamma / gamma,
    );
    add_compensated(
      &mut information[k + 1][k + 1],
      &mut information_error[k + 1][k + 1],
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
      "unrepresentable frailty likelihood, score or information",
    ));
  }
  Ok(Evaluation {
    log_likelihood: likelihood,
    score,
    information,
  })
}

pub(super) fn optimize(
  x: &[Vec<f64>],
  log_time: &[f64],
  events: &[f64],
  log_scale: f64,
  max_iterations: usize,
  ordinary: &Solution,
  intercept: bool,
) -> Result<Option<Solution>, StatsError> {
  let event_rate = events.iter().sum::<f64>() / x.len() as f64;
  let ordinary_likelihood = ordinary.evaluation.log_likelihood;
  let minimum_improvement = 64.0 * f64::EPSILON * (1.0 + ordinary_likelihood.abs());
  let mut best: Option<Solution> = None;
  for variance in [1.0_f64, 8.0, 32.0] {
    let mut start = ordinary.theta.clone();
    if intercept {
      // H = H_marginal + variance*H_marginal^2/2 at a representative spell.
      start[0] += (0.5 * variance * event_rate).ln_1p() / x[0][0];
    }
    start.push(variance.ln());
    if let Ok(candidate) = crate::gaussian_mle::maximize_nonconcave(
      start,
      x.len(),
      max_iterations,
      "weibull inverse-Gaussian frailty",
      |params| evaluate(x, log_time, events, log_scale, params),
    ) && candidate.evaluation.log_likelihood > ordinary_likelihood + minimum_improvement
      && best
        .as_ref()
        .is_none_or(|old| candidate.evaluation.log_likelihood > old.evaluation.log_likelihood)
    {
      best = Some(candidate);
    }
  }
  if best.is_none() {
    let k = ordinary.theta.len() - 1;
    let boundary_score: f64 = x
      .iter()
      .zip(log_time)
      .zip(events)
      .map(|((row, &time), &event)| {
        let eta: f64 = row.iter().zip(&ordinary.theta).map(|(v, b)| v * b).sum();
        let h = (eta + ordinary.theta[k] * (time / log_scale)).exp();
        h * (0.5 * h - event)
      })
      .sum();
    // Without an interior candidate, use the boundary only when the profile's
    // one-sided score at the ordinary fit is consistent with zero variance.
    if !boundary_score.is_finite() || boundary_score > 0.0 {
      return Err(failed(
        "inverse-Gaussian frailty solver did not establish an interior maximum",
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
    for log_variance in [-20.0, -0.6, 1.7, 5.6] {
      let params = [0.2, -0.4, 1.6, log_variance];
      let e = evaluate(&x, &log_time, &events, 1.3, &params).unwrap();
      let delta = 1e-5;
      for j in 0..params.len() {
        let mut above = params;
        let mut below = params;
        above[j] += delta;
        below[j] -= delta;
        let plus = evaluate(&x, &log_time, &events, 1.3, &above).unwrap();
        let minus = evaluate(&x, &log_time, &events, 1.3, &below).unwrap();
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

  #[test]
  fn marginal_hazards_support_small_variance_and_large_conditional_hazards() {
    for log_h in [-700.0, -1.4, 8.0, 40.0] {
      let result = MarginalHazard::for_prediction(log_h, -700.0).unwrap();
      assert!((result.log_cumulative - log_h).abs() < 1e-13);
      assert!(result.log_hazard_adjustment.abs() < 1e-13);
    }
    let result = MarginalHazard::for_prediction(1000.0, 4.0).unwrap();
    assert!(result.log_cumulative.exp().is_finite());
    assert!((result.log_cumulative - (0.5 * (1000.0 - 4.0 + LN_2))).abs() < 1e-12);
    assert_eq!((-result.log_cumulative.exp()).exp(), 0.0);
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

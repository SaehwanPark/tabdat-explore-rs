//! Profiled Gaussian likelihood for an explicit conditional mean.
//! The mean minimizer is shared with NLS. The variance denominator, observed
//! curvature, joint score and reference distribution differ from NLS inference.

use super::*;
use crate::normal_cdf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianNlsInference {
  pub log_likelihood: f64,
  /// Positive ML scale, with a symmetric normal interval. Zero is a boundary
  /// outside the regular parameter space, so no test of sigma=0 is supplied.
  pub sigma: NlsEstimate,
  pub sigma_over_standard_error: Option<f64>,
  pub joint_parameter_names: Vec<String>,
  pub joint_covariance_matrix: Vec<Vec<f64>>,
}

pub(super) fn normal_estimate(
  name: String,
  value: f64,
  variance: f64,
  is_scale: bool,
) -> Result<NlsEstimate, StatsError> {
  if !variance.is_finite() || variance < 0.0 {
    return Err(failed("invalid Gaussian variance"));
  }
  let se = variance.sqrt();
  let critical = 1.959963984540054;
  let lo = value - critical * se;
  let hi = value + critical * se;
  let interval = se > 0.0 && lo.is_finite() && hi.is_finite();
  let z = value / se;
  let statistic = (!is_scale && se > 0.0 && z.is_finite()).then_some(z);
  Ok(NlsEstimate {
    name,
    value,
    standard_error: se,
    statistic,
    p_value: statistic.map(|t| 2.0 * normal_cdf(-t.abs())),
    confidence_lower: interval.then_some(lo),
    confidence_upper: interval.then_some(hi),
  })
}

pub(super) fn infer(
  names: &[String],
  evaluation: &Evaluation,
  response_scale: f64,
  mean_information: Vec<Vec<f64>>,
  robust: bool,
) -> Result<(GaussianNlsInference, f64), StatsError> {
  let p = names.len();
  let n = evaluation.jets.len() as f64;
  let t = finite_ratio(evaluation.rss, n)?.sqrt();
  let sigma = finite_product(response_scale, t)?;
  if sigma <= 0.0 {
    return Err(failed("Gaussian scale must be positive"));
  }
  let log_likelihood = -0.5 * n * (std::f64::consts::TAU.ln() + 1.0 + 2.0 * sigma.ln());
  if !log_likelihood.is_finite() {
    return Err(failed("nonrepresentable Gaussian likelihood"));
  }

  // Work in local coordinates with d(theta_j)/dq_j = t / column_scale_j
  // and d(sigma)/dq_sigma = sigma. Then the standardized row derivatives are
  // exactly the normalized Jacobian z. The mean block is the previously
  // checked observed half-loss curvature, including residual * second derivative.
  let mut scales = evaluation
    .column_scale
    .iter()
    .map(|&c| finite_ratio(t, c))
    .collect::<Result<Vec<_>, _>>()?;
  scales.push(sigma);
  let mut scores = Vec::with_capacity(evaluation.z.len());
  for (z, &residual) in evaluation.z.iter().zip(&evaluation.residuals) {
    let u = finite_ratio(residual, t)?;
    let mut score = z
      .iter()
      .map(|&v| finite_product(v, u))
      .collect::<Result<Vec<_>, _>>()?;
    score.push(finite_product(u, u)? - 1.0);
    scores.push(score);
  }
  let mut info = mean_information;
  info.push(vec![0.; p + 1]);
  for i in 0..p {
    let cross = 2.0 * sum(scores.iter().map(|s| s[i])) / n;
    info[i].push(cross);
    info[p][i] = cross;
  }
  // The exact second derivative of the negative log density in the local
  // scale coordinate averages to 2 at sigma^2 = RSS/N.
  info[p][p] = 2.0;
  let inverse = choice_information_inverse(&info)
    .map_err(|_| failed("joint Gaussian information is not positive definite"))?;
  let correction = if robust { n / (n - 1.0) } else { 1.0 };
  let mut cov = vec![vec![0.; p + 1]; p + 1];
  if robust {
    let mut influence = Vec::with_capacity(scores.len());
    for score in &scores {
      let mut row = Vec::with_capacity(p + 1);
      for (i, bread) in inverse.iter().enumerate() {
        let mut total = 0.0;
        let mut remainder = 0.0;
        for (&a, &b) in bread.iter().zip(score) {
          add_compensated(&mut total, &mut remainder, finite_product(a, b)?);
        }
        row.push(finite_product(
          scales[i],
          finite_ratio(total + remainder, n)?,
        )?);
      }
      influence.push(row);
    }
    for i in 0..=p {
      for j in 0..=i {
        let mut total = 0.0;
        let mut remainder = 0.0;
        for row in &influence {
          add_compensated(&mut total, &mut remainder, finite_product(row[i], row[j])?);
        }
        cov[i][j] = finite_product(correction, total + remainder)?;
        cov[j][i] = cov[i][j];
      }
    }
  } else {
    for i in 0..=p {
      for j in 0..=i {
        cov[i][j] = finite_product(
          finite_product(finite_ratio(inverse[i][j], n)?, scales[i])?,
          scales[j],
        )?;
        cov[j][i] = cov[i][j];
      }
    }
  }
  let sigma = normal_estimate("sigma".into(), sigma, cov[p][p], true)?;
  let ratio = sigma.value / sigma.standard_error;
  let mut joint_parameter_names = names.to_vec();
  joint_parameter_names.push("sigma".into());
  Ok((
    GaussianNlsInference {
      log_likelihood,
      sigma,
      sigma_over_standard_error: ratio.is_finite().then_some(ratio),
      joint_parameter_names,
      joint_covariance_matrix: cov,
    },
    correction,
  ))
}

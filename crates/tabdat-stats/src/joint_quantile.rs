//! Retained joint quantile fit with restrictions on common pairs draws.
use crate::{
  EstimationProblem, LinearCombinationInferenceResult, LinearIndexInference,
  QuantileBootstrapResult, StatsError, WaldTestResult, bootstrap::summarize_pairs,
  bootstrap_quantiles_with_draws, matrix::add_compensated, post_estimation::wald_chi_square_test,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JointQuantileResult {
  pub bootstrap: QuantileBootstrapResult,
  pub equations: Vec<String>,
  pub inference_df: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JointQuantileFit {
  pub report: JointQuantileResult,
  // Unsorted columns retain the pairing when a restriction nearly cancels
  // between equations. These are session state, outside the displayed report.
  draws: Vec<Vec<f64>>,
}

fn invalid(reason: &str) -> StatsError {
  StatsError::IncompatibleHypothesis(format!("joint quantile regression: {reason}"))
}

// Read decimal digits directly. Multiplying 0.29 by 100 in binary would
// give an unstable equation label. The grid stays within 0.05 to 0.95.
fn equation(q: f64) -> String {
  let mut digits = q.to_string().trim_start_matches("0.").to_owned();
  if digits.len() == 1 {
    digits.push('0');
  } else if digits.len() > 2 {
    digits.insert(2, '_');
  }
  format!("q{digits}")
}

/// Fit all equations with the same ordered rows or the same whole clusters.
/// The Student and F references use N−K per equation (G−1 for clusters).
pub fn fit_joint_quantiles(
  problem: &EstimationProblem,
  quantiles: &[f64],
  replications: usize,
  seed: u64,
  cluster: Option<&str>,
) -> Result<JointQuantileFit, StatsError> {
  if quantiles.len() < 2 || cluster.is_some_and(|s| s.trim().is_empty()) {
    return Err(invalid(
      "supply at least two quantiles and a valid cluster name if clustered",
    ));
  }
  let names = problem.parameter_names();
  if names
    .iter()
    .collect::<std::collections::BTreeSet<_>>()
    .len()
    != names.len()
  {
    return Err(invalid(
      "coefficient names must be distinct within each equation",
    ));
  }
  let (mut bootstrap, draws) = bootstrap_quantiles_with_draws(
    problem,
    quantiles,
    replications,
    seed,
    None,
    cluster.is_some(),
  )?;
  bootstrap.cluster_variable = cluster.map(str::to_owned);
  let inference_df = bootstrap
    .cluster_count
    .map_or(bootstrap.observation_count - names.len(), |g| g - 1);
  let equations = quantiles.iter().copied().map(equation).collect::<Vec<_>>();
  for (i, coef) in bootstrap.coefficients.iter_mut().enumerate() {
    let name = format!("{}__{}", equations[i / names.len()], names[i % names.len()]);
    coef.name.clone_from(&name);
    bootstrap.covariance_parameter_names[i] = name;
  }
  Ok(JointQuantileFit {
    report: JointQuantileResult {
      bootstrap,
      equations,
      inference_df,
    },
    draws: draws.columns,
  })
}

impl JointQuantileFit {
  /// Project the original coefficients and every common refit before
  /// measuring joint variation. Subtracting blocks of V can lose precision.
  fn project(&self, rows: &[Vec<f64>]) -> Result<(Vec<f64>, Vec<Vec<f64>>), StatsError> {
    let fit = &self.report.bootstrap;
    let (q, p, b) = (rows.len(), fit.coefficients.len(), fit.replications);
    if q == 0 || q > p || q >= b || fit.cluster_count.is_some_and(|g| q >= g) {
      return Err(invalid(
        "need 1..P restrictions, fewer than replicates and retained clusters",
      ));
    }
    if q.saturating_mul(p).saturating_mul(b) > crate::MAX_BOOTSTRAP_WORK
      || rows
        .iter()
        .any(|w| w.len() != p || w.iter().any(|v| !v.is_finite()))
      || self.draws.len() != p
      || self.draws.iter().any(|col| col.len() != b)
      || self.report.inference_df == 0
    {
      return Err(invalid(
        "invalid restriction dimensions, values, df or projection work limit",
      ));
    }
    let mut estimates = Vec::with_capacity(q);
    let mut columns = Vec::with_capacity(q);
    let mut noise_floors = Vec::with_capacity(q);
    for weights in rows {
      let project = |draw: Option<usize>| {
        let (mut value, mut correction, mut magnitude) = (0., 0., 0.);
        for (i, &w) in weights.iter().enumerate() {
          let x = draw.map_or(fit.coefficients[i].estimate, |j| self.draws[i][j]);
          let term = w * x;
          magnitude += term.abs();
          add_compensated(&mut value, &mut correction, term);
        }
        (value, magnitude)
      };
      estimates.push(project(None).0);
      let mut noise = 0.0_f64;
      let mut column = Vec::with_capacity(b);
      for j in 0..b {
        let (value, magnitude) = project(Some(j));
        column.push(value);
        // Product rounding and compensated summation are O(eps * sum |w*b|).
        // Bound their effect on the sample SD using the draw-wise L2 norm.
        // This scales with the contrast, even for very small units.
        noise = noise.hypot(8.0 * f64::EPSILON * magnitude);
      }
      noise_floors.push(noise / ((b - 1) as f64).sqrt());
      columns.push(column);
    }
    let labels = (1..=q).map(|i| i.to_string()).collect::<Vec<_>>();
    let (summaries, covariance) = summarize_pairs(&labels, &estimates, columns)?;
    if summaries
      .iter()
      .zip(noise_floors)
      .any(|(c, floor)| c.standard_error <= floor)
    {
      return Err(invalid("restriction has no resolvable bootstrap variation"));
    }
    Ok((estimates, covariance))
  }

  pub fn lincom(
    &self,
    weights: &[f64],
    offset: f64,
    level: f64,
  ) -> Result<LinearCombinationInferenceResult, StatsError> {
    let (beta, covariance) = self.project(&[weights.to_vec()])?;
    let df = self.report.inference_df;
    let fit = LinearIndexInference::from_parts(beta, covariance, df, Some(level))?;
    let result = fit.predict_with_offset(&[1.], offset)?;
    let (ci_lower, ci_upper) = result.interval.expect("requested interval");
    let t = result.estimate / result.standard_error;
    let p_value = crate::student_t_pvalue(t, df as f64);
    if !t.is_finite() || !p_value.is_finite() {
      return Err(invalid("nonfinite or degenerate contrast"));
    }
    Ok(LinearCombinationInferenceResult {
      estimate: result.estimate,
      standard_error: result.standard_error,
      statistic: Some(t),
      p_value,
      ci_lower,
      ci_upper,
      confidence_level: level,
      degrees_of_freedom: df,
    })
  }

  pub fn test(&self, rows: &[Vec<f64>], rhs: &[f64]) -> Result<WaldTestResult, StatsError> {
    let (beta, covariance) = self.project(rows)?;
    let q = rows.len();
    let mut identity = vec![vec![0.; q]; q];
    for (i, row) in identity.iter_mut().enumerate() {
      row[i] = 1.;
    }
    let w = wald_chi_square_test(&beta, &covariance, &identity, rhs)?;
    Ok(WaldTestResult {
      f_statistic: w.statistic / q as f64,
      chi2_statistic: w.statistic,
      df_num: q,
      df_denom: self.report.inference_df,
    })
  }

  pub fn index_inference(
    &self,
    equation: &str,
    level: Option<f64>,
  ) -> Result<LinearIndexInference, StatsError> {
    let fit = &self.report.bootstrap;
    let i = self
      .report
      .equations
      .iter()
      .position(|s| s == equation)
      .ok_or_else(|| invalid("unknown equation, use a reported quantile label"))?;
    let width = fit.predictors.len() + usize::from(fit.include_intercept);
    let range = i * width..(i + 1) * width;
    let missing = || invalid("incomplete equation coefficient or covariance block");
    let beta = fit
      .coefficients
      .get(range.clone())
      .ok_or_else(missing)?
      .iter()
      .map(|c| c.estimate)
      .collect();
    let matrix = fit
      .covariance_matrix
      .get(range.clone())
      .ok_or_else(missing)?
      .iter()
      .map(|row| {
        row
          .get(range.clone())
          .map(<[_]>::to_vec)
          .ok_or_else(missing)
      })
      .collect::<Result<Vec<_>, _>>()?;
    LinearIndexInference::from_parts(beta, matrix, self.report.inference_df, level)
  }
}

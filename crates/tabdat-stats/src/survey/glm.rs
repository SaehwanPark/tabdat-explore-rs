//! Survey GLMs. Fit on domain members, then send full-design, already
//! weighted coefficient influences to the same PSU estimator as regression.
use super::{SurveyDesign, SurveyRegression, finite, invalid, sum};
use crate::{
  StatsError, WaldTestResult, f_distribution_survival_probability,
  matrix::{qr_decompose_with_response, solve_upper_triangular, xtx_inverse_from_r},
};
use serde::{Deserialize, Serialize};

const MAX_ITERATIONS: usize = 60;
const MAX_QR_WORK: usize = 400_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurveyGlm {
  Logit,
  Logistic,
  Probit,
  Poisson,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveyCountDiagnostics {
  /// Descriptive weighted means over the estimation domain.
  pub mean_deviance: f64,
  pub mean_squared_pearson: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveyGlmDiagnostics {
  pub model: SurveyGlm,
  pub iterations: usize,
  pub mean_log_score: f64,
  /// Largest absolute normalized score in the centered/scaled design.
  pub max_score: f64,
  pub slope_test: Option<SurveyWald>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub odds_ratios: Option<Vec<SurveyOddsRatio>>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub count: Option<SurveyCountDiagnostics>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveyWald {
  #[serde(flatten)]
  pub test: WaldTestResult,
  pub p_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveyOddsRatio {
  pub name: String,
  pub value: f64,
  pub standard_error: f64,
  pub lower: f64,
  pub upper: f64,
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
  sum(a.iter().zip(b).map(|(x, y)| x * y))
}

struct Sample {
  model: SurveyGlm,
  rows: Vec<usize>,
  weights: Vec<f64>,
  x: Vec<Vec<f64>>,
  y: Vec<f64>,
  centers: Vec<f64>,
  scales: Vec<f64>,
}

impl Sample {
  fn new(
    model: SurveyGlm,
    columns: &[Vec<f64>],
    domain: &[bool],
    raw_weights: &[f64],
    size: f64,
  ) -> Result<Self, StatsError> {
    let rows: Vec<_> = (0..domain.len()).filter(|&i| domain[i]).collect();
    let n = rows.len();
    let p = columns.len();
    let mut weights = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    for &i in &rows {
      let w = finite((raw_weights[i] / size) * n as f64)?;
      if w <= 0. {
        return Err(invalid("survey weight underflow during normalization"));
      }
      let outcome = columns[0][i];
      if model == SurveyGlm::Poisson {
        if !(0. ..=crate::MAX_COUNT_POINT_CUTOFF as f64).contains(&outcome) || outcome.fract() != 0.
        {
          return Err(invalid(
            "survey Poisson requires exact integer outcomes in 0..100000",
          ));
        }
      } else if outcome != 0. && outcome != 1. {
        return Err(invalid(
          "expected a 0/1 survey outcome in the estimation domain",
        ));
      }
      weights.push(w);
      y.push(outcome);
    }
    let mut x = vec![vec![1.; p]; n];
    let mut scales = vec![1.; p];
    let mut centers = vec![0.; p];
    for j in 1..p {
      let mut scale = 0_f64;
      for &i in &rows {
        scale = scale.max(finite(columns[j][i])?.abs());
      }
      if scale == 0. {
        return Err(invalid("constant survey predictor"));
      }
      let center = sum(
        rows
          .iter()
          .zip(&weights)
          .map(|(&i, w)| (columns[j][i] / scale) * w),
      ) / n as f64;
      for (&i, row) in rows.iter().zip(&mut x) {
        row[j] = columns[j][i] / scale - center;
      }
      scales[j] = scale;
      centers[j] = center;
    }
    Ok(Self {
      model,
      rows,
      weights,
      x,
      y,
      centers,
      scales,
    })
  }

  fn original_units(&self, b: &mut [f64]) -> Result<(), StatsError> {
    b[0] = finite(b[0] - dot(b, &self.centers))?;
    for (v, s) in b.iter_mut().zip(&self.scales) {
      *v = finite(*v / s)?;
    }
    Ok(())
  }

  fn solve(&self, design_n: usize) -> Result<Solution, StatsError> {
    let n = self.x.len();
    let p = self.scales.len();
    let mut beta = vec![0.; p];
    let mean = dot(&self.y, &self.weights) / sum(self.weights.iter().copied());
    beta[0] = self.model.intercept(mean)?;
    let mut weighted = vec![vec![0.; p]; n];
    let mut response = vec![0.; n];
    let mut scores = vec![0.; n];
    let mut eta = vec![beta[0]; n];
    let mut logs = vec![0.; n];
    let mut changes = vec![0.; n];
    for iteration in 0..=MAX_ITERATIONS {
      if n * p * p > MAX_QR_WORK / (iteration + 1) {
        return Err(invalid("survey GLM exceeds the cumulative QR work limit"));
      }
      let mut min_margin = f64::INFINITY;
      let mut max_margin = f64::NEG_INFINITY;
      for i in 0..n {
        eta[i] = finite(dot(&self.x[i], &beta))?;
        if self.model != SurveyGlm::Poisson {
          let margin = (2. * self.y[i] - 1.) * eta[i];
          min_margin = min_margin.min(margin);
          max_margin = max_margin.max(margin);
        }
        let (log, score, info) = self.model.evaluate(self.y[i], eta[i]);
        let w = self.weights[i];
        let root = finite((w * info).sqrt())?;
        if root <= 0. {
          return Err(invalid(
            "survey GLM working weight underflow, check separation or extreme data",
          ));
        }
        logs[i] = finite(w * log)?;
        scores[i] = finite(w * score)?;
        response[i] = finite(scores[i] / root)?;
        for (dest, x) in weighted[i].iter_mut().zip(&self.x[i]) {
          *dest = root * x;
        }
      }
      if min_margin >= 0. && max_margin > 0. {
        return Err(invalid(
          "survey binary outcome is separated by the predictors",
        ));
      }
      let log_score = finite(sum(logs.iter().copied()))?;
      let qr = qr_decompose_with_response(&weighted, &response)?;
      // Keep the QR rank check, even when the intercept alone fits every
      // count exactly. exp(log(y)) roundoff would create artificial t ratios.
      if iteration == 0
        && self.model == SurveyGlm::Poisson
        && self.y.iter().all(|&y| y == self.y[0])
      {
        beta[0] = self.y[0].ln();
        return Ok(Solution {
          beta,
          influence: vec![vec![0.; design_n]; p],
          iterations: 0,
          mean_log_score: crate::poisson::saturated_log_probability(self.y[0]),
          count: Some(SurveyCountDiagnostics {
            mean_deviance: 0.,
            mean_squared_pearson: 0.,
          }),
          max_score: 0.,
        });
      }
      let delta = solve_upper_triangular(&qr.r, &qr.qty)?;
      let mut max_change = 0_f64;
      for (step, x) in changes.iter_mut().zip(&self.x) {
        *step = finite(dot(x, &delta))?;
        max_change = max_change.max(step.abs());
      }
      // Vanishing scores alone can indicate separation. Require a small
      // undamped change in every fitted index as well.
      if max_change <= 1e-10 {
        let mut max_score = 0_f64;
        for j in 0..p {
          let s = sum(scores.iter().zip(&self.x).map(|(g, x)| g * x[j])) / n as f64;
          max_score = max_score.max(finite(s)?.abs());
        }
        // For counts the score grows with the unit of the outcome.
        if max_score <= 1e-12 * mean.max(1.) {
          let bread = xtx_inverse_from_r(&qr.r)?;
          let mut influence = vec![vec![0.; design_n]; p];
          let mut v = vec![0.; p];
          for ((&i, x), s) in self.rows.iter().zip(&self.x).zip(&scores) {
            for (a, row) in v.iter_mut().zip(&bread) {
              *a = s * dot(row, x);
            }
            self.original_units(&mut v)?;
            for (col, a) in influence.iter_mut().zip(&v) {
              col[i] = *a;
            }
          }
          let count = if self.model == SurveyGlm::Poisson {
            let mean_deviance = sum((0..n).map(|i| {
              self.weights[i] * 2. * crate::poisson::deviance_part(self.y[i], eta[i].exp(), eta[i])
            }))
              / n as f64;
            let mean_squared_pearson = sum((0..n).map(|i| {
              let mu = eta[i].exp();
              self.weights[i] * (self.y[i] - mu).powi(2) / mu
            }))
              / n as f64;
            Some(SurveyCountDiagnostics {
              mean_deviance: finite(mean_deviance)?,
              mean_squared_pearson: finite(mean_squared_pearson)?,
            })
          } else {
            None
          };
          self.original_units(&mut beta)?;
          return Ok(Solution {
            beta,
            influence,
            iterations: iteration,
            mean_log_score: log_score / n as f64,
            count,
            max_score,
          });
        }
      }
      if iteration == MAX_ITERATIONS {
        break;
      }
      let gain = finite(dot(&changes, &scores))?;
      let allowance = 64. * f64::EPSILON * (1. + log_score.abs());
      let mut step = 1.;
      loop {
        let trial = sum((0..n).map(|i| {
          let index = eta[i] + step * changes[i];
          self.weights[i] * self.model.evaluate(self.y[i], index).0
        }));
        if trial.is_finite() && trial + allowance >= log_score + 1e-4 * step * gain {
          for (b, d) in beta.iter_mut().zip(&delta) {
            *b += step * d;
          }
          break;
        }
        step *= 0.5;
        if step < 2_f64.powi(-24) {
          return Err(invalid(
            "survey GLM step failed to improve the weighted objective",
          ));
        }
      }
    }
    Err(invalid(
      "survey GLM did not converge, check separation or extreme data",
    ))
  }
}

struct Solution {
  beta: Vec<f64>,
  influence: Vec<Vec<f64>>,
  iterations: usize,
  mean_log_score: f64,
  count: Option<SurveyCountDiagnostics>,
  max_score: f64,
}

fn slope_test(fit: &SurveyRegression) -> Option<SurveyWald> {
  let p = fit.coefficients.len();
  let mut restrictions = vec![vec![0.; p]; p - 1];
  for (j, r) in restrictions.iter_mut().enumerate() {
    r[j + 1] = 1.;
  }
  let test = fit.test(&restrictions, &vec![0.; p - 1]).ok()?;
  let p_value =
    f_distribution_survival_probability(test.f_statistic, test.df_num as f64, test.df_denom as f64);
  (p_value.is_finite() && test.f_statistic.is_finite() && test.chi2_statistic.is_finite())
    .then_some(SurveyWald { test, p_value })
}

fn odds_ratios(fit: &SurveyRegression) -> Result<Vec<SurveyOddsRatio>, StatsError> {
  let exp = |x: f64| {
    let value = x.exp();
    if value.is_finite() && value > 0. {
      Ok(value)
    } else {
      Err(invalid(
        "odds ratio outside numerical range, use svy: logit for log odds",
      ))
    }
  };
  fit
    .coefficients
    .iter()
    .enumerate()
    .map(|(j, b)| {
      let value = exp(b.value)?;
      Ok(SurveyOddsRatio {
        name: b.name.clone(),
        value,
        standard_error: finite(value * fit.covariance_matrix[j][j].sqrt())?,
        lower: exp(fit.lower[j])?,
        upper: exp(fit.upper[j])?,
      })
    })
    .collect()
}

impl SurveyDesign {
  /// Outcome first, then numeric predictors. The reported covariance and
  /// all linear hypotheses are on the link scale, also for logistic.
  pub fn fit_glm(
    &self,
    model: SurveyGlm,
    predictors: &[String],
    columns: &[Vec<f64>],
    domain: &[bool],
  ) -> Result<SurveyRegression, StatsError> {
    let counts = self.validate_regression(predictors, columns, domain)?;
    let sample = Sample::new(model, columns, domain, &self.weights, counts.1)?;
    let solved = sample.solve(self.weights.len())?;
    let mut fit =
      self.regression_report(predictors, counts, &solved.beta, &solved.influence, None)?;
    fit.glm = Some(SurveyGlmDiagnostics {
      model,
      iterations: solved.iterations,
      mean_log_score: solved.mean_log_score,
      max_score: solved.max_score,
      count: solved.count,
      slope_test: slope_test(&fit),
      odds_ratios: (model == SurveyGlm::Logistic)
        .then(|| odds_ratios(&fit))
        .transpose()?,
    });
    Ok(fit)
  }
}

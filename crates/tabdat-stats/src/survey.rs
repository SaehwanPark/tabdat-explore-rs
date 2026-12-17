//! One-stage, with-replacement Taylor linearization for stratified PSUs.
//! IDs are opaque. The same PSU name in different strata identifies different units.
mod glm;
mod link;
pub use glm::{
  SurveyCountDiagnostics, SurveyGlm, SurveyGlmDiagnostics, SurveyOddsRatio, SurveyWald,
};
mod regression;
pub use regression::SurveyRegression;

use crate::{
  StatsError,
  matrix::{add_compensated, student_t_quantile},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_SURVEY_ROWS: usize = 250_000;
pub const MAX_SURVEY_COLUMNS: usize = 32;
pub const MAX_SURVEY_CELLS: usize = 2_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurveyStatistic {
  Mean,
  Total,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveySummary {
  pub observation_count: usize,
  pub population_size: f64,
  pub strata: usize,
  pub psus: usize,
  pub design_df: usize,
  pub min_psus_per_stratum: usize,
  pub max_psus_per_stratum: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveyEstimates {
  pub statistic: SurveyStatistic,
  pub summary: SurveySummary,
  pub domain_count: usize,
  pub domain_size: f64,
  pub domain_psus: usize,
  pub estimates: Vec<f64>,
  pub standard_errors: Vec<f64>,
  pub lower: Vec<f64>,
  pub upper: Vec<f64>,
  pub covariance_matrix: Vec<Vec<f64>>,
}

#[derive(Debug, Clone)]
pub struct SurveyDesign {
  weights: Vec<f64>,
  strata: Vec<Vec<Vec<usize>>>,
  stratum_fpc_factors: Vec<f64>,
  summary: SurveySummary,
}

fn invalid(message: impl Into<String>) -> StatsError {
  StatsError::InvalidEstimation(message.into())
}

fn finite(x: f64) -> Result<f64, StatsError> {
  if x.is_finite() {
    Ok(x)
  } else {
    Err(StatsError::EstimationFailed(
      "nonfinite survey estimate or linearized uncertainty".into(),
    ))
  }
}

fn sum(values: impl Iterator<Item = f64>) -> f64 {
  let (mut total, mut error) = (0., 0.);
  for value in values {
    add_compensated(&mut total, &mut error, value);
  }
  total
}

impl SurveyDesign {
  pub fn new(
    weights: Vec<f64>,
    psus: &[String],
    strata: Option<&[String]>,
  ) -> Result<Self, StatsError> {
    Self::new_with_fpc(weights, psus, strata, None)
  }

  pub fn new_with_fpc(
    weights: Vec<f64>,
    psus: &[String],
    strata: Option<&[String]>,
    fpc: Option<&[f64]>,
  ) -> Result<Self, StatsError> {
    let n = weights.len();
    if !(1..=MAX_SURVEY_ROWS).contains(&n)
      || psus.len() != n
      || strata.is_some_and(|h| h.len() != n)
      || fpc.is_some_and(|f| f.len() != n)
    {
      return Err(invalid(format!(
        "survey design requires 1..{MAX_SURVEY_ROWS} aligned rows"
      )));
    }
    if weights.iter().any(|v| !v.is_finite() || *v <= 0.) {
      return Err(invalid(
        "all survey weights must be finite and strictly positive",
      ));
    }
    if let Some(f) = fpc
      && f.iter().any(|v| !v.is_finite() || *v <= 0.)
    {
      return Err(invalid(
        "all survey fpc values must be finite and strictly positive",
      ));
    }
    let population_size = finite(sum(weights.iter().copied()))?;
    let mut groups = BTreeMap::<&str, BTreeMap<&str, Vec<usize>>>::new();
    for (i, psu) in psus.iter().enumerate() {
      let h = strata.map_or("all", |keys| keys[i].as_str());
      if h.is_empty() || psu.is_empty() {
        return Err(invalid("stratum and PSU identifiers must be nonempty"));
      }
      groups.entry(h).or_default().entry(psu).or_default().push(i);
    }
    let strata: Vec<Vec<Vec<usize>>> = groups
      .into_values()
      .map(|units| units.into_values().collect())
      .collect();
    let m: usize = strata.iter().map(Vec::len).sum();
    let min = strata.iter().map(Vec::len).min().unwrap_or(0);
    if min < 2 {
      return Err(invalid(
        "Taylor linearization requires at least two PSUs in each sampled stratum",
      ));
    }
    let stratum_fpc_factors = if let Some(fpc_values) = fpc {
      let mut factors = Vec::with_capacity(strata.len());
      for stratum in &strata {
        let mh = stratum.len() as f64;
        let first_idx = stratum[0][0];
        let v0 = fpc_values[first_idx];
        for psu in stratum {
          for &row_idx in psu {
            let v = fpc_values[row_idx];
            if (v - v0).abs() > 1e-12 * v0.abs().max(1.0) {
              return Err(invalid("survey fpc must be constant within each stratum"));
            }
          }
        }
        let factor = if v0 <= 1.0 {
          1.0 - v0
        } else if v0 >= mh {
          1.0 - mh / v0
        } else {
          return Err(invalid(
            "survey fpc must be in (0, 1] or >= stratum PSU count",
          ));
        };
        factors.push(factor.max(0.0));
      }
      factors
    } else {
      vec![1.0; strata.len()]
    };
    let summary = SurveySummary {
      observation_count: n,
      population_size,
      strata: strata.len(),
      psus: m,
      design_df: m - strata.len(),
      min_psus_per_stratum: min,
      max_psus_per_stratum: strata.iter().map(Vec::len).max().unwrap_or(0),
    };
    Ok(Self {
      weights,
      strata,
      stratum_fpc_factors,
      summary,
    })
  }

  pub fn summary(&self) -> &SurveySummary {
    &self.summary
  }

  pub fn weights(&self) -> &[f64] {
    &self.weights
  }

  fn validate_columns(&self, columns: &[Vec<f64>]) -> Result<(), StatsError> {
    if !(1..=MAX_SURVEY_COLUMNS).contains(&columns.len())
      || columns.len() * self.weights.len() > MAX_SURVEY_CELLS
      || columns.iter().any(|col| col.len() != self.weights.len())
    {
      return Err(invalid(format!(
        "expected 1..{MAX_SURVEY_COLUMNS} aligned survey variables with at most {MAX_SURVEY_CELLS} cells"
      )));
    }
    Ok(())
  }

  /// Input columns contain one *already weighted* influence per observation.
  /// Sum within PSU, center the PSU totals separately in each stratum and
  /// apply m_h/(m_h-1). No finite population or residual-df multiplier.
  pub fn linearized_covariance(&self, columns: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, StatsError> {
    self.validate_columns(columns)?;
    let p = columns.len();
    let mut covariance = vec![vec![0.; p]; p];
    let mut corrections = covariance.clone();
    for (stratum_idx, stratum) in self.strata.iter().enumerate() {
      let m = stratum.len() as f64;
      let fpc_factor = self.stratum_fpc_factors[stratum_idx];
      let mut totals = Vec::with_capacity(p);
      for col in columns {
        let mut units = stratum
          .iter()
          .map(|rows| sum(rows.iter().map(|&i| col[i])))
          .collect::<Vec<_>>();
        let mean = finite(sum(units.iter().map(|v| v / m)))?;
        for v in &mut units {
          *v -= mean;
        }
        totals.push(units);
      }
      for (j, x) in totals.iter().enumerate() {
        for (k, y) in totals[..=j].iter().enumerate() {
          let cross = sum(x.iter().zip(y).map(|(a, b)| a * b)) * (m / (m - 1.)) * fpc_factor;
          add_compensated(&mut covariance[j][k], &mut corrections[j][k], cross);
          covariance[k][j] = finite(covariance[j][k])?;
        }
      }
    }
    Ok(covariance)
  }

  fn domain_summary(&self, domain: &[bool]) -> Result<(usize, f64, usize), StatsError> {
    if domain.len() != self.weights.len() || !domain.iter().any(|x| *x) {
      return Err(invalid(
        "the survey domain must be aligned and include at least one row",
      ));
    }
    let domain_count = domain.iter().filter(|x| **x).count();
    let domain_psus = self
      .strata
      .iter()
      .flatten()
      .filter(|unit| unit.iter().any(|&i| domain[i]))
      .count();
    let domain_size = finite(sum(
      self
        .weights
        .iter()
        .enumerate()
        .filter_map(|(i, w)| domain[i].then_some(*w)),
    ))?;
    Ok((domain_count, domain_size, domain_psus))
  }

  /// The caller supplies the listwise analysis design. Rows outside the
  /// domain contribute zero, retaining their PSU and stratum in inference.
  pub fn estimate(
    &self,
    mode: SurveyStatistic,
    columns: &[Vec<f64>],
    domain: &[bool],
  ) -> Result<SurveyEstimates, StatsError> {
    self.validate_columns(columns)?;
    let (domain_count, domain_size, domain_psus) = self.domain_summary(domain)?;
    let mut estimates = Vec::with_capacity(columns.len());
    let mut influence = Vec::with_capacity(columns.len());
    for col in columns {
      let mut scale = 0_f64;
      for (x, member) in col.iter().zip(domain) {
        if *member {
          scale = scale.max(finite(*x)?.abs());
        }
      }
      if scale == 0. {
        scale = 1.;
      }
      let normalized = sum(
        col
          .iter()
          .enumerate()
          .filter(|(i, _)| domain[*i])
          .map(|(i, x)| (x / scale) * self.weights[i]),
      );
      let estimate = finite(match mode {
        SurveyStatistic::Mean => (normalized / domain_size) * scale,
        SurveyStatistic::Total => normalized * scale,
      })?;
      estimates.push(estimate);
      influence.push(
        col
          .iter()
          .enumerate()
          .map(|(i, x)| {
            if !domain[i] {
              return 0.;
            }
            let w = self.weights[i];
            match mode {
              SurveyStatistic::Mean => (x - estimate) * (w / domain_size),
              SurveyStatistic::Total => x * w,
            }
          })
          .collect(),
      );
    }
    let covariance_matrix = self.linearized_covariance(&influence)?;
    let critical = student_t_quantile(0.975, self.summary.design_df as f64);
    let mut standard_errors = Vec::new();
    let mut lower = Vec::new();
    let mut upper = Vec::new();
    for (i, estimate) in estimates.iter().enumerate() {
      let se = finite(covariance_matrix[i][i].sqrt())?;
      standard_errors.push(se);
      lower.push(finite(estimate - critical * se)?);
      upper.push(finite(estimate + critical * se)?);
    }
    Ok(SurveyEstimates {
      statistic: mode,
      summary: self.summary.clone(),
      domain_count,
      domain_size,
      domain_psus,
      estimates,
      standard_errors,
      lower,
      upper,
      covariance_matrix,
    })
  }
}

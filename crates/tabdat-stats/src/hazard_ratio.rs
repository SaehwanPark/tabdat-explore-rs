//! PH slopes on the ratio scale. z and the two-sided test refer to
//! log(HR) = 0. Exponentiate the log limits to keep intervals positive.
use crate::NormalEstimate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HazardRatio {
  pub name: String,
  pub value: Option<f64>,
  pub standard_error: Option<f64>,
  pub statistic: Option<f64>,
  pub p_value: Option<f64>,
  pub confidence_lower: Option<f64>,
  pub confidence_upper: Option<f64>,
}

fn positive_exp(log: f64) -> Option<f64> {
  let x = log.exp();
  (x > 0.0 && x.is_finite()).then_some(x)
}

/// Pass PH slopes only, in model order. A missing endpoint need not
/// suppress the other one, the point estimate or the log-scale test.
pub fn hazard_ratios(slopes: &[NormalEstimate]) -> Vec<HazardRatio> {
  slopes.iter().map(HazardRatio::from).collect()
}

impl From<&NormalEstimate> for HazardRatio {
  fn from(b: &NormalEstimate) -> Self {
    // Evaluate the product on the log scale even when the ratio itself
    // rounds to zero or overflows but the delta SE is representable.
    let standard_error = if b.standard_error == 0.0 {
      Some(0.0)
    } else {
      positive_exp(b.value + b.standard_error.ln())
    };
    HazardRatio {
      name: b.name.clone(),
      value: positive_exp(b.value),
      standard_error,
      statistic: b.statistic,
      p_value: b.p_value,
      confidence_lower: b.confidence_lower.and_then(positive_exp),
      confidence_upper: b.confidence_upper.and_then(positive_exp),
    }
  }
}

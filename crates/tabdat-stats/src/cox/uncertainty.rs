//! Pointwise uncertainty for the unadjusted, independent-spell baseline.
//! Cache one estimate per failure time. Current rows never define risk sets.

use super::{CoxPredictionKind, CoxResult, failed, invalid, survival};
use crate::{StatsError, normal_quantile};

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CoxBaselineEstimate {
  pub value: f64,
  pub standard_error: Option<f64>,
  pub lower: Option<f64>,
  pub upper: Option<f64>,
}

impl CoxBaselineEstimate {
  /// Aalen log limits for H, or log-log limits for S=exp(-H) with the
  /// corresponding variance of H. No failures gives the initial point.
  pub(crate) fn from_hazard(
    h: f64,
    variance: f64,
    z: f64,
    cumulative_hazard: bool,
  ) -> Result<Self, StatsError> {
    if h == 0. {
      let start = if cumulative_hazard { 0. } else { 1. };
      return Self::bounded(start, 0., start, start);
    }
    let se = variance.sqrt();
    let half = z * se / h;
    let low = h.ln() - half;
    let high = h.ln() + half;
    if cumulative_hazard {
      CoxBaselineEstimate::bounded(h, se, low.exp(), high.exp())
    } else {
      let s = (-h).exp();
      CoxBaselineEstimate::bounded(s, s * se, survival(high), survival(low))
    }
  }

  fn bounded(value: f64, se: f64, lower: f64, upper: f64) -> Result<Self, StatsError> {
    if [value, se, lower, upper]
      .iter()
      .any(|x| !x.is_finite() || *x < 0.0)
    {
      return Err(failed("unrepresentable baseline inference"));
    }
    Ok(Self {
      value,
      standard_error: Some(se),
      lower: Some(lower.min(value)),
      upper: Some(upper.max(value)),
    })
  }
}

#[derive(Debug, Clone)]
pub struct CoxBaselineCurve {
  steps: Vec<(f64, CoxBaselineEstimate)>,
  // For start-stop predictions, sum the increments over (entry, exit].
  // Do not subtract nearly equal cumulative variances or divide by a
  // product-limit curve that might already be zero at the entry time.
  intervals: Option<Vec<(f64, f64)>>,
  kind: CoxPredictionKind,
  z: f64,
}

// For a predictor-free fit the substep risk count drops by one with
// each Efron substep. Compute these sums once per knot, never once per row.
fn hazards(n: usize, d: usize, ties: super::CoxTies) -> (f64, f64) {
  if ties != super::CoxTies::Efron {
    let n = n as f64;
    (d as f64 / n, d as f64 / (n * n))
  } else {
    (0..d).fold((0., 0.), |(h, v), j| {
      let x = 1. / (n - j) as f64;
      (h + x, v + x * x)
    })
  }
}

impl CoxBaselineCurve {
  pub fn new(fit: &CoxResult, kind: CoxPredictionKind, level: f64) -> Result<Self, StatsError> {
    Self::from_baseline(fit.baseline_for(None)?, kind, level)
  }

  pub fn from_baseline(
    baseline: super::CoxBaseline<'_>,
    kind: CoxPredictionKind,
    level: f64,
  ) -> Result<Self, StatsError> {
    let fit = baseline.fit;
    if !fit.predictor_names.is_empty() || !fit.coefficients.is_empty() || fit.robust {
      return Err(invalid(
        "baseline uncertainty requires stcox without predictors or robust",
      ));
    }
    if !(0.0 < level && level < 100.0) {
      return Err(invalid("confidence level must be between 0 and 100"));
    }
    let tail = (100.0 - level) / 200.0;
    let z = -normal_quantile(tail);
    if tail >= 0.5 || !z.is_finite() || z <= 0.0 {
      return Err(invalid(
        "confidence level is numerically indistinguishable from a boundary",
      ));
    }
    use CoxPredictionKind::*;
    let start = match kind {
      CumulativeHazard => 0.0,
      Survival => 1.0,
      KpSurvival if baseline.product_limit.map(<[_]>::len) == Some(baseline.steps.len()) => 1.0,
      KpSurvival => return Err(invalid("product-limit uncertainty requires stcox ..., kp")),
      _ => {
        return Err(invalid(
          "baseline uncertainty requires cumhaz, survival or kpsurvival",
        ));
      }
    };
    let mut steps = Vec::with_capacity(baseline.steps.len() + 1);
    steps.push((0.0, CoxBaselineEstimate::bounded(start, 0.0, start, start)?));
    let mut variance = 0.0_f64;
    let mut intervals = fit
      .entry_variable
      .as_ref()
      .map(|_| Vec::with_capacity(baseline.steps.len()));
    for (i, knot) in baseline.steps.iter().enumerate() {
      if !knot.time.is_finite()
        || knot.time <= steps[i].0
        || knot.event_count == 0
        || knot.event_count > knot.risk_count
      {
        return Err(invalid("invalid retained baseline knot"));
      }
      let d = knot.event_count as f64;
      let n = knot.risk_count as f64;
      let estimate = if kind == KpSurvival {
        if let Some(data) = &mut intervals {
          data.push((n, d));
        }
        let k = baseline
          .product_limit
          .and_then(|steps| steps.get(i))
          .ok_or_else(|| invalid("missing product-limit baseline"))?;
        if k.time != knot.time {
          return Err(invalid("misaligned retained product-limit baseline"));
        }
        if knot.event_count == knot.risk_count
          || (fit.entry_variable.is_some() && k.log_negative_log_survival.is_none())
        {
          // Greenwood's denominator vanishes. Preserve the observed zero.
          CoxBaselineEstimate {
            value: 0.0,
            standard_error: None,
            lower: None,
            upper: None,
          }
        } else {
          variance += d / (n * (n - d));
          let log_h = k
            .log_negative_log_survival
            .ok_or_else(|| invalid("missing product-limit step"))?;
          let half = z * variance.sqrt() / log_h.exp();
          CoxBaselineEstimate::bounded(
            k.survival,
            k.survival * variance.sqrt(),
            survival(log_h + half),
            survival(log_h - half),
          )?
        }
      } else {
        let increment = hazards(knot.risk_count, knot.event_count, fit.ties);
        if let Some(data) = &mut intervals {
          data.push(increment);
        }
        variance += increment.1;
        let h = knot
          .cumulative_hazard
          .ok_or_else(|| invalid("missing cumulative hazard"))?;
        let se = variance.sqrt();
        let half = z * se / h;
        let low = knot.log_cumulative_hazard - half;
        let high = knot.log_cumulative_hazard + half;
        if kind == CumulativeHazard {
          CoxBaselineEstimate::bounded(h, se, low.exp(), high.exp())?
        } else {
          CoxBaselineEstimate::bounded(
            knot.survival,
            knot.survival * se,
            survival(high),
            survival(low),
          )?
        }
      };
      steps.push((knot.time, estimate));
    }
    Ok(Self {
      steps,
      intervals,
      kind,
      z,
    })
  }

  /// Pointwise uncertainty conditional on reaching the current entry.
  pub fn between(&self, entry: f64, exit: f64) -> Result<CoxBaselineEstimate, StatsError> {
    super::interval::validate_interval(entry, exit)?;
    let knots = self
      .intervals
      .as_deref()
      .ok_or_else(|| invalid("interval inference requires stcox with enter()"))?;
    let first = self.steps.partition_point(|(t, _)| *t <= entry) - 1;
    let end = self.steps.partition_point(|(t, _)| *t <= exit) - 1;
    if first == end {
      return Ok(self.steps[0].1);
    }
    let (mut h, mut variance) = (0., 0.);
    for &(a, b) in &knots[first..end] {
      if self.kind == CoxPredictionKind::KpSurvival {
        let (n, d) = (a, b);
        if d == n {
          return Ok(CoxBaselineEstimate {
            value: 0.,
            standard_error: None,
            lower: None,
            upper: None,
          });
        }
        h -= (-d / n).ln_1p();
        variance += d / (n * (n - d));
      } else {
        h += a;
        variance += b;
      }
    }
    CoxBaselineEstimate::from_hazard(
      h,
      variance,
      self.z,
      self.kind == CoxPredictionKind::CumulativeHazard,
    )
  }

  /// The time-zero step covers any current time before the first failure.
  pub fn at(&self, time: f64) -> Result<CoxBaselineEstimate, StatsError> {
    if !time.is_finite() || time < 0.0 {
      return Err(invalid(
        "current prediction time must be finite and nonnegative",
      ));
    }
    Ok(self.steps[self.steps.partition_point(|(t, _)| *t <= time) - 1].1)
  }
}

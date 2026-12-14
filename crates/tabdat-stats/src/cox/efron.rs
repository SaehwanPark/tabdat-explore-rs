//! Efron tie approximation for unweighted Cox partial likelihood.
use super::*;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoxTies {
  #[default]
  Breslow,
  Efron,
  /// Conditional on the count of failures at each discrete risk time.
  Exactp,
}

impl CoxTies {
  pub fn is_breslow(&self) -> bool {
    *self == Self::Breslow
  }
}

/// At a tied failure, the event term uses an arithmetic mean over substeps.
/// Its compensator uses the means weighted by the *remaining* exposure.
pub(super) struct FailureStep {
  pub log_increment: f64,
  pub observed_mean: Vec<f64>,
  pub exposure_mean: Vec<f64>,
}

/// Risk moments of the tied failures and two sets of baseline moments.
/// All denominators use the same local maximum as the full risk set.
pub(super) struct Tied {
  pub mass: f64,
  pub first: Vec<f64>,
  pub second: Vec<Vec<f64>>,
  pub observed_mean: Vec<f64>,
  total: f64,
  exposure: f64,
  weighted_mean: Vec<f64>,
  exposure_mean: Vec<f64>,
}

impl Tied {
  pub fn new(
    z: &[Vec<f64>],
    eta: &[f64],
    failures: impl Iterator<Item = usize>,
    maximum: f64,
  ) -> Self {
    let k = z[0].len();
    let (mut mass, mut c) = (0., 0.);
    let mut first = vec![0.; k];
    let mut second = vec![first.clone(); k];
    let mut c1 = first.clone();
    let mut c2 = second.clone();
    for i in failures {
      let w = (eta[i] - maximum).exp();
      add_compensated(&mut mass, &mut c, w);
      for j in 0..k {
        let v = w * z[i][j];
        add_compensated(&mut first[j], &mut c1[j], v);
        for l in 0..=j {
          add_compensated(&mut second[j][l], &mut c2[j][l], v * z[i][l]);
        }
      }
    }
    Self {
      mass,
      first,
      second,
      observed_mean: vec![0.; k],
      total: 0.,
      exposure: 0.,
      weighted_mean: vec![0.; k],
      exposure_mean: vec![0.; k],
    }
  }

  pub fn record(&mut self, mean: &[f64], mass: f64, fraction: f64, d: usize) {
    let jump = 1. / mass;
    let partial = (1. - fraction) * jump;
    self.total += jump;
    self.exposure += partial;
    for (j, &x) in mean.iter().enumerate() {
      self.observed_mean[j] += x / d as f64;
      self.weighted_mean[j] += jump * x;
      self.exposure_mean[j] += partial * x;
    }
  }

  pub fn finish(mut self, maximum: f64) -> (f64, Vec<f64>, Option<FailureStep>) {
    for x in &mut self.weighted_mean {
      *x /= self.total;
    }
    for x in &mut self.exposure_mean {
      *x /= self.exposure;
    }
    let failure = FailureStep {
      log_increment: self.exposure.ln() - maximum,
      observed_mean: self.observed_mean,
      exposure_mean: self.exposure_mean,
    };
    (self.total.ln() - maximum, self.weighted_mean, Some(failure))
  }
}

impl CoxBaseline<'_> {
  /// A tied failure receives 1, (d-1)/d, ..., 1/d of the substep hazards.
  /// Subjects censored at the same time receive every full substep.
  pub fn martingale(
    self,
    predictors: &[f64],
    entry: Option<f64>,
    exit: f64,
    event: f64,
  ) -> Result<f64, StatsError> {
    if !(event == 0. || event == 1.) || entry.is_some() != self.fit.entry_variable.is_some() {
      return Err(invalid(
        "martingale requires an exact 0/1 event and the fitted time roles",
      ));
    }
    validate_predictors(self.fit, predictors)?;
    if let Some(a) = entry {
      interval::validate_interval(a, exit)?;
    }
    if !exit.is_finite() || exit < 0. {
      return Err(invalid(
        "current prediction time must be finite and nonnegative",
      ));
    }
    let end = self.steps.partition_point(|s| s.time <= exit);
    let kind = CoxPredictionKind::CumulativeHazard;
    if event == 1.
      && end > 0
      && self.steps[end - 1].time == exit
      && let Some(jump) = self.steps[end - 1].log_failure_increment
    {
      let previous = &self.steps[..end - 1];
      let before = if let Some(start) = entry {
        let i = previous.partition_point(|s| s.time <= start);
        previous[i..]
          .iter()
          .fold(f64::NEG_INFINITY, |h, s| log_add(h, s.log_increment))
      } else {
        previous
          .last()
          .map_or(f64::NEG_INFINITY, |s| s.log_cumulative_hazard)
      };
      return Ok(1. - self.scaled_prediction(predictors, kind, log_add(before, jump))?);
    }
    let h = match entry {
      Some(a) => self.predict_interval(predictors, a, exit, kind)?,
      None => self.predict_row(predictors, Some(exit), kind)?,
    };
    Ok(event - h)
  }
}

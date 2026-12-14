use super::*;

/// Simulation on the response scale. Intervals use central type-7 quantiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BayesianPrediction {
  pub mean: f64,
  pub std: f64,
  pub interval: Option<(f64, f64)>,
}

impl BayesMcmcResult {
  /// Simulate one response for each retained parameter draw, chain first.
  /// A stream is keyed by the physical row, so skipping a missing row or
  /// asking for a summary never changes another response.
  pub fn predictive_draws(&self, row: usize, x: &[f64]) -> Result<Vec<f64>, StatsError> {
    if x.len() != self.predictors.len() || !x.iter().all(|v| v.is_finite()) {
      return Err(invalid(
        "expected one finite value for each fitted predictor",
      ));
    }
    if !(1..=8).contains(&self.chains)
      || !(12..=10_000).contains(&self.draws)
      || self.samples.len() != self.chains
      || self.samples.iter().any(|c| c.len() != self.draws)
      || self.command_name != "regress"
    {
      return Err(invalid("invalid retained sampler state"));
    }
    let mut rng = stream(
      self.seed,
      row
        .checked_add(8)
        .ok_or_else(|| invalid("invalid row index"))?,
    );
    let start = usize::from(self.include_intercept);
    let p = x.len() + start;
    self
      .samples
      .iter()
      .flatten()
      .map(|b| {
        if b.len() != p + 1 || !b[p].is_finite() || b[p] <= 0. {
          return Err(invalid("invalid retained Gaussian draw"));
        }
        let mu = if self.include_intercept { b[0] } else { 0. } + dot(x, &b[start..p]);
        let y = mu + rng.normal() * b[p];
        if !y.is_finite() {
          return Err(failed("posterior predictive response overflow"));
        }
        Ok(y)
      })
      .collect()
  }

  /// The predictive SD describes the pooled empirical distribution (ddof=0).
  /// The optional interval level is a percentage.
  pub fn predictive_summary(
    &self,
    row: usize,
    x: &[f64],
    level: Option<f64>,
  ) -> Result<BayesianPrediction, StatsError> {
    let mut values = self.predictive_draws(row, x)?;
    let center = mean(&values);
    let std = (sum(values.iter().map(|&v| (v - center).powi(2))) / values.len() as f64).sqrt();
    if !center.is_finite() || !std.is_finite() {
      return Err(failed("posterior predictive summary overflow"));
    }
    let interval = if let Some(level) = level {
      let tail = (100. - level) / 200.;
      if !(tail > 0. && tail < 0.5 && 1. - tail < 1.) {
        return Err(invalid(
          "requires a representable interval level between 0 and 100",
        ));
      }
      values.sort_unstable_by(f64::total_cmp);
      Some((quantile(&values, tail), quantile(&values, 1. - tail)))
    } else {
      None
    };
    Ok(BayesianPrediction {
      mean: center,
      std,
      interval,
    })
  }
}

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
    let index = row
      .checked_add(8)
      .ok_or_else(|| invalid("invalid row index"))?;
    let mut rng = stream(self.seed, index);
    self.values(x, Some(&mut rng))
  }

  /// Summarize posterior probabilities, without response simulation.
  pub fn probability_summary(
    &self,
    x: &[f64],
    level: Option<f64>,
  ) -> Result<BayesianPrediction, StatsError> {
    if self.command_name != "logit" {
      return Err(invalid("posterior probability prediction requires logit"));
    }
    summary(self.values(x, None)?, level)
  }

  fn values(&self, x: &[f64], mut rng: Option<&mut Variates>) -> Result<Vec<f64>, StatsError> {
    if x.len() != self.predictors.len() || !x.iter().all(|v| v.is_finite()) {
      return Err(invalid(
        "expected one finite value for each fitted predictor",
      ));
    }
    if !(1..=8).contains(&self.chains)
      || !(12..=10_000).contains(&self.draws)
      || self.samples.len() != self.chains
      || self.samples.iter().any(|c| c.len() != self.draws)
      || !matches!(self.command_name.as_str(), "regress" | "logit")
    {
      return Err(invalid("invalid retained sampler state"));
    }
    let gaussian = self.command_name == "regress";
    let start = usize::from(self.include_intercept);
    let p = x.len() + start;
    self
      .samples
      .iter()
      .flatten()
      .map(|b| {
        if b.len() != p + usize::from(gaussian) {
          return Err(invalid("invalid retained parameter dimensions"));
        }
        let mu = if self.include_intercept { b[0] } else { 0. } + dot(x, &b[start..p]);
        if !mu.is_finite() {
          return Err(failed("posterior prediction index overflow"));
        }
        let y = if gaussian {
          if !b[p].is_finite() || b[p] <= 0. {
            return Err(invalid("invalid retained Gaussian draw"));
          }
          let stream = rng
            .as_deref_mut()
            .ok_or_else(|| invalid("expected response simulation"))?;
          mu + stream.normal() * b[p]
        } else {
          let tail = (-mu.abs()).exp();
          let probability = if mu >= 0. {
            1. / (1. + tail)
          } else {
            tail / (1. + tail)
          };
          match rng.as_deref_mut() {
            Some(stream) => f64::from(u8::from(stream.uniform() < probability)),
            None => probability,
          }
        };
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
    summary(self.predictive_draws(row, x)?, level)
  }
}

fn summary(mut values: Vec<f64>, level: Option<f64>) -> Result<BayesianPrediction, StatsError> {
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

// SUR predictions for the two equations use the same two innovations at
// a given (row, chain, iteration). They can be requested in either order.
impl BayesMcmcResult {
  fn sur_values(
    &self,
    row: usize,
    equation: usize,
    x: f64,
    response: bool,
  ) -> Result<Vec<f64>, StatsError> {
    if self.command_name != "sureg"
      || self.sur.is_none()
      || equation >= 2
      || !x.is_finite()
      || !(1..=8).contains(&self.chains)
      || !(20..=100_000).contains(&self.draws)
      || self.chains * self.draws > 100_000
      || self.samples.len() != self.chains
      || self.samples.iter().any(|c| c.len() != self.draws)
    {
      return Err(invalid("invalid retained SUR state, equation or predictor"));
    }
    let index = row
      .checked_add(8)
      .ok_or_else(|| invalid("invalid row index"))?;
    let mut rng = stream(self.seed, index);
    let start = 2 * equation;
    self
      .samples
      .iter()
      .flatten()
      .map(|draw| {
        if draw.len() != 7 || draw.iter().any(|v| !v.is_finite()) {
          return Err(invalid("expected seven finite SUR parameters"));
        }
        let mut value = draw[start] + x * draw[start + 1];
        if response {
          let a = draw[4].sqrt();
          let b = draw[5] / a;
          let c = (draw[6] - b * b).sqrt();
          if !c.is_finite() || c <= 0. {
            return Err(invalid("posterior covariance is not positive definite"));
          }
          let z1 = rng.normal();
          let z2 = rng.normal();
          value += if equation == 0 {
            a * z1
          } else {
            b * z1 + c * z2
          };
        }
        if !value.is_finite() {
          return Err(failed("posterior SUR prediction overflow"));
        }
        Ok(value)
      })
      .collect()
  }

  /// Responses for a zero-based equation, chain first. The row index
  /// controls the common innovation stream for both members of a pair.
  pub fn sur_predictive_draws(
    &self,
    row: usize,
    equation: usize,
    x: f64,
  ) -> Result<Vec<f64>, StatsError> {
    self.sur_values(row, equation, x, true)
  }

  /// Equal-tail summary of the mean or of a new paired response.
  pub fn sur_summary(
    &self,
    row: usize,
    equation: usize,
    x: f64,
    response: bool,
    level: Option<f64>,
  ) -> Result<BayesianPrediction, StatsError> {
    summary(self.sur_values(row, equation, x, response)?, level)
  }
}

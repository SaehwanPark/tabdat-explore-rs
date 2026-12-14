use super::*;
use crate::panel_means::average;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Design {
  pub x: Vec<Vec<f64>>,
  pub y: Vec<f64>,
  pub centers: Vec<f64>,
  scales: Vec<f64>,
  pub intercept: bool,
  offset: f64,
  pub sigma_scale: Option<f64>,
  pub priors: Vec<NamedBayesPrior>,
  pub working: Vec<BayesPrior>,
}

impl BayesPrior {
  fn validate(self) -> Result<Self, StatsError> {
    match self {
      Self::Normal { mean, sd } if mean.is_finite() && sd.is_finite() && sd > 0. => Ok(self),
      Self::Uniform { lower, upper } if lower < upper && (upper - lower).is_finite() => Ok(self),
      _ => Err(invalid(
        "a prior needs a finite mean and positive SD or finite increasing bounds",
      )),
    }
  }
  /// Map a prior on the declared coefficient to a working coordinate.
  fn transform(self, shift: f64, factor: f64) -> Result<Self, StatsError> {
    match self {
      Self::Normal { mean, sd } => Self::Normal {
        mean: (mean - shift) * factor,
        sd: sd * factor,
      },
      Self::Uniform { lower, upper } => Self::Uniform {
        lower: (lower - shift) * factor,
        upper: (upper - shift) * factor,
      },
    }
    .validate()
  }
}

fn deviation(values: impl Iterator<Item = f64>, center: f64, n: usize) -> Result<f64, StatsError> {
  let result = (sum(values.map(|v| (v - center).powi(2))) / n as f64).sqrt();
  if !result.is_finite() || result <= 0. {
    return Err(invalid(
      "requires positive finite variation in each predictor and Gaussian outcome",
    ));
  }
  Ok(result)
}

impl Design {
  pub fn new(
    problem: &EstimationProblem,
    options: &BayesMcmcOptions,
    gaussian: bool,
  ) -> Result<Self, StatsError> {
    problem.validate()?;
    let names = &problem.predictor_names;
    let n = problem.observation_count();
    let p = problem.parameter_count();
    let intercept = problem.include_intercept;
    if names.is_empty() || n <= p || n > 100_000 || p > 24 || n * p * p > 20_000_000 {
      return Err(invalid(
        "requires predictors, N>P, N<=100000, P<=24 and N*P²<=20000000",
      ));
    }
    if problem.weights.is_some()
      || problem
        .sample
        .as_ref()
        .is_some_and(|s| s.weights.is_some() || s.cluster_groups.is_some())
    {
      return Err(invalid("weights and cluster keys are unsupported"));
    }
    if names.iter().collect::<BTreeSet<_>>().len() != names.len()
      || names.contains(&problem.outcome)
      || names
        .iter()
        .any(|name| name.eq_ignore_ascii_case("intercept") || name.eq_ignore_ascii_case("sigma"))
    {
      return Err(invalid(
        "predictors must be distinct from each other, the outcome, Intercept and sigma",
      ));
    }
    let mut supplied = BTreeMap::new();
    for (name, prior) in &options.priors {
      let key = if name.eq_ignore_ascii_case("intercept") {
        "Intercept"
      } else {
        name.as_str()
      };
      if supplied.insert(key, prior.validate()?).is_some() {
        return Err(invalid("duplicate coefficient prior"));
      }
    }
    let (ybar, sy) = if gaussian {
      let ybar = average(problem.response.iter().copied())?;
      (ybar, deviation(problem.response.iter().copied(), ybar, n)?)
    } else {
      (0., 1.)
    };
    let x = &problem.design_matrix;
    let mut centers = Vec::with_capacity(names.len());
    let mut scales = Vec::with_capacity(names.len());
    let mut priors = Vec::with_capacity(p);
    let mut working = Vec::with_capacity(p);
    let mut intercept_sd = 2.5 * sy;
    for (j, name) in names.iter().enumerate() {
      let m = average(x.iter().map(|row| row[j]))?;
      let s = deviation(x.iter().map(|row| row[j]), m, n)?;
      centers.push(if intercept { m } else { 0. });
      scales.push(s);
      let request = supplied.remove(name.as_str());
      let default_sd = if gaussian { 2.5 * sy / s } else { 1. / s };
      let prior = request
        .unwrap_or(BayesPrior::Normal {
          mean: 0.,
          sd: default_sd,
        })
        .validate()?;
      // Bambi's intercept adjustment includes only the automatically
      // scaled common terms. A custom slope prior is already in user units.
      if intercept && request.is_none() && gaussian {
        intercept_sd = intercept_sd.hypot(m * default_sd);
      }
      priors.push(NamedBayesPrior {
        name: name.clone(),
        prior,
        supplied: request.is_some(),
      });
      working.push(prior.transform(0., s / sy)?);
    }
    let offset = if intercept { ybar } else { 0. };
    if intercept {
      let request = supplied.remove("Intercept");
      let prior = request
        .unwrap_or(BayesPrior::Normal {
          mean: ybar,
          sd: if gaussian { intercept_sd } else { 1.5 },
        })
        .validate()?;
      priors.insert(
        0,
        NamedBayesPrior {
          name: "Intercept".into(),
          prior,
          supplied: request.is_some(),
        },
      );
      working.insert(0, prior.transform(offset, 1. / sy)?);
    }
    if !supplied.is_empty() {
      return Err(invalid(
        "prior must name a fitted slope or included Intercept",
      ));
    }
    let x = x
      .iter()
      .map(|row| {
        intercept
          .then_some(1.)
          .into_iter()
          .chain(
            row
              .iter()
              .zip(&centers)
              .zip(&scales)
              .map(|((v, m), s)| (v - m) / s),
          )
          .collect::<Vec<_>>()
      })
      .collect::<Vec<_>>();
    let y = problem
      .response
      .iter()
      .map(|v| (v - offset) / sy)
      .collect::<Vec<_>>();
    if x.iter().flatten().chain(&y).any(|v| !v.is_finite()) {
      return Err(invalid("unable to scale model variables"));
    }
    Ok(Self {
      x,
      y,
      centers,
      scales,
      intercept,
      offset,
      sigma_scale: gaussian.then_some(sy),
      priors,
      working,
    })
  }

  pub fn original(&self, b: &[f64], sigma: Option<f64>) -> Result<Vec<f64>, StatsError> {
    let sy = self.sigma_scale.unwrap_or(1.);
    let start = usize::from(self.intercept);
    let mut result = Vec::with_capacity(b.len() + usize::from(sigma.is_some()));
    if self.intercept {
      result.push(self.offset + sy * b[0]);
    }
    result.extend(
      b[start..]
        .iter()
        .zip(&self.scales)
        .map(|(v, s)| v * (sy / s)),
    );
    if self.intercept {
      result[0] -= dot(&self.centers, &result[1..]);
    }
    if let Some(s) = sigma {
      result.push(s * sy);
    }
    if result.iter().any(|v| !v.is_finite()) || sigma.is_some_and(|s| s * sy <= 0.) {
      return Err(failed("posterior coefficient transformation overflowed"));
    }
    Ok(result)
  }
}

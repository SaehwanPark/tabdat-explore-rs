//! Pointwise uncertainty in a fitted linear predictor, holding current X fixed.
//! Use the fit's covariance and reference distribution. Counts use normal
//! limits and linear models can use t inference with retained degrees of freedom.
//! No future outcome or first-stage disturbance is drawn.
use crate::matrix::{add_compensated, student_t_quantile};
use crate::{PostEstimationModel, StatsError};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearIndexPrediction {
  pub estimate: f64,
  pub standard_error: f64,
  pub interval: Option<(f64, f64)>,
}

impl LinearIndexPrediction {
  /// Map a log-mean estimate, its delta SE and optional link limits to
  /// the positive mean scale. Never publish a clipped infinite endpoint.
  pub fn exp_mean(self) -> Result<Self, StatsError> {
    let exp = |x: f64| {
      let mean = x.exp();
      if mean > 0. && mean.is_finite() {
        Ok(mean)
      } else {
        Err(failed(
          "log-link mean or interval endpoint outside the representable range",
        ))
      }
    };
    let estimate = exp(self.estimate)?;
    let standard_error = self.standard_error * estimate;
    if !(standard_error.is_finite() && standard_error >= 0.) {
      return Err(failed("invalid log-link mean standard error"));
    }
    let interval = if let Some((lo, hi)) = self.interval {
      Some((exp(lo)?, exp(hi)?))
    } else {
      None
    };
    Ok(Self {
      estimate,
      standard_error,
      interval,
    })
  }
}

#[derive(Debug, Clone)]
pub struct LinearIndexInference {
  coefficients: Vec<f64>,
  standard_deviations: Vec<f64>,
  correlations: Vec<Vec<f64>>,
  critical_value: Option<f64>,
}

fn failed(reason: &str) -> StatsError {
  StatsError::EstimationFailed(format!("linear prediction: {reason}"))
}

impl LinearIndexInference {
  /// Prepare once per request. Use a lower-tail probability so levels close to
  /// 100 do not round the corresponding upper probability to one.
  pub fn new(model: PostEstimationModel, level: Option<f64>) -> Result<Self, StatsError> {
    if model.parameter_names.len() != model.parameters.len()
      || model.parameter_names != model.covariance.parameter_names
    {
      return Err(StatsError::DimensionMismatch(
        "linear prediction requires aligned coefficients and covariance".into(),
      ));
    }
    Self::from_parts(
      model.parameters,
      model.covariance.matrix,
      model.degrees_of_freedom,
      level,
    )
  }

  pub(crate) fn from_parts(
    parameters: Vec<f64>,
    mut matrix: Vec<Vec<f64>>,
    degrees_of_freedom: usize,
    level: Option<f64>,
  ) -> Result<Self, StatsError> {
    let k = parameters.len();
    if k == 0 || matrix.len() != k || matrix.iter().any(|r| r.len() != k) {
      return Err(StatsError::DimensionMismatch(
        "linear prediction requires aligned coefficients and covariance".into(),
      ));
    }
    if parameters.iter().any(|b| !b.is_finite()) || matrix.iter().flatten().any(|v| !v.is_finite())
    {
      return Err(failed("nonfinite coefficient or covariance"));
    }
    let critical_value = if let Some(level) = level {
      let tail = (100. - level) / 200.;
      if !(0. < tail && tail < 0.5) || degrees_of_freedom == 0 {
        return Err(StatsError::InvalidEstimation(
          "linear intervals require 0 < level < 100 and positive inference degrees of freedom"
            .into(),
        ));
      }
      let critical = -student_t_quantile(tail, degrees_of_freedom as f64);
      if !critical.is_finite() || critical <= 0. {
        return Err(failed("unrepresentable Student-t critical value"));
      }
      Some(critical)
    } else {
      None
    };

    // Normalize each coefficient separately: a single maximum for the whole
    // matrix can erase the contribution of a regressor in very different units.
    let sd: Vec<_> = (0..k).map(|j| matrix[j][j].sqrt()).collect();
    if sd.iter().any(|s| !s.is_finite()) {
      return Err(failed("negative coefficient variance"));
    }
    for (i, row) in matrix.iter_mut().enumerate() {
      for (j, v) in row.iter_mut().enumerate() {
        if *v == 0. {
          continue;
        }
        if i == j {
          *v = 1.0;
          continue;
        }
        // Divide by the smaller SD first to avoid underflow when units differ.
        let r = (*v / sd[i].min(sd[j])) / sd[i].max(sd[j]);
        if !r.is_finite() || r.abs() > 1. + 1e-10 {
          return Err(failed("invalid coefficient covariance"));
        }
        *v = r.clamp(-1., 1.);
      }
    }
    Ok(Self {
      coefficients: parameters,
      standard_deviations: sd,
      correlations: matrix,
      critical_value,
    })
  }

  /// Prepare pointwise normal inference for a fitted Poisson or NB2 log
  /// mean. NB2's joint parameter order ends in log dispersion. Its derivative
  /// in x'b is zero, so retain the beta block of the full joint covariance.
  pub fn count_log_mean(
    law: crate::CountProbabilityLaw,
    coefficients: &[crate::PoissonEstimate],
    covariance: &[Vec<f64>],
    level: Option<f64>,
  ) -> Result<Self, StatsError> {
    let k = coefficients.len();
    let p = match law {
      crate::CountProbabilityLaw::Poisson => k,
      crate::CountProbabilityLaw::Nb2 { alpha } if alpha.is_finite() && alpha > 0. => k + 1,
      _ => return Err(failed("NB2 requires positive finite dispersion")),
    };
    if k == 0
      || covariance.len() != p
      || covariance
        .iter()
        .any(|r| r.len() != p || r.iter().any(|x| !x.is_finite()))
    {
      return Err(failed(
        "count parameters require an aligned full covariance",
      ));
    }
    let beta = coefficients.iter().map(|b| b.value).collect();
    let matrix = covariance[..k]
      .iter()
      .map(|row| row[..k].to_vec())
      .collect();
    Self::normal(beta, matrix, level)
  }

  pub(crate) fn normal(
    parameters: Vec<f64>,
    covariance: Vec<Vec<f64>>,
    level: Option<f64>,
  ) -> Result<Self, StatsError> {
    let mut result = Self::from_parts(parameters, covariance, 0, None)?;
    if let Some(level) = level {
      let tail = (100. - level) / 200.;
      if !(0. < tail && tail < 0.5) {
        return Err(failed("normal intervals require 0 < level < 100"));
      }
      let critical = -crate::normal_quantile(tail);
      if !critical.is_finite() || critical <= 0. {
        return Err(failed("unrepresentable normal critical value"));
      }
      result.critical_value = Some(critical);
    }
    Ok(result)
  }

  /// A nonlinear contrast supplies its own center and gradient. The covariance
  /// of the identified choice coefficients must be symmetric positive definite.
  pub(crate) fn normal_delta(
    k: usize,
    covariance: &[Vec<f64>],
    level: Option<f64>,
  ) -> Result<Self, StatsError> {
    let fit = Self::normal(vec![0.; k], covariance.to_vec(), level)?;
    let r = &fit.correlations;
    for (i, row) in r.iter().enumerate() {
      if (0..i).any(|j| (row[j] - r[j][i]).abs() > 1e-10) {
        return Err(failed("asymmetric choice covariance"));
      }
    }
    crate::matrix::scaled_cholesky(r, "choice covariance")?;
    Ok(fit)
  }

  /// The design includes an initial one if and only if the fit has a constant.
  pub fn predict(&self, design: &[f64]) -> Result<LinearIndexPrediction, StatsError> {
    self.predict_with_offset(design, 0.)
  }

  /// A fixed log offset enters the center of the interval only. Its value
  /// may also appear separately as an ordinary estimated regressor.
  pub fn predict_with_offset(
    &self,
    design: &[f64],
    offset: f64,
  ) -> Result<LinearIndexPrediction, StatsError> {
    if !offset.is_finite() {
      return Err(failed("nonfinite fixed offset"));
    }
    if design.len() != self.coefficients.len() {
      return Err(StatsError::DimensionMismatch(
        "linear prediction design width differs from fit".into(),
      ));
    }
    let (mut estimate, mut correction) = (offset, 0.);
    let mut products = Vec::with_capacity(design.len());
    let mut scale = 0.0_f64;
    for ((&x, &beta), &sd) in design
      .iter()
      .zip(&self.coefficients)
      .zip(&self.standard_deviations)
    {
      let u = x * sd;
      add_compensated(&mut estimate, &mut correction, x * beta);
      if !estimate.is_finite() || !u.is_finite() {
        return Err(failed("nonfinite design or unrepresentable index"));
      }
      products.push(u);
      scale = scale.max(u.abs());
    }
    let mut standard_error = 0.;
    if scale > 0. {
      for x in &mut products {
        *x /= scale;
      }
      let (mut var, mut correction, mut magnitude) = (0., 0., 0.);
      for (&a, row) in products.iter().zip(&self.correlations) {
        for (&b, &r) in products.iter().zip(row) {
          let term = a * r * b;
          add_compensated(&mut var, &mut correction, term);
          magnitude += term.abs();
        }
      }
      if var < -64. * f64::EPSILON * magnitude {
        return Err(failed("negative linear predictor variance"));
      }
      standard_error = scale * var.max(0.).sqrt();
      if !standard_error.is_finite() {
        return Err(failed("unrepresentable standard error"));
      }
    }
    let interval = if let Some(t) = self.critical_value {
      let half = t * standard_error;
      let (lo, hi) = (estimate - half, estimate + half);
      if !lo.is_finite() || !hi.is_finite() {
        return Err(failed("unrepresentable confidence endpoint"));
      }
      Some((lo, hi))
    } else {
      None
    };
    Ok(LinearIndexPrediction {
      estimate,
      standard_error,
      interval,
    })
  }
}

//! Copy grouped Poisson inference from a retained fit, never from current data.
use super::*;
use tabdat_stats::{CoefficientEstimate, EstimationSample, LogitEstimate};

struct Fit<'a> {
  outcome: &'a str,
  predictors: &'a [String],
  entity: &'a str,
  n: usize,
  groups: usize,
  group_sizes: (usize, usize),
  zero_count: usize,
  count_sum: f64,
  sample: &'a EstimationSample,
  beta: &'a [LogitEstimate],
  joint: Option<(&'a LogitEstimate, &'a [String])>,
  matrix: &'a [Vec<f64>],
  log_likelihood: Option<f64>,
  details: PanelPoissonDetails,
}

fn invalid() -> RuntimeError {
  failure("panel Poisson sample, design or inference is inconsistent; refit before storing")
}

fn close(x: f64, y: f64) -> bool {
  x.is_finite() && y.is_finite() && (x - y).abs() <= 1e-10 * x.abs().max(y.abs())
}

fn validate_inference(
  coefficients: &[&LogitEstimate],
  matrix: &[Vec<f64>],
) -> Result<(), RuntimeError> {
  let k = coefficients.len();
  if matrix.len() != k || matrix.iter().any(|row| row.len() != k) {
    return Err(invalid());
  }
  for (i, c) in coefficients.iter().enumerate() {
    if c.standard_error <= 0.0
      || !close(c.standard_error, matrix[i][i].sqrt())
      || !close(c.statistic, c.value / c.standard_error)
      || !(0.0..=1.0).contains(&c.p_value)
    {
      return Err(invalid());
    }
    for j in 0..i {
      let x = matrix[i][j];
      let y = matrix[j][i];
      let scale = c.standard_error * coefficients[j].standard_error;
      if !x.is_finite()
        || !y.is_finite()
        || (x - y).abs() > 1e-10 * scale
        || x.abs() > (1.0 + 1e-10) * scale
      {
        return Err(invalid());
      }
    }
  }
  Ok(())
}

fn selected<'a>(
  state: &'a EstimationState,
  selection: Option<GaussianGeeReportCovariance>,
) -> Result<Fit<'a>, RuntimeError> {
  Ok(match state {
    EstimationState::ConditionalPoisson(state) => {
      let r = &state.result;
      if r
        .observation_count
        .checked_add(r.zero_total_observation_count)
        != Some(r.joint_finite_observation_count)
        || r.group_count.checked_add(r.zero_total_group_count) != Some(r.candidate_group_count)
        || r.joint_finite_observation_count > r.sample.total_observations
        || r.zero_total_observation_count < r.zero_total_group_count
        || (r.zero_total_group_count == 0) != (r.zero_total_observation_count == 0)
        || r.count_sum < r.group_count as f64
        || !r.null_conditional_log_likelihood.is_finite()
      {
        return Err(invalid());
      }
      Fit {
        outcome: &r.outcome,
        predictors: &r.predictor_names,
        entity: &r.entity_variable,
        n: r.observation_count,
        groups: r.group_count,
        group_sizes: (r.minimum_group_size, r.maximum_group_size),
        zero_count: r.zero_count,
        count_sum: r.count_sum,
        sample: &r.sample,
        beta: &r.coefficients,
        joint: None,
        matrix: &r.covariance,
        log_likelihood: Some(r.conditional_log_likelihood),
        details: PanelPoissonDetails::ConditionalFe {
          joint_finite_observation_count: r.joint_finite_observation_count,
          candidate_group_count: r.candidate_group_count,
          zero_total_group_count: r.zero_total_group_count,
          zero_total_observation_count: r.zero_total_observation_count,
          null_conditional_log_likelihood: r.null_conditional_log_likelihood,
        },
      }
    }
    EstimationState::GammaPoisson(r) => {
      if r.ln_alpha.name != "lnalpha"
        || r.alpha <= 0.0
        || !close(r.alpha, r.ln_alpha.value.exp())
        || !close(r.alpha_standard_error, r.alpha * r.ln_alpha.standard_error)
        || r.zero_total_group_count >= r.group_count
        || r.zero_total_group_count > r.zero_count
      {
        return Err(invalid());
      }
      Fit {
        outcome: &r.outcome,
        predictors: &r.predictor_names,
        entity: &r.entity_variable,
        n: r.observation_count,
        groups: r.group_count,
        group_sizes: (r.minimum_group_size, r.maximum_group_size),
        zero_count: r.zero_count,
        count_sum: r.count_sum,
        sample: &r.sample,
        beta: &r.coefficients,
        joint: Some((&r.ln_alpha, &r.covariance_parameter_names)),
        matrix: &r.covariance,
        log_likelihood: Some(r.log_likelihood),
        details: PanelPoissonDetails::SharedGammaRe {
          zero_total_group_count: r.zero_total_group_count,
          alpha: r.alpha,
          alpha_standard_error: r.alpha_standard_error,
        },
      }
    }
    EstimationState::NormalPoisson(r) => {
      if r.ln_variance.name != "lnsigma2"
        || r.sigma <= 0.0
        || !close(r.sigma, (0.5 * r.ln_variance.value).exp())
        || !close(
          r.sigma_standard_error,
          0.5 * r.sigma * r.ln_variance.standard_error,
        )
        || !r.max_relative_quadrature_difference.is_finite()
        || r.max_relative_quadrature_difference < 0.0
        || r.zero_total_group_count >= r.group_count
        || r.zero_total_group_count > r.zero_count
      {
        return Err(invalid());
      }
      Fit {
        outcome: &r.outcome,
        predictors: &r.predictor_names,
        entity: &r.entity_variable,
        n: r.observation_count,
        groups: r.group_count,
        group_sizes: (r.minimum_group_size, r.maximum_group_size),
        zero_count: r.zero_count,
        count_sum: r.count_sum,
        sample: &r.sample,
        beta: &r.coefficients,
        joint: Some((&r.ln_variance, &r.covariance_parameter_names)),
        matrix: &r.covariance,
        log_likelihood: Some(r.log_likelihood),
        details: PanelPoissonDetails::NormalInterceptRe {
          zero_total_group_count: r.zero_total_group_count,
          sigma: r.sigma,
          sigma_standard_error: r.sigma_standard_error,
          max_relative_quadrature_difference: r.max_relative_quadrature_difference,
        },
      }
    }
    EstimationState::PoissonGee(r) => {
      let inference = match selection {
        Some(GaussianGeeReportCovariance::Working) => &r.working,
        Some(GaussianGeeReportCovariance::Sandwich) => &r.sandwich,
        None => return Err(failure("Poisson GEE requires covariance(working|sandwich)")),
      };
      if r.group_size < 2
        || r.group_count < 2
        || !r.rho.is_finite()
        || r.rho >= 1.0
        || 1.0 + (r.group_size - 1) as f64 * r.rho <= 0.0
        || r.working_scale != 1.0
        || !r.pearson_normalizer.is_finite()
        || r.pearson_normalizer <= 0.0
        || !close(
          r.sandwich_correction,
          r.group_count as f64 / (r.group_count - 1) as f64,
        )
        || r.zero_total_group_count >= r.group_count
        || r
          .zero_total_group_count
          .checked_mul(r.group_size)
          .is_none_or(|z| z > r.zero_count)
        || r
          .working
          .coefficients
          .iter()
          .map(|c| (&c.name, c.value))
          .ne(r.sandwich.coefficients.iter().map(|c| (&c.name, c.value)))
      {
        return Err(invalid());
      }
      Fit {
        outcome: &r.outcome,
        predictors: &r.predictor_names,
        entity: &r.entity_variable,
        n: r.observation_count,
        groups: r.group_count,
        group_sizes: (r.group_size, r.group_size),
        zero_count: r.zero_count,
        count_sum: r.count_sum,
        sample: &r.sample,
        beta: &inference.coefficients,
        joint: None,
        matrix: &inference.covariance,
        log_likelihood: None,
        details: PanelPoissonDetails::ExchangeableGee {
          zero_total_group_count: r.zero_total_group_count,
          group_size: r.group_size,
          rho: r.rho,
          working_scale: r.working_scale,
          pearson_normalizer: r.pearson_normalizer,
        },
      }
    }
    _ => return Err(invalid()),
  })
}

pub(super) fn snapshot(
  name: &str,
  state: &EstimationState,
  selection: Option<GaussianGeeReportCovariance>,
) -> Result<EstimateSnapshot, RuntimeError> {
  let fit = selected(state, selection)?;
  let clustered = matches!(selection, Some(GaussianGeeReportCovariance::Sandwich));
  let (estimator, intercept, covariance, likelihood) = match fit.details {
    PanelPoissonDetails::ConditionalFe { .. } => (
      "conditional_poisson_fe",
      "no_common_intercept_conditioned_group_totals",
      "inverse_conditional_information",
      Some("conditional_multinomial_given_selected_group_totals"),
    ),
    PanelPoissonDetails::SharedGammaRe { .. } => (
      "shared_gamma_poisson_re",
      "population_log_mean_mean_one_gamma",
      "inverse_full_joint_observed_information",
      Some("integrated_shared_mean_one_gamma_poisson"),
    ),
    PanelPoissonDetails::NormalInterceptRe { .. } => (
      "normal_random_intercept_poisson_re",
      "conditional_log_mean_at_zero_normal_effect",
      "inverse_full_joint_observed_information",
      Some("integrated_mean_zero_gaussian_log_effect_poisson"),
    ),
    PanelPoissonDetails::ExchangeableGee { .. } => (
      "poisson_log_exchangeable_gee",
      "population_log_mean",
      if clustered {
        "group_scores_G_over_G_minus_1"
      } else {
        "inverse_gee_bread_fixed_scale1"
      },
      None,
    ),
  };
  let include_intercept = !matches!(fit.details, PanelPoissonDetails::ConditionalFe { .. });
  let mut sizes = BTreeMap::new();
  for key in fit.sample.cluster_groups.as_ref().ok_or_else(invalid)? {
    *sizes.entry(key).or_insert(0usize) += 1;
  }
  let terms: Vec<_> = fit.beta.iter().chain(fit.joint.map(|(c, _)| c)).collect();
  if fit.outcome.is_empty()
    || fit.entity.is_empty()
    || fit.groups <= terms.len()
    || fit.n <= fit.zero_count
    || !fit.count_sum.is_finite()
    || fit.count_sum < (fit.n - fit.zero_count) as f64
    || fit.count_sum.fract() != 0.0
    || fit.log_likelihood.is_some_and(|v| !v.is_finite())
    || sizes.values().copied().min() != Some(fit.group_sizes.0)
    || sizes.values().copied().max() != Some(fit.group_sizes.1)
    || fit.beta.iter().map(|c| c.name.as_str()).ne(
      include_intercept
        .then_some("_cons")
        .into_iter()
        .chain(fit.predictors.iter().map(String::as_str)),
    )
    || fit
      .joint
      .is_some_and(|(_, names)| names.iter().ne(terms.iter().map(|c| &c.name)))
  {
    return Err(invalid());
  }
  validate_inference(&terms, fit.matrix)?;
  let coefficients: Vec<_> = terms
    .iter()
    .enumerate()
    .map(|(i, c)| CoefficientEstimate {
      name: if i == 0 && include_intercept {
        "intercept".into()
      } else {
        c.name.clone()
      },
      value: c.value,
      standard_error: Some(c.standard_error),
      statistic: Some(c.statistic),
      p_value: Some(c.p_value),
    })
    .collect();
  Ok(EstimateSnapshot {
    name: name.into(),
    estimator: estimator.into(),
    outcome: fit.outcome.into(),
    panel: Some(PanelEstimateProvenance {
      entity_variable: fit.entity.into(),
      time_variable: None,
      group_count: fit.groups,
      intercept_convention: intercept.into(),
    }),
    panel_poisson: Some(fit.details),
    linear_specification: None,
    linear_design_terms: Vec::new(),
    nls_model: None,
    nls_centered_r_squared: None,
    nls_covariance_correction: None,
    poisson_offset_variable: None,
    poisson_offset_coefficient: None,
    poisson_exposure_variable: None,
    poisson_exposure_coefficient: None,
    poisson_null_log_likelihood: None,
    poisson_null_model: None,
    poisson_covariance_correction: Some(if clustered {
      fit.groups as f64 / (fit.groups - 1) as f64
    } else {
      1.0
    }),
    poisson_mcfadden_r_squared: None,
    poisson_zero_count: Some(fit.zero_count),
    poisson_count_sum: Some(fit.count_sum),
    nb2: None,
    predictors: fit.predictors.to_vec(),
    include_intercept,
    covariance: covariance.into(),
    cluster_variable: clustered.then(|| fit.entity.to_owned()),
    cluster_count: clustered.then_some(fit.groups),
    covariance_parameter_names: coefficients.iter().map(|c| c.name.clone()).collect(),
    covariance_matrix: fit.matrix.to_vec(),
    coefficients,
    observation_count: fit.n,
    event_count: None,
    sample: fit.sample.clone(),
    reference_distribution: "asymptotic_standard_normal".into(),
    inference_degrees_of_freedom: None,
    log_likelihood: fit.log_likelihood,
    log_likelihood_convention: likelihood.map(String::from),
    r_squared: None,
    mcfadden_r_squared: None,
    root_mse: None,
    df_residual: None,
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use tabdat_language::parse_command;

  fn command(session: &mut Session, text: &str) -> ExecutionResult {
    session.execute(parse_command(text).unwrap()).unwrap()
  }

  fn session() -> Session {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
      .join("../../tests/fixtures/mma23_conditional_fe/predictions.csv");
    let mut s = Session::new();
    command(&mut s, &format!("use \"{}\"", path.display()));
    s
  }

  #[test]
  fn malformed_panel_poisson_reports_preserve_active_fit_and_registry() {
    let mut s = session();
    for (model, fit, changes) in [
      ("fe", "xtpoisson pat logr, fe id(id)", 6),
      ("gamma", "xtpoisson pat logr, re id(id)", 7),
      (
        "normal",
        "xtpoisson pat logr, re id(id) distribution(normal)",
        5,
      ),
      (
        "gee",
        "xtgee pat logr, family(poisson) link(log) corr(exchangeable) id(id)",
        6,
      ),
    ] {
      command(&mut s, fit);
      let selection = if model == "gee" {
        ", covariance(sandwich)"
      } else {
        ""
      };
      command(&mut s, &format!("estimates store {model}{selection}"));
      let original = s.estimation.clone().unwrap();
      for i in 0..changes {
        let mut invalid = original.clone();
        match &mut invalid {
          EstimationState::ConditionalPoisson(state) => {
            let r = &mut state.result;
            match i {
              0 => r.zero_total_group_count += 1,
              1 => r.zero_total_observation_count += 1,
              2 => r.sample.retained_indices[0] = r.sample.retained_indices[1],
              3 => r.conditional_log_likelihood = f64::INFINITY,
              4 => r.sample.weights = Some(vec![1.0; r.observation_count]),
              _ => r.coefficients[0].name = "wrong".into(),
            }
          }
          EstimationState::GammaPoisson(r) => match i {
            0 => r.alpha *= 1.5,
            1 => r.covariance_parameter_names.swap(0, 1),
            2 => r.covariance[0][2] += 0.1,
            3 => r.ln_alpha.standard_error *= 2.0,
            4 => r.coefficients[0].name = "intercept".into(),
            5 => r.sample.cluster_groups = None,
            _ => r.covariance[0].clear(),
          },
          EstimationState::NormalPoisson(r) => match i {
            0 => r.sigma *= 1.5,
            1 => r.sample.dropped_observations += 1,
            2 => r.ln_variance.p_value = -0.1,
            3 => r.covariance[0][0] = -1.0,
            _ => r.ln_variance.name = "lnalpha".into(),
          },
          EstimationState::PoissonGee(r) => match i {
            0 => r.group_size += 1,
            1 => r.sandwich_correction = 1.0,
            2 => r.working.coefficients[0].value += 1.0,
            3 => r.rho = 1.0,
            4 => r.working_scale = 2.0,
            _ => r.sandwich.coefficients[0].statistic += 1.0,
          },
          _ => panic!("wrong estimator"),
        }
        s.estimation = Some(invalid);
        let before = s.state();
        let store = parse_command(&format!("estimates store bad{selection}")).unwrap();
        assert!(
          matches!(s.execute(store), Err(RuntimeError::EstimatesFailed { .. })),
          "{model} {i}"
        );
        assert_eq!(s.state(), before);
      }
    }
    assert_eq!(s.stored_estimates.len(), 4);
  }

  #[test]
  fn panel_poisson_registry_retains_samples_and_works_without_current_data() {
    let mut s = session();
    for text in [
      "xtpoisson pat logr, fe id(id)",
      "estimates store fe",
      "xtpoisson pat logr, re id(id)",
      "estimates store gamma",
      "xtpoisson pat logr, re distribution(normal) id(id)",
      "estimates store normal",
      "xtgee pat logr, family(poisson) link(log) corr(exchangeable) id(id)",
      "estimates store work, covariance(working)",
      "estimates store robust, covariance(sandwich)",
    ] {
      command(&mut s, text);
    }
    let before = s.state();
    let request = "estimates table fe gamma normal work robust";
    let table = command(&mut s, request);
    assert_eq!(s.state(), before);
    let ExecutionResult::EstimateTable(ref t) = table else {
      panic!("expected table")
    };
    assert_eq!(
      t.parameter_names,
      ["logr", "intercept", "lnalpha", "lnsigma2"]
    );
    assert_eq!(t.models[0].sample.retained_indices.len(), 50);
    assert!(
      t.models[1..]
        .iter()
        .all(|m| m.sample.retained_indices == (0..60).collect::<Vec<_>>())
    );
    assert_eq!(
      t.models[3].coefficients[0].value,
      t.models[4].coefficients[0].value
    );
    assert_ne!(t.models[3].covariance_matrix, t.models[4].covariance_matrix);
    assert_eq!(t.models[4].poisson_covariance_correction, Some(12.0 / 11.0));
    let mut empty = Session::new();
    empty.stored_estimates = s.stored_estimates;
    assert_eq!(command(&mut empty, request), table);
  }
}

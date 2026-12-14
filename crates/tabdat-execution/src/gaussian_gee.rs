use crate::regress_design::{RegressTerm, parse_regress_terms};
use crate::*;

fn error(message: impl Into<String>) -> RuntimeError {
  RuntimeError::XtGeeFailed {
    message: message.into(),
  }
}

fn select_gee_sandwich(
  command: &XtGeeCommand,
  sandwich: &mut tabdat_stats::GaussianGeeInference,
  groups: usize,
) -> Result<(), RuntimeError> {
  if command.adjusted_sandwich {
    *sandwich = sandwich
      .with_group_adjustment(groups)
      .map_err(|e| error(e.to_string()))?;
  }
  Ok(())
}

// Preserve the paired refits in their original order. Only an explicit
// table write needs the column-major copy used by the DuckDB appender.
fn gee_draws(
  rows: &[Vec<f64>],
  k: usize,
  observation_counts: Vec<usize>,
) -> Result<tabdat_stats::BootstrapCoefficientDraws, RuntimeError> {
  if rows.len() != observation_counts.len() || rows.iter().any(|row| row.len() != k) {
    return Err(RuntimeError::BootstrapFailed(
      "unaligned GEE coefficient draws".into(),
    ));
  }
  let columns = (0..k)
    .map(|j| rows.iter().map(|row| row[j]).collect())
    .collect();
  Ok(tabdat_stats::BootstrapCoefficientDraws {
    columns,
    observation_counts,
  })
}

/// Common view of the paired covariance blocks in a retained marginal fit.
#[derive(Clone, Copy)]
pub(crate) struct GeeFit<'a> {
  pub predictors: &'a [String],
  pub log_link: bool,
  pub inference: Result<&'a tabdat_stats::GaussianGeeInference, &'static str>,
}

impl Session {
  pub(crate) fn gee_fit(&self) -> Option<GeeFit<'_>> {
    use tabdat_stats::GeeCovariance;
    let (predictors, log_link, choice, working, sandwich) = match self.estimation.as_ref()? {
      EstimationState::GaussianGee(r) => (
        &r.predictor_names,
        false,
        r.postestimation_covariance,
        &r.working,
        &r.sandwich,
      ),
      EstimationState::GaussianLogGee(model) => {
        let r = &model.fit;
        (
          &r.predictor_names,
          true,
          r.postestimation_covariance,
          &r.working,
          &r.sandwich,
        )
      }
      EstimationState::GaussianGeeAr1(model) => {
        let r = &model.fit;
        (
          &r.predictor_names,
          false,
          r.postestimation_covariance,
          &r.working,
          &r.sandwich,
        )
      }
      EstimationState::GaussianGeeUnstructured(r) => (
        &r.predictor_names,
        false,
        r.postestimation_covariance,
        &r.working,
        &r.sandwich,
      ),
      EstimationState::PoissonGee(r) => (
        &r.predictor_names,
        true,
        r.postestimation_covariance,
        &r.working,
        &r.sandwich,
      ),
      _ => return None,
    };
    let inference = match choice {
      Some(GeeCovariance::Working) => Ok(working),
      Some(GeeCovariance::Sandwich) => Ok(sandwich),
      None => {
        Err("refit xtgee with covariance(working) or covariance(sandwich) for postestimation")
      }
    };
    Some(GeeFit {
      predictors,
      log_link,
      inference,
    })
  }

  pub(crate) fn prepare_gee_problem(
    &self,
    command: &XtGeeCommand,
  ) -> Result<tabdat_stats::EstimationProblem, RuntimeError> {
    let k = command.predictors.len() + 1;
    if !(2..=33).contains(&k) {
      return Err(error("requires1..32 numeric predictors"));
    }
    if parse_regress_terms(&command.predictors)
      .map_err(|e| error(e.to_string()))?
      .iter()
      .any(|term| !matches!(term, RegressTerm::Continuous { .. }))
    {
      return Err(error(
        "requires numeric predictors without factors or interactions",
      ));
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "xtgee" })?;
    let group = dataset
      .columns
      .iter()
      .find(|c| c.name == command.entity_variable)
      .ok_or_else(|| error("unknown group variable"))?;
    if !is_numeric_data_type(&group.data_type)
      && !matches!(group.data_type.as_str(), "VARCHAR" | "BOOLEAN")
    {
      return Err(error("group variable must be numeric, text or boolean"));
    }
    // Bound all candidate rows/groups before materializing the joint-finite design.
    let mut rows = 0usize;
    let mut groups = BTreeSet::new();
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      quote_identifier(&command.entity_variable)
    );
    self
      .backend
      .as_ref()
      .ok_or_else(|| error("data backend unavailable"))?
      .visit_rows(
        &query,
        |row| {
          rows += 1;
          if rows > 40000 || rows.saturating_mul(k * k) > 20_000_000 {
            return Err(error(
              "candidate rows<=40000 and rows*K^2<=20000000 required",
            ));
          }
          let key = cluster_key(row.cell(0).map_err(|_| error("could not read group key"))?)
            .map_err(error)?;
          if let Some(key) = key {
            groups.insert(key);
          }
          if groups.len() > 10000 {
            return Err(error("requires at most10000 candidate groups"));
          }
          Ok(())
        },
        error,
      )?;
    let regression = RegressCommand {
      outcome: command.outcome.clone(),
      predictors: command.predictors.clone(),
      estimator: RegressEstimator::Ols,
      weight_variable: None,
      robust: false,
      cluster_variable: Some(command.entity_variable.clone()),
      include_intercept: true,
    };
    let problem = self
      .prepare_regression_problem(&regression, None, true)
      .map_err(|e| error(e.to_string()))?
      .with_intercept_name("_cons");
    Ok(problem)
  }

  fn prepare_timed_gee_problem(
    &self,
    command: &XtGeeCommand,
    time_variable: &str,
  ) -> Result<(tabdat_stats::EstimationProblem, Vec<f64>, Vec<usize>), RuntimeError> {
    let correlation = if command.ar1 { "ar1" } else { "unstructured" };
    let problem = self.prepare_gee_problem(command)?;
    let sample = problem
      .sample
      .as_ref()
      .ok_or_else(|| error("sample provenance unavailable"))?;
    if sample.dropped_observations > 0 {
      return Err(error(format!(
        "corr({correlation}) requires complete outcome, predictor and entity rows",
      )));
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "xtgee" })?;
    let time_column = dataset
      .columns
      .iter()
      .find(|column| column.name == time_variable)
      .ok_or_else(|| error("unknown time variable"))?;
    if !is_numeric_data_type(&time_column.data_type) {
      return Err(error(format!(
        "{correlation} time variable must be numeric"
      )));
    }
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      quote_identifier(time_variable)
    );
    // Regression preparation and this projection share DuckDB's preserved
    // insertion order, so sample row indices align with the corresponding times.
    let mut all_times = Vec::with_capacity(sample.total_observations);
    self
      .backend
      .as_ref()
      .ok_or_else(|| error("data backend unavailable"))?
      .visit_rows(
        &query,
        |row| {
          if all_times.len() >= 40000 {
            return Err(error("candidate rows<=40000 required"));
          }
          let value = row
            .cell(0)
            .map_err(|_| error("could not read time value"))
            .and_then(|cell| {
              if command.ar1 {
                exact_integer_code(cell)
                  .map(|value| value as f64)
                  .ok_or_else(|| {
                    error("AR(1) time values must be finite, nonmissing exact integers")
                  })
              } else {
                cell_to_f64(cell)
                  .filter(|value| value.is_finite())
                  .ok_or_else(|| error("unstructured time values must be finite and nonmissing"))
              }
            })?;
          // Numeric equality treats -0 and +0 as one period; canonicalize
          // before total-order sorting and binary-searching the shared grid.
          all_times.push(if value == 0.0 { 0.0 } else { value });
          Ok(())
        },
        error,
      )?;
    if all_times.len() != sample.total_observations {
      return Err(error("time rows do not align with the active dataset"));
    }
    let mut time_values = all_times.clone();
    time_values.sort_by(f64::total_cmp);
    time_values.dedup_by(|left, right| *left == *right);
    if !(2..=10).contains(&time_values.len()) {
      return Err(error(format!(
        "corr({correlation}) requires 2..10 shared time values"
      )));
    }
    let period_indices = sample
      .retained_indices
      .iter()
      .map(|&source_row| {
        let value = all_times[source_row];
        time_values
          .binary_search_by(|candidate| candidate.total_cmp(&value))
          .map_err(|_| error("could not map time value to its sorted period"))
      })
      .collect::<Result<Vec<_>, _>>()?;
    Ok((problem, time_values, period_indices))
  }

  pub(crate) fn execute_xtgee_gaussian_log(
    &mut self,
    command: &XtGeeCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if command.adjusted_sandwich {
      return Err(error("sandwich(adjusted) requires Gaussian identity link"));
    }
    if !command.independent
      || command.ar1
      || command.pooled_pivot
      || command.time_variable.is_some()
    {
      return Err(error(
        "Gaussian log link requires corr(independent) without time",
      ));
    }
    let problem = self.prepare_gee_problem(command)?;
    let mut result = tabdat_stats::fit_gaussian_log_gee(&problem, &command.entity_variable)
      .map_err(|e| error(e.to_string()))?;
    // As with identity-link Gaussian GEE, only a successful fit replaces state.
    result.fit.postestimation_covariance = command.covariance;
    self.estimation = Some(EstimationState::GaussianLogGee(Box::new(result.clone())));
    Ok(ExecutionResult::GaussianLogGee(Box::new(result)))
  }

  pub(crate) fn execute_xtgee(
    &mut self,
    command: &XtGeeCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if command.pooled_pivot
      && (command.ar1 || command.independent || command.time_variable.is_none())
    {
      return Err(error(
        "moments(pooledpivot) requires corr(unstructured) and time",
      ));
    }
    if command.ar1 && command.time_variable.is_none() {
      return Err(error("corr(ar1) requires a time variable"));
    }
    if let Some(time_variable) = &command.time_variable {
      if command.independent {
        return Err(error(
          "independent working correlation does not use a time variable",
        ));
      }
      let (problem, time_values, period_indices) =
        self.prepare_timed_gee_problem(command, time_variable)?;
      if command.ar1 {
        let mut result = tabdat_stats::fit_ar1_gaussian_gee(
          &problem,
          &command.entity_variable,
          time_variable,
          &time_values,
          &period_indices,
        )
        .map_err(|e| error(e.to_string()))?;
        select_gee_sandwich(command, &mut result.fit.sandwich, result.fit.group_count)?;
        result.fit.postestimation_covariance = command.covariance;
        self.estimation = Some(EstimationState::GaussianGeeAr1(Box::new(result.clone())));
        return Ok(ExecutionResult::GaussianGeeAr1(Box::new(result)));
      }
      let fit = if command.pooled_pivot {
        tabdat_stats::fit_pooled_pivot_gaussian_gee
      } else {
        tabdat_stats::fit_unstructured_gaussian_gee
      };
      let mut result = fit(
        &problem,
        &command.entity_variable,
        time_variable,
        &time_values,
        &period_indices,
        &Default::default(),
      )
      .map_err(|e| error(e.to_string()))?;
      select_gee_sandwich(command, &mut result.sandwich, result.group_count)?;
      result.postestimation_covariance = command.covariance;
      self.estimation = Some(EstimationState::GaussianGeeUnstructured(Box::new(
        result.clone(),
      )));
      return Ok(ExecutionResult::GaussianGeeUnstructured(Box::new(result)));
    }
    let problem = self.prepare_gee_problem(command)?;
    let options = tabdat_stats::GaussianGeeOptions {
      correlation: if command.independent {
        tabdat_stats::GaussianGeeCorrelation::Independent
      } else {
        tabdat_stats::GaussianGeeCorrelation::Exchangeable
      },
      ..Default::default()
    };
    let mut result = tabdat_stats::fit_gaussian_gee(&problem, &command.entity_variable, &options)
      .map_err(|e| error(e.to_string()))?;
    select_gee_sandwich(command, &mut result.sandwich, result.group_count)?;
    // Replace state only after all data, numerical and inference checks succeed.
    result.postestimation_covariance = command.covariance;
    self.estimation = Some(EstimationState::GaussianGee(Box::new(result.clone())));
    Ok(ExecutionResult::GaussianGee(Box::new(result)))
  }

  pub(crate) fn execute_pooled_pivot_stability(
    &self,
    command: &PooledPivotStabilityCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let fit = XtGeeCommand {
      outcome: command.outcome.clone(),
      predictors: command.predictors.clone(),
      entity_variable: command.entity_variable.clone(),
      time_variable: Some(command.time_variable.clone()),
      independent: false,
      ar1: false,
      pooled_pivot: true,
      adjusted_sandwich: false,
      covariance: None,
    };
    let (problem, time_values, period_indices) = self
      .prepare_timed_gee_problem(&fit, &command.time_variable)
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let report = tabdat_stats::diagnose_pooled_pivot_gee(
      &problem,
      &command.entity_variable,
      &command.time_variable,
      &time_values,
      &period_indices,
      command.replications,
      command.seed,
    )
    .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    Ok(ExecutionResult::PooledPivotStability(Box::new(report)))
  }

  pub(crate) fn execute_ar1_gee_bootstrap(
    &mut self,
    command: &Ar1GeeBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if let Some(table) = &command.draw_table {
      self.check_draw_table(table)?;
    }
    let fit = XtGeeCommand {
      outcome: command.outcome.clone(),
      predictors: command.predictors.clone(),
      entity_variable: command.entity_variable.clone(),
      time_variable: Some(command.time_variable.clone()),
      independent: false,
      ar1: true,
      pooled_pivot: false,
      adjusted_sandwich: false,
      covariance: None,
    };
    let (problem, time_values, period_indices) = self
      .prepare_timed_gee_problem(&fit, &command.time_variable)
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let result = tabdat_stats::bootstrap_ar1_gaussian_gee(
      &problem,
      &command.entity_variable,
      &command.time_variable,
      &time_values,
      &period_indices,
      command.replications,
      command.seed,
    )
    .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    if let Some(table) = &command.draw_table {
      let draws = gee_draws(
        &result.replicate_coefficients,
        result.covariance_parameter_names.len(),
        vec![result.observation_count; result.replications],
      )?;
      return self.publish_bootstrap_draws(table, BootstrapDrawsReport::Ar1Gee(result), draws);
    }
    Ok(ExecutionResult::Ar1GeeBootstrap(Box::new(result)))
  }

  pub(crate) fn execute_exchangeable_gee_bootstrap(
    &mut self,
    command: &ExchangeableGeeBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if let Some(table) = &command.draw_table {
      self.check_draw_table(table)?;
    }
    let fit = XtGeeCommand {
      outcome: command.outcome.clone(),
      predictors: command.predictors.clone(),
      entity_variable: command.entity_variable.clone(),
      time_variable: None,
      independent: false,
      ar1: false,
      pooled_pivot: false,
      adjusted_sandwich: false,
      covariance: None,
    };
    let problem = self
      .prepare_gee_problem(&fit)
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let result = tabdat_stats::bootstrap_exchangeable_gaussian_gee(
      &problem,
      &command.entity_variable,
      command.replications,
      command.seed,
    )
    .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    if let Some(table) = &command.draw_table {
      let draws = gee_draws(
        &result.replicate_coefficients,
        result.covariance_parameter_names.len(),
        result.replicate_observation_counts.clone(),
      )?;
      return self.publish_bootstrap_draws(
        table,
        BootstrapDrawsReport::ExchangeableGee(result),
        draws,
      );
    }
    Ok(ExecutionResult::ExchangeableGeeBootstrap(Box::new(result)))
  }

  pub(crate) fn execute_gaussian_gee_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let log_link = matches!(self.estimation, Some(EstimationState::GaussianLogGee(_)));
    let response_mean = log_link && command.kind == PredictKind::TobitMean;
    if command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
      || !(response_mean || matches!(command.kind, PredictKind::Xb | PredictKind::Residuals))
    {
      return Err(error(
        "Gaussian GEE supports xb, residuals and mean under log link. Select a covariance on xtgee for xb or mu uncertainty",
      ));
    }
    let (predictor_names, outcome, working) = match self.estimation.as_ref() {
      Some(EstimationState::GaussianGee(result)) => {
        (&result.predictor_names, &result.outcome, &result.working)
      }
      Some(EstimationState::GaussianLogGee(result)) => (
        &result.fit.predictor_names,
        &result.fit.outcome,
        &result.fit.working,
      ),
      Some(EstimationState::GaussianGeeUnstructured(result)) => {
        (&result.predictor_names, &result.outcome, &result.working)
      }
      Some(EstimationState::GaussianGeeAr1(result)) => (
        &result.fit.predictor_names,
        &result.fit.outcome,
        &result.fit.working,
      ),
      _ => return Err(RuntimeError::PredictRequiresPriorRegression),
    };
    let beta = working
      .coefficients
      .iter()
      .map(|coefficient| coefficient.value)
      .collect::<Vec<_>>();
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    if dataset
      .columns
      .iter()
      .any(|c| c.name == command.target_variable)
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: command.target_variable.clone(),
      });
    }
    let residual = command.kind == PredictKind::Residuals;
    let mut required = predictor_names.clone();
    if residual {
      required.push(outcome.clone());
    }
    let types: HashMap<_, _> = dataset
      .columns
      .iter()
      .map(|c| (c.name.as_str(), c.data_type.as_str()))
      .collect();
    let missing = required
      .iter()
      .filter(|n| !types.contains_key(n.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }
    if required
      .iter()
      .any(|n| !is_numeric_data_type(types[n.as_str()]))
    {
      return Err(error("current outcome/predictors must be numeric"));
    }
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      required
        .iter()
        .map(|n| quote_identifier(n))
        .collect::<Vec<_>>()
        .join(", ")
    );
    let mut values = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &query,
        |row| {
          if values.len() >= 40000
            || (values.len() + 1).saturating_mul(beta.len() * beta.len()) > 20_000_000
          {
            return Err(error(
              "prediction rows<=40000 and rows*K^2<=20000000 required",
            ));
          }
          let mut xb = beta[0];
          for (j, b) in beta[1..].iter().enumerate() {
            let Some(x) = cell_to_f64(row.cell(j).map_err(|_| error("could not read predictor"))?)
              .filter(|v| v.is_finite())
            else {
              values.push(None);
              return Ok(());
            };
            xb += b * x;
          }
          if !xb.is_finite() {
            return Err(error("nonfinite predicted index"));
          }
          let mean = if log_link && (response_mean || residual) {
            let mu = xb.exp();
            if !mu.is_finite() || mu <= 0.0 {
              return Err(error("nonrepresentable positive Gaussian log-link mean"));
            }
            mu
          } else {
            xb
          };
          let value = if residual {
            cell_to_f64(
              row
                .cell(beta.len() - 1)
                .map_err(|_| error("could not read outcome"))?,
            )
            .filter(|v| v.is_finite())
            .map(|y| y - mean)
          } else {
            Some(mean)
          };
          if value.is_some_and(|v| !v.is_finite()) {
            return Err(error("nonfinite predicted residual"));
          }
          values.push(value);
          Ok(())
        },
        error,
      )?;
    let next = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_numeric_prediction_column(&dataset, &command.target_variable, &values)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(next)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}

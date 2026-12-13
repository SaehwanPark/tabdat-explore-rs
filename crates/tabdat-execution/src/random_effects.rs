use crate::*;

fn fit_error(message: impl Into<String>) -> RuntimeError {
  RuntimeError::RandomEffectsFailed {
    message: message.into(),
  }
}

impl Session {
  pub(crate) fn execute_random_effects(
    &mut self,
    command: &XtRegCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    if command.estimator == XtRegEstimator::RandomEffectsEqualGroupBetween
      && (command.robust || command.cluster_variable.is_some())
    {
      return Err(fit_error(
        "equal_group_between supports model-based covariance only; omit robust/cluster",
      ));
    }
    let input = self.prepare_panel_problem(command)?;
    let group_sizes = input
      .problem
      .sample
      .as_ref()
      .and_then(|sample| sample.cluster_groups.as_ref())
      .map(|groups| {
        let mut counts = HashMap::new();
        for group in groups {
          *counts.entry(group).or_insert(0_usize) += 1;
        }
        counts
      });
    let unbalanced = group_sizes
      .as_ref()
      .is_some_and(|sizes| sizes.values().min() != sizes.values().max());
    let fit = if command.estimator == XtRegEstimator::RandomEffectsEqualGroupBetween {
      tabdat_stats::fit_random_effects_equal_group_between
    } else if command.estimator == XtRegEstimator::RandomEffectsMl {
      if command.robust || command.cluster_variable.is_some() {
        tabdat_stats::fit_random_effects_ml_clustered
      } else {
        tabdat_stats::fit_random_effects_ml
      }
    } else if unbalanced && (command.robust || command.cluster_variable.is_some()) {
      tabdat_stats::fit_random_effects_unbalanced_clustered
    } else if unbalanced {
      tabdat_stats::fit_random_effects_unbalanced
    } else if command.robust || command.cluster_variable.is_some() {
      tabdat_stats::fit_random_effects_clustered
    } else {
      tabdat_stats::fit_random_effects
    };
    let result =
      fit(&input.problem, &input.entity).map_err(|error| fit_error(error.to_string()))?;
    let legacy_hausman = command.estimator == XtRegEstimator::RandomEffects
      && !unbalanced
      && command.predictors.len() == 1;
    let joint_hausman = command.estimator == XtRegEstimator::RandomEffectsEqualGroupBetween
      && (1..=16).contains(&command.predictors.len())
      && input.problem.response.len() <= 40000;
    let hausman_problem =
      ((legacy_hausman || joint_hausman) && !command.robust && command.cluster_variable.is_none())
        .then_some(input.problem);
    let state = RandomEffectsState {
      time_variable: input.time,
      entity_data_type: input.entity_data_type,
      result,
      hausman_problem,
    };
    self.estimation = Some(EstimationState::RandomEffects(Box::new(state.clone())));
    Ok(ExecutionResult::RandomEffects(Box::new(state)))
  }

  pub(crate) fn execute_hausman_taylor(
    &mut self,
    command: &XtRegCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    if command.robust || command.cluster_variable.is_some() {
      return Err(fit_error("xtreg ht supports model-based covariance"));
    }
    let input = self.prepare_panel_problem(command)?;
    let fit = tabdat_stats::fit_hausman_taylor(&input.problem, &command.correlated_predictors)
      .map_err(|error| fit_error(error.to_string()))?;
    let report = HausmanTaylorReport {
      outcome: input.problem.outcome,
      id_variable: input.entity,
      time_variable: input.time,
      fit,
    };
    self.estimation = Some(EstimationState::HausmanTaylor(Box::new(report.clone())));
    Ok(ExecutionResult::HausmanTaylor(Box::new(report)))
  }

  pub(crate) fn execute_population_panel_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let (name, outcome, mut required, coefficients) = match &self.estimation {
      Some(EstimationState::BetweenEffects(model)) => (
        "Between",
        &model.result.outcome,
        model.result.predictor_names.clone(),
        &model.result.regression.coefficients,
      ),
      Some(EstimationState::RandomEffects(model)) => (
        "RE",
        &model.result.outcome,
        model.result.predictor_names.clone(),
        &model.result.gls.coefficients,
      ),
      Some(EstimationState::HausmanTaylor(model)) => (
        "Hausman–Taylor",
        &model.outcome,
        model
          .fit
          .predictor_roles
          .iter()
          .map(|role| role.name.clone())
          .collect(),
        &model.fit.coefficients,
      ),
      _ => return Err(RuntimeError::PredictRequiresPriorRegression),
    };
    let prediction_error = |message: String| match self.estimation {
      Some(EstimationState::BetweenEffects(_)) => {
        RuntimeError::BetweenEffectsPredictionFailed { message }
      }
      _ => RuntimeError::RandomEffectsPredictionFailed { message },
    };
    if command.interval
      || command.std
      || command.saving.is_some()
      || !matches!(command.kind, PredictKind::Xb | PredictKind::Residuals)
    {
      return Err(prediction_error(format!(
        "{name} supports population xb or residuals only; no conditional unit effects, intervals, std or saved draws",
      )));
    }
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
    if residual {
      required.push(outcome.clone());
    }
    let types: HashMap<_, _> = dataset
      .columns
      .iter()
      .map(|c| (c.name.as_str(), c.data_type.as_str()))
      .collect();
    let missing: Vec<_> = required
      .iter()
      .filter(|n| !types.contains_key(n.as_str()))
      .cloned()
      .collect();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }
    if required
      .iter()
      .any(|n| !is_numeric_data_type(types[n.as_str()]))
    {
      return Err(prediction_error(
        "current outcome/predictors must be numeric".into(),
      ));
    }
    let beta: Vec<_> = coefficients.iter().map(|c| c.value).collect();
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
          let mut xb = beta[0];
          for (j, b) in beta[1..].iter().enumerate() {
            let Some(x) = cell_to_f64(
              row
                .cell(j)
                .map_err(|_| prediction_error("could not read predictor".into()))?,
            )
            .filter(|v| v.is_finite()) else {
              values.push(None);
              return Ok(());
            };
            xb += b * x;
          }
          let value = if residual {
            cell_to_f64(
              row
                .cell(beta.len() - 1)
                .map_err(|_| prediction_error("could not read outcome".into()))?,
            )
            .map(|y| y - xb)
          } else {
            Some(xb)
          };
          values.push(value.filter(|v| v.is_finite()));
          Ok(())
        },
        prediction_error,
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

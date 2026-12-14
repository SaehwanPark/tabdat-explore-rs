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
    // A bare RE command with no key source used to be rejected at dispatch.
    // Keep that preflight non-mutating while giving the user a usable remedy.
    if command.id_variable.is_none() && command.time_variable.is_none() {
      if self.active_dataset.is_none() {
        return Err(RuntimeError::NoActiveDataset { command: "xtreg" });
      }
      return Err(fit_error(
        "declare panel keys or supply id(unit) and time(period)",
      ));
    }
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
    let unit_predictions = result
      .unit_predictions(&input.problem)
      .map_err(|error| fit_error(error.to_string()))?;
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
      unit_predictions,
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

  pub(crate) fn execute_linear_panel_prediction(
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
    let conditional = !matches!(command.kind, PredictKind::Xb | PredictKind::Residuals);
    let mut unit_values = HashMap::new();
    let mut entity_type = None;
    if let Some(EstimationState::RandomEffects(model)) = &self.estimation {
      if command.interval
        || command.std
        || command.saving.is_some()
        || (conditional
          && !matches!(
            command.kind,
            PredictKind::FixedEffectsResponse
              | PredictKind::FixedEffect
              | PredictKind::RandomEffectsTheta
              | PredictKind::IdiosyncraticResidual
          ))
      {
        return Err(prediction_error(
          "RE supports xb, residuals, xbu, u, e or theta without intervals, std or saved draws"
            .into(),
        ));
      }
      if conditional {
        for unit in &model.unit_predictions {
          if unit_values.insert(unit.key.as_str(), unit).is_some() {
            return Err(prediction_error("duplicate fitted unit key".into()));
          }
        }
        if unit_values.is_empty() || unit_values.len() != model.result.group_count {
          return Err(prediction_error(
            "unit predictions unavailable in this state, refit the RE model".into(),
          ));
        }
        if matches!(
          command.kind,
          PredictKind::FixedEffect | PredictKind::RandomEffectsTheta
        ) {
          required.clear();
        }
        required.insert(0, model.result.entity_variable.clone());
        entity_type = Some(model.entity_data_type.as_str());
      }
    } else if command.interval || command.std || command.saving.is_some() || conditional {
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
    let residual = matches!(
      command.kind,
      PredictKind::Residuals | PredictKind::IdiosyncraticResidual
    );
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
    if let Some(fitted_type) = entity_type
      && types[required[0].as_str()] != fitted_type
    {
      return Err(prediction_error(
        "current entity type must match the fitted entity type".into(),
      ));
    }
    let x_start = usize::from(conditional);
    if required[x_start..]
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
          let effect = if conditional {
            let key = cluster_key(
              row
                .cell(0)
                .map_err(|_| prediction_error("could not read entity key".into()))?,
            )
            .map_err(|message| prediction_error(message.into()))?;
            let Some(unit) = key.as_deref().and_then(|key| unit_values.get(key)) else {
              values.push(None);
              return Ok(());
            };
            if matches!(
              command.kind,
              PredictKind::FixedEffect | PredictKind::RandomEffectsTheta
            ) {
              values.push(Some(if command.kind == PredictKind::FixedEffect {
                unit.effect
              } else {
                unit.theta
              }));
              return Ok(());
            }
            unit.effect
          } else {
            0.0
          };
          let mut xb = beta[0];
          for (j, b) in beta[1..].iter().enumerate() {
            let Some(x) = cell_to_f64(
              row
                .cell(x_start + j)
                .map_err(|_| prediction_error("could not read predictor".into()))?,
            )
            .filter(|v| v.is_finite()) else {
              values.push(None);
              return Ok(());
            };
            xb += b * x;
          }
          let fitted = xb + effect;
          let value = if residual {
            cell_to_f64(
              row
                .cell(x_start + beta.len() - 1)
                .map_err(|_| prediction_error("could not read outcome".into()))?,
            )
            .map(|y| y - fitted)
          } else {
            Some(fitted)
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

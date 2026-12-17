use crate::*;

fn streg_error(message: String) -> RuntimeError {
  RuntimeError::StregFailed(message)
}

impl Session {
  pub(crate) fn execute_streg(
    &mut self,
    command: &StregCommand,
    all_failures: bool,
  ) -> Result<ExecutionResult, RuntimeError> {
    // A new fit attempt invalidates stale inference, never its source data/labels.
    self.estimation = None;
    if command.hazard_ratios && command.predictors.is_empty() {
      return Err(streg_error("hr requires at least one predictor".into()));
    }
    if command.frailty.is_some() && command.distribution == StregDistribution::Gompertz {
      return Err(streg_error(
        "frailty(invgauss) requires dist(exponential) or dist(weibull)".into(),
      ));
    }
    if command.cluster_variable.is_some() && command.distribution != StregDistribution::Exponential
    {
      return Err(streg_error("cluster() requires dist(exponential)".into()));
    }
    let (max_rows, max_parameters) = match command.distribution {
      StregDistribution::Weibull => (
        tabdat_stats::MAX_WEIBULL_OBSERVATIONS,
        tabdat_stats::MAX_WEIBULL_PARAMETERS,
      ),
      StregDistribution::Gompertz => (
        tabdat_stats::MAX_GOMPERTZ_OBSERVATIONS,
        tabdat_stats::MAX_GOMPERTZ_PARAMETERS,
      ),
      StregDistribution::Exponential => (
        tabdat_stats::MAX_EXPONENTIAL_OBSERVATIONS,
        tabdat_stats::MAX_EXPONENTIAL_PARAMETERS,
      ),
    };
    let p = command.predictors.len()
      + usize::from(command.include_intercept)
      + usize::from(command.distribution != StregDistribution::Exponential)
      + usize::from(command.frailty.is_some());
    if p > max_parameters {
      return Err(streg_error(
        "at most 64 joint parameters including any shape, frailty and intercept".into(),
      ));
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "streg" })?;
    let variables: Vec<&str> = [
      command.time_variable.as_str(),
      command.failure_variable.as_str(),
    ]
    .into_iter()
    .chain(command.predictors.iter().map(String::as_str))
    .collect();
    for (index, name) in variables.iter().enumerate() {
      if all_failures && index == 1 {
        continue;
      }
      let column = dataset
        .columns
        .iter()
        .find(|c| c.name == **name)
        .ok_or_else(|| streg_error(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(&column.data_type) {
        return Err(streg_error(format!("numeric variable required: {name}")));
      }
    }
    if let Some(name) = &command.cluster_variable {
      if command.robust {
        return Err(streg_error("choose robust or cluster()".into()));
      }
      if !dataset.columns.iter().any(|c| c.name == *name) {
        return Err(streg_error(format!("unknown cluster variable {name:?}")));
      }
    }
    let mut groups = command.cluster_variable.as_ref().map(|_| Vec::new());
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      crate::stset::projection(
        variables
          .iter()
          .copied()
          .chain(command.cluster_variable.as_deref()),
        all_failures
      )
    );
    let mut total = 0;
    let mut retained = Vec::new();
    let mut time = Vec::new();
    let mut events = Vec::new();
    let mut design = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "streg" })?
      .visit_rows(
        &query,
        |row| {
          let index = total;
          total += 1;
          let mut values = Vec::with_capacity(variables.len());
          for j in 0..variables.len() {
            let cell = row
              .cell(j)
              .map_err(|_| streg_error("could not read numeric estimation cell".into()))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              return Ok(());
            };
            values.push(value);
          }
          if let Some(groups) = &mut groups {
            let cell = row
              .cell(variables.len())
              .map_err(|_| streg_error("could not read cluster key".into()))?;
            let Some(key) =
              crate::row_conversion::cluster_key(cell).map_err(|e| streg_error(e.into()))?
            else {
              return Ok(());
            };
            groups.push(key);
          }
          if retained.len() >= max_rows {
            return Err(streg_error(
              "at most 10000 complete finite estimation rows are supported".into(),
            ));
          }
          // Validate original event identity AFTER joint finite eligibility:
          // near-one DECIMAL codes must not become binary by f64 rounding.
          let event_cell = row
            .cell(1)
            .map_err(|_| streg_error("could not read failure code".into()))?;
          let event = match exact_integer_code(event_cell) {
            Some(0) => 0.0,
            Some(1) => 1.0,
            _ => {
              return Err(streg_error(
                "retained failure codes must be exactly0 or1".into(),
              ));
            }
          };
          retained.push(index);
          time.push(values[0]);
          events.push(event);
          design.push(values[2..].to_vec());
          Ok(())
        },
        streg_error,
      )?;
    if retained.is_empty() {
      return Err(streg_error("no complete finite observations".into()));
    }
    let dropped = total - retained.len();
    let sample = tabdat_stats::EstimationSample::new(retained, total, dropped, None, groups)
      .map_err(|e| streg_error(e.to_string()))?;
    let problem = tabdat_stats::EstimationProblem::new(
      command.time_variable.clone(),
      command.predictors.clone(),
      time,
      design,
    )
    .map_err(|e| streg_error(e.to_string()))?
    .with_intercept(command.include_intercept)
    .with_sample(sample);
    match command.distribution {
      StregDistribution::Weibull => {
        let options = tabdat_stats::WeibullOptions {
          robust: command.robust,
          ..Default::default()
        };
        let mut result = match command.frailty {
          Some(StregFrailty::InverseGaussian) => tabdat_stats::fit_weibull_inverse_gaussian(
            &problem,
            &command.failure_variable,
            &events,
            &options,
          ),
          Some(StregFrailty::Gamma) => {
            tabdat_stats::fit_weibull_gamma(&problem, &command.failure_variable, &events, &options)
          }
          None => tabdat_stats::fit_weibull(&problem, &command.failure_variable, &events, &options),
        }
        .map_err(|e| streg_error(e.to_string()))?;
        result.all_failures = all_failures;
        self.estimation = Some(EstimationState::WeibullFit(Box::new(result.clone())));
        if command.hazard_ratios {
          result.hazard_ratios = Some(tabdat_stats::hazard_ratios(
            &result.coefficients[usize::from(result.include_intercept)..],
          ));
        }
        Ok(ExecutionResult::Weibull(Box::new(result)))
      }
      StregDistribution::Gompertz => {
        let mut result = tabdat_stats::fit_gompertz(
          &problem,
          &command.failure_variable,
          &events,
          &tabdat_stats::GompertzOptions {
            robust: command.robust,
            ..Default::default()
          },
        )
        .map_err(|e| streg_error(e.to_string()))?;
        result.all_failures = all_failures;
        self.estimation = Some(EstimationState::GompertzFit(Box::new(result.clone())));
        if command.hazard_ratios {
          result.hazard_ratios = Some(tabdat_stats::hazard_ratios(
            &result.coefficients[usize::from(result.include_intercept)..],
          ));
        }
        Ok(ExecutionResult::Gompertz(Box::new(result)))
      }
      StregDistribution::Exponential => {
        let fit = match command.frailty {
          Some(StregFrailty::InverseGaussian) => tabdat_stats::fit_exponential_inverse_gaussian,
          Some(StregFrailty::Gamma) => tabdat_stats::fit_exponential_gamma,
          None => tabdat_stats::fit_exponential,
        };
        let mut result = fit(
          &problem,
          &command.failure_variable,
          &events,
          command.robust,
          command.cluster_variable.as_deref(),
        )
        .map_err(|e| streg_error(e.to_string()))?;
        result.all_failures = all_failures;
        self.estimation = Some(EstimationState::ExponentialFit(Box::new(result.clone())));
        if command.hazard_ratios {
          result.hazard_ratios = Some(tabdat_stats::hazard_ratios(
            &result.coefficients[usize::from(result.include_intercept)..],
          ));
        }
        Ok(ExecutionResult::Exponential(Box::new(result)))
      }
    }
  }

  pub(crate) fn execute_streg_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if !matches!(
      command.kind,
      PredictKind::Xb | PredictKind::Hazard | PredictKind::CumulativeHazard | PredictKind::Survival
    ) {
      return Err(streg_error("prediction supports only xb (PH index), hazard, cumhaz or survival; no count/mean/residual/effect interpretation".into()));
    }
    let state = self
      .estimation
      .as_ref()
      .ok_or_else(|| streg_error("prediction requires a successful parametric streg fit".into()))?;
    let (predictors, time_variable, max_rows, family) = match state {
      EstimationState::ExponentialFit(s) => (
        &s.predictor_names,
        &s.time_variable,
        tabdat_stats::MAX_EXPONENTIAL_OBSERVATIONS,
        "Exponential",
      ),
      EstimationState::WeibullFit(s) => (
        &s.predictor_names,
        &s.time_variable,
        tabdat_stats::MAX_WEIBULL_OBSERVATIONS,
        "Weibull",
      ),
      EstimationState::GompertzFit(s) => (
        &s.predictor_names,
        &s.time_variable,
        tabdat_stats::MAX_GOMPERTZ_OBSERVATIONS,
        "Gompertz",
      ),
      _ => {
        return Err(streg_error(
          "prediction requires a successful parametric streg fit".into(),
        ));
      }
    };
    if command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
      || command.level.parse::<f64>().ok() != Some(95.0)
    {
      return Err(streg_error(format!(
        "{family} point prediction does not support auxiliary options or uncertainty intervals"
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
    if dataset.row_count > max_rows as u64 {
      return Err(streg_error(
        "prediction supports at most10000 current rows".into(),
      ));
    }
    let mut names = predictors.clone();
    let timed = command.kind != PredictKind::Xb
      && !(command.kind == PredictKind::Hazard
        && matches!(state, EstimationState::ExponentialFit(s) if s.frailty_report().is_none()));
    if timed {
      names.push(time_variable.clone());
    }
    let missing: Vec<String> = names
      .iter()
      .filter(|name| !dataset.columns.iter().any(|c| c.name == **name))
      .cloned()
      .collect();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }
    for name in &names {
      if dataset
        .columns
        .iter()
        .any(|c| c.name == *name && !is_numeric_data_type(&c.data_type))
      {
        return Err(streg_error(format!(
          "prediction requires numeric variable: {name}"
        )));
      }
    }
    let select = if names.is_empty() {
      "1".into()
    } else {
      names
        .iter()
        .map(|s| quote_identifier(s))
        .collect::<Vec<_>>()
        .join(", ")
    };
    let query = format!("SELECT {select} FROM {ACTIVE_TABLE}");
    let mut output = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &query,
        |row| {
          let mut values = Vec::with_capacity(names.len());
          for j in 0..names.len() {
            let cell = row
              .cell(j)
              .map_err(|_| streg_error("could not read prediction cell".into()))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              output.push(None);
              return Ok(());
            };
            values.push(value);
          }
          let time = if timed { values.pop() } else { None };
          let value = match state {
            EstimationState::ExponentialFit(s) => {
              use tabdat_stats::ExponentialPredictionKind as Mode;
              let kind = match command.kind {
                PredictKind::Xb => Mode::Xb,
                PredictKind::Hazard => Mode::Hazard,
                PredictKind::CumulativeHazard => Mode::CumulativeHazard,
                PredictKind::Survival => Mode::Survival,
                _ => unreachable!("supported point kind checked above"),
              };
              tabdat_stats::exponential_predict_row(s, &values, time, kind)
            }
            EstimationState::WeibullFit(s) => {
              let kind = match command.kind {
                PredictKind::Xb => tabdat_stats::WeibullPredictionKind::Xb,
                PredictKind::Hazard => tabdat_stats::WeibullPredictionKind::Hazard,
                PredictKind::CumulativeHazard => {
                  tabdat_stats::WeibullPredictionKind::CumulativeHazard
                }
                PredictKind::Survival => tabdat_stats::WeibullPredictionKind::Survival,
                _ => unreachable!("supported point kind checked above"),
              };
              tabdat_stats::weibull_predict_row(s, &values, time, kind)
            }
            EstimationState::GompertzFit(s) => {
              let kind = match command.kind {
                PredictKind::Xb => tabdat_stats::GompertzPredictionKind::Xb,
                PredictKind::Hazard => tabdat_stats::GompertzPredictionKind::Hazard,
                PredictKind::CumulativeHazard => {
                  tabdat_stats::GompertzPredictionKind::CumulativeHazard
                }
                PredictKind::Survival => tabdat_stats::GompertzPredictionKind::Survival,
                _ => unreachable!("supported point kind checked above"),
              };
              tabdat_stats::gompertz_predict_row(s, &values, time, kind)
            }
            _ => unreachable!("duration state checked above"),
          }
          .map_err(|e| streg_error(e.to_string()))?;
          output.push(Some(value));
          Ok(())
        },
        streg_error,
      )?;
    // Entire current-data scoring succeeds before typed transactional publication.
    // Invalid schema/support/overflow preserves data, labels AND the owned fit.
    let next = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_numeric_prediction_column(&dataset, &command.target_variable, &output)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(next)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}

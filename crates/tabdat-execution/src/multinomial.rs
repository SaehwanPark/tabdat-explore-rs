use crate::*;
use tabdat_stats::{EstimationProblem, MAX_ORDINAL_LOGIT_PREDICTORS, MAX_ORDINAL_LOGIT_ROWS};

fn mlogit_error(message: String) -> RuntimeError {
  RuntimeError::MlogitFailed { message }
}

fn ologit_error(message: String) -> RuntimeError {
  RuntimeError::OlogitFailed { message }
}

type ChoiceError = fn(String) -> RuntimeError;

pub(super) fn choice_level(
  command: &PredictCommand,
  se: bool,
  error: ChoiceError,
) -> Result<Option<f64>, RuntimeError> {
  if command.std
    || command.saving.is_some()
    || command.count_cutoff_variable.is_some()
    || (command.interval && se)
  {
    return Err(error(
      "choose one of se and interval, without std or saving()".into(),
    ));
  }
  let level = command
    .level
    .parse::<f64>()
    .map_err(|_| error("invalid confidence level".into()))?;
  if !command.interval && level != 95. {
    return Err(error("level requires interval".into()));
  }
  Ok(command.interval.then_some(level))
}

/// Only called for uncertainty requests. A standalone SE occupies the target.
pub(super) fn choice_output(
  score: tabdat_stats::LinearIndexPrediction,
) -> statistics::PredictionOutput {
  match score.interval {
    Some((lo, hi)) => (Some(score.estimate), Some(lo), Some(hi)),
    None => (Some(score.standard_error), None, None),
  }
}

impl Session {
  pub(crate) fn execute_mlogit(
    &mut self,
    command: &MlogitCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    // Like the executable linear/GLM families, a failed new fit clears stale inference.
    self.estimation = None;
    if command.predictors.len() + usize::from(command.include_intercept) > 32 {
      return Err(mlogit_error(
        "requires K<=32 including the intercept".into(),
      ));
    }
    let problem = self.read_numeric_choice_problem(
      &command.outcome,
      &command.predictors,
      command.include_intercept,
      "mlogit",
      mlogit_error,
    )?;
    let result = tabdat_stats::fit_multinomial_logit(
      &problem,
      &tabdat_stats::MultinomialOptions {
        base_outcome: command.base_outcome,
        ..Default::default()
      },
    )
    .map_err(|e| mlogit_error(e.to_string()))?;
    self.estimation = Some(EstimationState::MultinomialLogit(Box::new(
      MultinomialLogitState {
        problem,
        result: result.clone(),
      },
    )));
    Ok(ExecutionResult::MultinomialLogit(Box::new(result)))
  }

  pub(crate) fn execute_ologit(
    &mut self,
    outcome: &str,
    predictors: &[String],
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    if predictors.len() > MAX_ORDINAL_LOGIT_PREDICTORS {
      return Err(ologit_error("requires at most 32 predictors".into()));
    }
    let problem =
      self.read_numeric_choice_problem(outcome, predictors, false, "ologit", ologit_error)?;
    let result =
      tabdat_stats::fit_ordinal_logit(&problem).map_err(|e| ologit_error(e.to_string()))?;
    self.estimation = Some(EstimationState::OrdinalLogit(Box::new(OrdinalLogitState {
      result: result.clone(),
      retained_design: Some(problem.design_matrix),
      retained_outcomes: Some(
        problem
          .response
          .into_iter()
          .map(|code| code as i64)
          .collect(),
      ),
    })));
    Ok(ExecutionResult::OrdinalLogit(Box::new(result)))
  }

  pub(crate) fn execute_ologit_margins(
    &self,
    state: &OrdinalLogitState,
    discrete_predictor: Option<&str>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let design =
      state
        .retained_design
        .as_deref()
        .ok_or_else(|| RuntimeError::EstatMarginsFailed {
          message: "refit ologit to retain the estimation predictor rows".into(),
        })?;
    tabdat_stats::ordinal_logit_marginal_effects(&state.result, design, discrete_predictor)
      .map(|result| ExecutionResult::OrdinalLogitMarginalEffects(Box::new(result)))
      .map_err(|error| RuntimeError::EstatMarginsFailed {
        message: error.to_string(),
      })
  }

  pub(crate) fn execute_proportional_odds_test(&self) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::OrdinalLogit(state)) = &self.estimation else {
      return Err(RuntimeError::EstatProportionalOddsFailed {
        message: "requires a prior ologit fit".into(),
      });
    };
    let (Some(design), Some(outcomes)) = (&state.retained_design, &state.retained_outcomes) else {
      return Err(RuntimeError::EstatProportionalOddsFailed {
        message: "refit ologit to retain the estimation outcomes and predictors".into(),
      });
    };
    tabdat_stats::proportional_odds_score_test(&state.result, design, outcomes)
      .map(|result| ExecutionResult::ProportionalOddsTest(Box::new(result)))
      .map_err(|error| RuntimeError::EstatProportionalOddsFailed {
        message: error.to_string(),
      })
  }

  fn read_numeric_choice_problem(
    &self,
    outcome: &str,
    predictors: &[String],
    include_intercept: bool,
    command: &'static str,
    error: ChoiceError,
  ) -> Result<EstimationProblem, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?;
    let variables = std::iter::once(outcome)
      .chain(predictors.iter().map(String::as_str))
      .collect::<Vec<_>>();
    for name in &variables {
      let column = dataset
        .columns
        .iter()
        .find(|c| c.name == *name)
        .ok_or_else(|| error(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(&column.data_type) {
        return Err(error(format!("numeric variable required: {name}")));
      }
    }
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      variables
        .iter()
        .map(|name| quote_identifier(name))
        .collect::<Vec<_>>()
        .join(", ")
    );
    let mut total = 0;
    let mut retained = Vec::new();
    let mut response = Vec::new();
    let mut design = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command })?
      .visit_rows(
        &query,
        |row| {
          let index = total;
          total += 1;
          let cell = row.cell(0).map_err(|_| error("could not read numeric cell".into()))?;
          if !cell_to_f64(cell).is_some_and(f64::is_finite) {
            return Ok(());
          }
          let code = exact_integer_code(cell);
          let mut values = Vec::with_capacity(predictors.len());
          for j in 1..variables.len() {
            let cell = row.cell(j).map_err(|_| error("could not read numeric cell".into()))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              return Ok(());
            };
            values.push(value);
          }
          let code = code.ok_or_else(|| {
            error("outcome must be an exact integer code within +/- (2^53-1) on the complete finite sample".into())
          })?;
          if response.len() >= MAX_ORDINAL_LOGIT_ROWS {
            return Err(error("requires N<=10000 complete finite observations".into()));
          }
          retained.push(index);
          response.push(code as f64);
          design.push(values);
          Ok(())
        },
        error,
      )?;
    let dropped = total - retained.len();
    let sample = tabdat_stats::EstimationSample::new(retained, total, dropped, None, None)
      .map_err(|e| error(e.to_string()))?;
    Ok(
      EstimationProblem::new(outcome, predictors.to_vec(), response, design)
        .map_err(|e| error(e.to_string()))?
        .with_intercept(include_intercept)
        .with_sample(sample),
    )
  }

  pub(crate) fn execute_mlogit_margins(
    &self,
    state: &MultinomialLogitState,
  ) -> Result<ExecutionResult, RuntimeError> {
    let result = tabdat_stats::multinomial_marginal_effects(&state.problem, &state.result)
      .map_err(|e| RuntimeError::EstatMarginsFailed {
        message: e.to_string(),
      })?;
    Ok(ExecutionResult::MultinomialMarginalEffects(Box::new(
      result,
    )))
  }

  pub(crate) fn execute_mlogit_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let (category, probability, se) = match command.kind {
      PredictKind::MultinomialPr(c) => (c, true, false),
      PredictKind::MultinomialXb(c) => (c, false, false),
      PredictKind::MultinomialPrStandardError(c) => (c, true, true),
      PredictKind::MultinomialXbStandardError(c) => (c, false, true),
      _ => {
        return Err(mlogit_error(
          "predict requires explicit pr outcome(code) or xb outcome(code) after mlogit".into(),
        ));
      }
    };
    let level = choice_level(command, se, mlogit_error)?;
    let Some(EstimationState::MultinomialLogit(state)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    let selected = state
      .result
      .category_levels
      .binary_search(&category)
      .map_err(|_| {
        mlogit_error(format!(
          "outcome {category} is absent from the retained category levels"
        ))
      })?;
    let inference = (se || command.interval)
      .then(|| tabdat_stats::MultinomialInference::new(&state.result, category, level))
      .transpose()
      .map_err(|e| mlogit_error(e.to_string()))?;
    let (dataset, values) = self.numeric_choice_predictions(
      command,
      &state.problem.predictor_names,
      |predictors| {
        if let Some(score) = &inference {
          return score
            .predict(predictors, probability)
            .map(choice_output)
            .map_err(|e| mlogit_error(e.to_string()));
        }
        let (p, xb) = tabdat_stats::multinomial_predict_row(&state.result, predictors)
          .map_err(|e| mlogit_error(e.to_string()))?;
        Ok((
          Some(if probability {
            p[selected]
          } else {
            xb[selected]
          }),
          None,
          None,
        ))
      },
      mlogit_error,
    )?;
    self.publish_prediction_columns(command, dataset, values)
  }

  pub(crate) fn execute_ologit_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::OrdinalLogit(state)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    let result = &state.result;
    let unsupported = || {
      ologit_error(
        "predict requires xb or pr outcome(code), without uncertainty or saving()".into(),
      )
    };
    if command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
    {
      return Err(unsupported());
    }
    let selected = match command.kind {
      PredictKind::Xb => None,
      PredictKind::MultinomialPr(category) => Some(
        result
          .category_levels
          .binary_search(&category)
          .map_err(|_| {
            ologit_error(format!(
              "outcome {category} is absent from the retained category levels"
            ))
          })?,
      ),
      _ => return Err(unsupported()),
    };
    let (dataset, values) = self.numeric_choice_predictions(
      command,
      &result.predictor_names,
      |predictors| {
        tabdat_stats::ordinal_logit_predict_row(result, predictors, selected)
          .map(|value| (Some(value), None, None))
          .map_err(|e| ologit_error(e.to_string()))
      },
      ologit_error,
    )?;
    self.publish_prediction_columns(command, dataset, values)
  }

  fn numeric_choice_predictions(
    &self,
    command: &PredictCommand,
    names: &[String],
    score: impl Fn(&[f64]) -> Result<statistics::PredictionOutput, RuntimeError>,
    error: ChoiceError,
  ) -> Result<(DatasetInfo, Vec<statistics::PredictionOutput>), RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    statistics::prediction_targets(&dataset, command)?;
    let missing = names
      .iter()
      .filter(|n| !dataset.columns.iter().any(|c| c.name == **n))
      .cloned()
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }
    for name in names {
      if dataset
        .columns
        .iter()
        .any(|c| c.name == *name && !is_numeric_data_type(&c.data_type))
      {
        return Err(error(format!(
          "prediction requires numeric predictor: {name}"
        )));
      }
    }
    let select = if names.is_empty() {
      "1".into()
    } else {
      names
        .iter()
        .map(|n| quote_identifier(n))
        .collect::<Vec<_>>()
        .join(", ")
    };
    let query = format!("SELECT {select} FROM {ACTIVE_TABLE}");
    let mut values = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &query,
        |row| {
          let mut predictors = Vec::with_capacity(names.len());
          for j in 0..names.len() {
            let cell = row
              .cell(j)
              .map_err(|_| error("could not read prediction cell".into()))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              values.push((None, None, None));
              return Ok(());
            };
            predictors.push(value);
          }
          values.push(score(&predictors)?);
          Ok(())
        },
        error,
      )?;
    Ok((dataset, values))
  }
}

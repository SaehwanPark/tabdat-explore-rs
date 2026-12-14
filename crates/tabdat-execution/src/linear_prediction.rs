use crate::*;
use count::CountFixedTerm;
use tabdat_stats::{LinearIndexInference, PostEstimationModel};

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::LinearPredictionFailed {
    message: message.to_string(),
  }
}

impl Session {
  pub(crate) fn execute_linear_prediction_inference(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let survey = match &self.estimation {
      Some(EstimationState::SurveyRegression(state)) => Some(state.as_ref()),
      _ => None,
    };
    let gee = self.gee_fit();
    let counts = count::count_prediction_fit(&self.estimation);
    let model = survey.and_then(|s| s.fit.glm.as_ref()).map(|g| g.model);
    let count_mean = counts.is_some() || model == Some(SurveyGlm::Poisson);
    let log_mean = count_mean || gee.is_some_and(|model| model.log_link);
    let probability = matches!(command.kind, PredictKind::Pr | PredictKind::PrStandardError);
    let mean = matches!(
      command.kind,
      PredictKind::FittedCountMean
        | PredictKind::FittedCountMeanStandardError
        | PredictKind::MeanCount
    );
    let se = matches!(
      command.kind,
      PredictKind::LinearIndexStandardError
        | PredictKind::PrStandardError
        | PredictKind::FittedCountMeanStandardError
    );
    if (probability && (model.is_none() || count_mean))
      || (mean && !count_mean && gee.is_none())
      || (command.kind == PredictKind::MeanCount && (command.interval || !count_mean))
      || (!mean && !probability && !se && command.kind != PredictKind::Xb)
      || (se && command.interval)
      || (survey.is_none() && counts.is_none() && gee.is_none() && !se && !command.interval)
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
    {
      return Err(failed(if gee.is_some() {
        "after xtgee use xb or mu with se or interval [level(95)], or stdp"
      } else if counts.is_some() {
        "after poisson or nbreg use xb or mu with se or interval [level(95)], or stdp"
      } else if count_mean {
        "after survey Poisson use xb or mu with se or interval [level(95)], stdp or point n"
      } else if model.is_some() {
        "after survey binary regression use xb or pr with se or interval [level(95)], or stdp"
      } else if survey.is_some() {
        "after svy: regress use xb, stdp, xb se or xb interval [level(95)]"
      } else {
        "use stdp, xb se or xb interval [level(95)]"
      }));
    }
    let level = command
      .level
      .parse::<f64>()
      .map_err(|_| failed("invalid confidence level"))?;
    if !command.interval && level != 95. {
      return Err(failed("level requires interval"));
    }

    let dataset = self
      .active_dataset
      .clone()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    let level = command.interval.then_some(level);
    let mut fixed = None;
    let (predictors, design_terms, include_intercept, count, fit) = if let Some(state) = counts {
      fixed = CountFixedTerm::from_options(
        state.family,
        state.offset_variable.map(String::as_str),
        state.exposure_variable.map(String::as_str),
      )?;
      (
        state.problem.predictor_names.as_slice(),
        &[][..],
        state.problem.include_intercept,
        state.estimates.len(),
        LinearIndexInference::count_log_mean(state.law, state.estimates, state.covariance, level),
      )
    } else if let Some(EstimationState::LinearGmm(model) | EstimationState::ClusterGmm(model)) =
      &self.estimation
    {
      (
        model.predictors(),
        &[][..],
        model.include_intercept,
        model.result.coefficients.len(),
        model.result.index_inference(level),
      )
    } else if let Some(model) = gee {
      let selected = model.inference.map_err(failed)?;
      (
        model.predictors,
        &[][..],
        true,
        selected.coefficients.len(),
        selected.index_inference(model.predictors, level),
      )
    } else if let Some(EstimationState::RandomEffects(state)) = &self.estimation {
      let result = &state.result;
      (
        result.predictor_names.as_slice(),
        &[][..],
        true,
        result.gls.coefficients.len(),
        result.index_inference(level),
      )
    } else if let Some(EstimationState::BetweenEffects(state)) = &self.estimation {
      let result = &state.result;
      let model = PostEstimationModel::from_least_squares(&result.regression);
      (
        result.predictor_names.as_slice(),
        &[][..],
        true,
        model.parameters.len(),
        LinearIndexInference::new(model, level),
      )
    } else if let Some(EstimationState::FixedEffects(state)) = &self.estimation {
      // A slope-only covariance cannot supply uncertainty for the
      // normalized common intercept in the fitted level.
      let result = &state.result;
      let model = result.normalized_level.as_ref().ok_or_else(|| {
        failed(
          result
            .normalized_level_unavailable_reason
            .as_deref()
            .unwrap_or("FE xb uncertainty requires the normalized level covariance"),
        )
      })?;
      (
        result.within.parameter_names.as_slice(),
        &[][..],
        true,
        model.parameters.len(),
        LinearIndexInference::new(model.clone(), level),
      )
    } else if let Some(EstimationState::QuantileFit(state)) = &self.estimation {
      (
        state.predictors.as_slice(),
        &[][..],
        state.include_intercept,
        state.coefficients.len(),
        state.index_inference(level),
      )
    } else if let Some(state) = survey {
      (
        state.predictors.as_slice(),
        &[][..],
        true,
        state.fit.coefficients.len(),
        state.fit.index_inference(level),
      )
    } else {
      let state = self
        .linear_state()
        .ok_or_else(|| failed("requires a compatible regression fit. See help predict"))?;
      (
        state.predictors.as_slice(),
        state.design_terms.as_slice(),
        state.include_intercept,
        state.result.coefficients.len(),
        LinearIndexInference::new(
          PostEstimationModel::from_least_squares(&state.result),
          level,
        ),
      )
    };
    let fit = fit.map_err(failed)?;
    statistics::prediction_targets(&dataset, command)?;
    // Only current structural variables enter prediction. Survey roles,
    // instruments, original outcomes and any cluster keys are fit-time only.
    let fallback;
    let terms = if design_terms.is_empty() {
      fallback = predictors
        .iter()
        .map(|name| LinearDesignTerm::Continuous { name: name.clone() })
        .collect::<Vec<_>>();
      fallback.as_slice()
    } else {
      design_terms
    };
    let mut names = regress_design::design_input_variables(terms);
    let design_cells = names.len();
    if let Some(term) = fixed {
      // Keep a separate position even when the same column is a regressor.
      names.push(term.variable().to_owned());
    }
    let missing = names
      .iter()
      .filter(|n| !dataset.columns.iter().any(|c| c.name == **n))
      .cloned()
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }
    let numeric = |name: &str| {
      dataset
        .columns
        .iter()
        .any(|c| c.name == name && is_numeric_data_type(&c.data_type))
    };
    if fixed.is_some_and(|term| !numeric(term.variable())) {
      return Err(failed("offset or exposure must still be numeric"));
    }
    for term in terms {
      let valid = match term {
        LinearDesignTerm::Continuous { name } => numeric(name),
        LinearDesignTerm::ContinuousInteraction { first, second } => {
          numeric(first) && numeric(second)
        }
        LinearDesignTerm::Factor { .. } | LinearDesignTerm::FactorInteraction { .. } => true,
      };
      if !valid {
        return Err(failed("continuous regressors must still be numeric"));
      }
    }
    let p =
      terms.iter().map(LinearDesignTerm::width).sum::<usize>() + usize::from(include_intercept);
    if p != count {
      return Err(failed(
        "retained design width differs from coefficient count",
      ));
    }
    let work = dataset
      .row_count
      .saturating_mul(p as u64)
      .saturating_mul(p as u64);
    if gee.is_some() && (dataset.row_count > 40_000 || work > 20_000_000) {
      return Err(failed(
        "GEE prediction requires rows<=40000 and rows*K^2<=20000000",
      ));
    }
    if work > 100_000_000 {
      return Err(failed(
        "linear uncertainty is limited to 100000000 current rows times squared parameter count",
      ));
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
    let mut output = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &format!("SELECT {select} FROM {ACTIVE_TABLE}"),
        |row| {
          let cells = (0..design_cells)
            .map(|i| {
              row
                .cell(i)
                .map_err(|_| failed("could not read prediction cell"))
            })
            .collect::<Result<Vec<_>, _>>()?;
          let Some(mut x) = regress_design::expand_current_row(terms, include_intercept, &cells)?
          else {
            output.push((None, None, None));
            return Ok(());
          };
          if include_intercept {
            x.insert(0, 1.);
          }
          let mut offset = 0.;
          if let Some(term) = fixed {
            let cell = row
              .cell(design_cells)
              .map_err(|_| failed("could not read offset or exposure"))?;
            let value = cell_to_f64(cell).filter(|x| x.is_finite());
            offset = match (term, value) {
              (CountFixedTerm::Offset(_), Some(x)) => x,
              (CountFixedTerm::Exposure(_), Some(x)) if x > 0. => x.ln(),
              _ => {
                output.push((None, None, None));
                return Ok(());
              }
            };
          }
          let score = fit.predict_with_offset(&x, offset).map_err(failed)?;
          let score = match model {
            _ if mean && log_mean => score.exp_mean().map_err(failed)?,
            Some(link) if probability => link.probability(score).map_err(failed)?,
            _ => score,
          };
          output.push(if let Some((lower, upper)) = score.interval {
            (Some(score.estimate), Some(lower), Some(upper))
          } else if se {
            (Some(score.standard_error), None, None)
          } else {
            (Some(score.estimate), None, None)
          });
          Ok(())
        },
        failed,
      )?;
    self.publish_prediction_columns(command, dataset, output)
  }
}

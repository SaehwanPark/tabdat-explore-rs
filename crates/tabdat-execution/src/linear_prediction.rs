use crate::*;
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
    let se = command.kind == PredictKind::LinearIndexStandardError;
    if se == command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
    {
      return Err(failed("use stdp, xb se or xb interval [level(95)]"));
    }
    let level = command
      .level
      .parse::<f64>()
      .map_err(|_| failed("invalid confidence level"))?;
    if se && level != 95. {
      return Err(failed("level requires interval"));
    }

    let dataset = self
      .active_dataset
      .clone()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    let state = self
      .linear_state()
      .ok_or_else(|| failed("requires a regress or ivregress 2sls fit"))?;
    statistics::prediction_targets(&dataset, command)?;
    // IV uses the observed current structural variables. Instruments, weights,
    // original outcomes and any cluster or selection variables are fit-time only.
    let fallback;
    let terms = if state.design_terms.is_empty() {
      fallback = state
        .predictors
        .iter()
        .map(|name| LinearDesignTerm::Continuous { name: name.clone() })
        .collect::<Vec<_>>();
      fallback.as_slice()
    } else {
      &state.design_terms
    };
    let names = regress_design::design_input_variables(terms);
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
    let p = terms.iter().map(LinearDesignTerm::width).sum::<usize>()
      + usize::from(state.include_intercept);
    if p != state.result.coefficients.len() {
      return Err(failed(
        "retained design width differs from coefficient count",
      ));
    }
    if dataset
      .row_count
      .saturating_mul(p as u64)
      .saturating_mul(p as u64)
      > 100_000_000
    {
      return Err(failed(
        "linear uncertainty is limited to 100000000 current rows times squared parameter count",
      ));
    }
    let fit = LinearIndexInference::new(
      PostEstimationModel::from_least_squares(&state.result),
      command.interval.then_some(level),
    )
    .map_err(failed)?;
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
          let cells = (0..names.len())
            .map(|i| {
              row
                .cell(i)
                .map_err(|_| failed("could not read prediction cell"))
            })
            .collect::<Result<Vec<_>, _>>()?;
          let Some(mut x) =
            regress_design::expand_current_row(terms, state.include_intercept, &cells)?
          else {
            output.push((None, None, None));
            return Ok(());
          };
          if state.include_intercept {
            x.insert(0, 1.);
          }
          let score = fit.predict(&x).map_err(failed)?;
          output.push(if let Some((lower, upper)) = score.interval {
            (Some(score.estimate), Some(lower), Some(upper))
          } else {
            (Some(score.standard_error), None, None)
          });
          Ok(())
        },
        failed,
      )?;
    self.publish_prediction_columns(command, dataset, output)
  }
}

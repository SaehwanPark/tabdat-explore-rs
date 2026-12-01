use crate::*;
use tabdat_data::{ImputationSummaryRow, ImputationTraceRow};
use tabdat_stats::{
  EstimationProblem, GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT, GAUSSIAN_DIAGNOSTIC_PARAMETERS,
  GAUSSIAN_IMPUTATION_RNG, GaussianImputationOptions, ImputationFitMoments,
  MAX_GAUSSIAN_IMPUTATION_ROWS, fit_binary_logit, fit_least_squares, impute_joint_gaussian,
  impute_joint_gaussian_with_diagnostics, pool_imputation_moments,
};

fn failed(message: impl Into<String>) -> RuntimeError {
  RuntimeError::GaussianImputationFailed(message.into())
}

impl Session {
  pub(crate) fn execute_gaussian_imputation(
    &mut self,
    command: &GaussianImputationCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let source = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "mi" })?;
    let table_names = [
      command.completed_table.as_str(),
      command.estimates_table.as_str(),
    ];
    let trace_name = command
      .diagnostics
      .as_ref()
      .map(|diagnostics| diagnostics.trace_table.as_str());
    if table_names[0] == table_names[1]
      || table_names.iter().any(|name| {
        tabdat_language::validate_named_table_name(name).is_err()
          || self.named_tables.contains_key(*name)
      })
      || trace_name.is_some_and(|name| {
        table_names.contains(&name)
          || tabdat_language::validate_named_table_name(name).is_err()
          || self.named_tables.contains_key(name)
      })
    {
      return Err(failed(if trace_name.is_some() {
        "into() requires three fresh named tables"
      } else {
        "into() requires two fresh named tables"
      }));
    }
    let variables = [
      command.id.as_str(),
      command.outcome.as_str(),
      command.predictors[0].as_str(),
      command.predictors[1].as_str(),
    ];
    let id_column = source
      .columns
      .iter()
      .find(|column| column.name == command.id);
    if id_column.is_none_or(|column| column.data_type != "BIGINT") {
      return Err(failed("id() requires an existing BIGINT column"));
    }
    if variables[1..]
      .iter()
      .any(|name| !source.columns.iter().any(|column| column.name == *name))
    {
      return Err(failed(
        "outcome and predictor columns must exist in the active dataset",
      ));
    }
    let backend = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::BackendInitialization)?;
    let fields = variables.map(quote_identifier).join(", ");
    let query = format!(
      "SELECT {fields} FROM {ACTIVE_TABLE} ORDER BY {} LIMIT {}",
      quote_identifier(variables[0]),
      MAX_GAUSSIAN_IMPUTATION_ROWS + 1,
    );
    let mut ids = Vec::new();
    let mut observations = Vec::new();
    backend.visit_rows(
      &query,
      |row| {
        let id = match row.cell(0) {
          Ok(CellValue::SignedInteger(id)) => i64::try_from(*id)
            .map_err(|_| failed("id() values must be nonmissing BIGINT values"))?,
          _ => return Err(failed("id() values must be nonmissing BIGINT values")),
        };
        if ids.last() == Some(&id) {
          return Err(failed("id() values must be unique"));
        }
        let mut values = [None; 3];
        for (index, value) in values.iter_mut().enumerate() {
          match row.cell(index + 1) {
            Ok(CellValue::Null) => {}
            Ok(cell) => {
              *value = Some(
                cell_to_f64(cell)
                  .ok_or_else(|| failed("outcome and predictors must be numeric"))?,
              );
            }
            Err(_) => return Err(failed("outcome and predictors must be numeric")),
          }
        }
        ids.push(id);
        observations.push(values);
        Ok(())
      },
      failed,
    )?;
    if command.analysis == GaussianImputationAnalysis::Logit
      && (observations
        .iter()
        .any(|row| !matches!(row[0], Some(0.0 | 1.0)))
        || [0.0, 1.0]
          .iter()
          .any(|y| !observations.iter().any(|row| row[0] == Some(*y))))
    {
      return Err(failed(
        "logit requires a fully observed 0/1 outcome with both values",
      ));
    }
    let options = GaussianImputationOptions {
      seed: command.seed,
      imputations: command.imputations,
      burnin: command.burnin,
      thin: command.thin,
    };
    let (sampled, chain_diagnostics) = if let Some(request) = command.diagnostics.as_ref() {
      let (sampled, diagnostics) =
        impute_joint_gaussian_with_diagnostics(&observations, options, request.draws)
          .map_err(|error| failed(error.to_string()))?;
      (sampled, Some(diagnostics))
    } else {
      (
        impute_joint_gaussian(&observations, options).map_err(|error| failed(error.to_string()))?,
        None,
      )
    };

    let mut summaries = Vec::with_capacity(sampled.datasets.len() * 3);
    let mut joint_fits = command
      .joint
      .then(|| Vec::with_capacity(sampled.datasets.len()));
    let analysis = command.analysis;
    let complete_df =
      (analysis == GaussianImputationAnalysis::Ols).then_some((ids.len() - 3) as i64);
    for (index, draw) in sampled.datasets.iter().enumerate() {
      let problem = EstimationProblem::new(
        &command.outcome,
        command.predictors.to_vec(),
        draw.iter().map(|row| row[0]).collect(),
        draw.iter().map(|row| vec![row[1], row[2]]).collect(),
      );
      let (coefficients, covariance) = problem
        .and_then(|problem| match analysis {
          GaussianImputationAnalysis::Ols => fit_least_squares(&problem).map(|fit| {
            let coefficients = fit
              .coefficients
              .into_iter()
              .map(|c| (c.name, c.value, c.standard_error))
              .collect::<Vec<_>>();
            (coefficients, fit.covariance.matrix)
          }),
          GaussianImputationAnalysis::Logit => fit_binary_logit(&problem).map(|fit| {
            let coefficients = fit
              .coefficients
              .into_iter()
              .map(|c| (c.name, c.value, Some(c.standard_error)))
              .collect();
            (coefficients, fit.covariance)
          }),
        })
        .map_err(|error| {
          failed(format!(
            "{} on imputation {} failed: {error}",
            analysis.name(),
            index + 1
          ))
        })?;
      if let Some(fits) = &mut joint_fits {
        if coefficients.len() != 3
          || covariance.len() != 3
          || covariance.iter().any(|row| row.len() != 3)
        {
          return Err(failed(
            "joint pooling requires three coefficients and their covariance",
          ));
        }
        fits.push(ImputationFitMoments {
          estimates: std::array::from_fn(|i| coefficients[i].1),
          covariance: std::array::from_fn(|i| std::array::from_fn(|j| covariance[i][j])),
        });
      }
      for (parameter, estimate, standard_error) in coefficients {
        let standard_error = standard_error
          .filter(|se| se.is_finite() && *se > 0.0)
          .ok_or_else(|| {
            failed(format!(
              "{} on imputation {} has an unresolved standard error",
              analysis.name(),
              index + 1
            ))
          })?;
        if !estimate.is_finite() {
          return Err(failed(format!(
            "{} on imputation {} has a nonfinite estimate",
            analysis.name(),
            index + 1
          )));
        }
        summaries.push(ImputationSummaryRow {
          imputation: (index + 1) as i64,
          parameter,
          estimate,
          standard_error,
          complete_df,
        });
      }
    }
    let joint = if let Some(fits) = joint_fits {
      let [first, second] = command.predictors.clone();
      Some(GaussianImputationJointResult {
        parameter_names: ["intercept".to_owned(), first, second],
        moments: pool_imputation_moments(&fits).map_err(|error| failed(error.to_string()))?,
      })
    } else {
      None
    };
    let trace_rows = if let (Some(request), Some(diagnostics)) =
      (command.diagnostics.as_ref(), chain_diagnostics.as_ref())
    {
      if diagnostics.traces.len() != GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT
        || diagnostics
          .traces
          .iter()
          .any(|trace| trace.len() != request.draws)
      {
        return Err(failed(
          "diagnostic chains returned an unexpected draw count",
        ));
      }
      diagnostics
        .traces
        .iter()
        .enumerate()
        .flat_map(|(chain, trace)| {
          trace.iter().enumerate().map(move |(draw, parameters)| {
            Ok(ImputationTraceRow {
              chain: i64::try_from(chain + 1)
                .map_err(|_| failed("diagnostic chain index overflowed"))?,
              sweep: i64::try_from(command.burnin + draw + 1)
                .map_err(|_| failed("diagnostic sweep index overflowed"))?,
              parameters: *parameters,
            })
          })
        })
        .collect::<Result<Vec<_>, RuntimeError>>()?
    } else {
      Vec::new()
    };
    let diagnostic_metrics = chain_diagnostics
      .as_ref()
      .map(|diagnostics| diagnostics.metrics.clone());
    let (completed, estimates, trace) = backend
      .create_imputation_tables_with_trace(
        table_names,
        trace_name,
        variables,
        &ids,
        &sampled.datasets,
        &summaries,
        &trace_rows,
      )
      .map_err(|_| failed("could not publish the completed datasets and estimates"))?;
    self.label_metadata = LabelMetadata::default();
    self.active_dataset = Some(completed.clone());
    self.active_table_name = Some(command.completed_table.clone());
    self
      .named_tables
      .insert(command.completed_table.clone(), completed.clone());
    self
      .named_tables
      .insert(command.estimates_table.clone(), estimates.clone());
    let diagnostics = if let Some(request) = command.diagnostics.as_ref() {
      let trace = trace.expect("diagnostic publication must return its trace metadata");
      let metrics = diagnostic_metrics.expect("diagnostic publication must return its metrics");
      Some(GaussianImputationDiagnosticsResult {
        trace,
        chains: GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT,
        draws_per_chain: request.draws,
        variables: [
          command.outcome.clone(),
          command.predictors[0].clone(),
          command.predictors[1].clone(),
        ],
        parameter_names: std::array::from_fn(|index| {
          GAUSSIAN_DIAGNOSTIC_PARAMETERS[index].to_owned()
        }),
        metrics,
      })
    } else {
      None
    };
    if let Some(diagnostics) = &diagnostics {
      self.named_tables.insert(
        command
          .diagnostics
          .as_ref()
          .expect("diagnostics metadata must accompany a trace")
          .trace_table
          .clone(),
        diagnostics.trace.clone(),
      );
    }
    Ok(ExecutionResult::GaussianImputation(
      GaussianImputationResult {
        completed,
        estimates,
        input_rows: observations.len(),
        complete_cases: sampled.complete_cases,
        missing_first_predictor: observations.iter().filter(|row| row[1].is_none()).count(),
        missing_second_predictor: observations.iter().filter(|row| row[2].is_none()).count(),
        missing_both_predictors: observations
          .iter()
          .filter(|row| row[1].is_none() && row[2].is_none())
          .count(),
        imputations: command.imputations,
        burnin: command.burnin,
        thin: command.thin,
        sweeps: sampled.sweeps,
        seed: command.seed,
        rng: GAUSSIAN_IMPUTATION_RNG.to_owned(),
        analysis,
        joint,
        diagnostics,
      },
    ))
  }
}

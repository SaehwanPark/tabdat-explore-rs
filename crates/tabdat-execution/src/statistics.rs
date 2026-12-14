use crate::*;
use regress_design::{
  ObservedFactor, ObservedTermValue, RegressTerm, expand_design, parse_regress_terms,
};

/// Reject collisions on all requested names before scoring current rows.
pub(crate) fn prediction_targets(
  data: &DatasetInfo,
  c: &PredictCommand,
) -> Result<Vec<String>, RuntimeError> {
  if c.saving.is_some() {
    return Ok(Vec::new());
  }
  let name = &c.target_variable;
  let mut targets = vec![name.clone()];
  if c.interval {
    targets.extend([format!("{name}_lower"), format!("{name}_upper")]);
  }
  if c.std {
    targets.push(format!("{name}_std"));
  }
  for target in &targets {
    if let Some(col) = data
      .columns
      .iter()
      .find(|col| col.name.eq_ignore_ascii_case(target))
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: col.name.clone(),
      });
    }
  }
  Ok(targets)
}

pub(crate) type PredictionOutput = (Option<f64>, Option<f64>, Option<f64>);

pub(crate) struct PreparedRegression {
  pub problem: tabdat_stats::EstimationProblem,
  pub design_terms: Vec<LinearDesignTerm>,
}

#[derive(Clone, Copy)]
enum NormalTarget<'a> {
  Gmm(&'a LinearGmmFit),
  Gee(&'a tabdat_stats::GaussianGeeInference),
  Ph(tabdat_stats::PhInference<'a>),
  Quantile(&'a tabdat_stats::QuantileResult),
  Re(&'a tabdat_stats::RandomEffectsResult),
  Binary(&'a tabdat_stats::BinaryMleResult),
  PanelPoisson(tabdat_stats::PanelPoissonInference<'a>),
  Poisson(&'a tabdat_stats::PoissonResult),
  Nb2(&'a tabdat_stats::Nb2Result),
  Sur(&'a tabdat_stats::LinearSystemFit),
}

impl NormalTarget<'_> {
  fn parameter_names(self) -> Vec<String> {
    match self {
      Self::PanelPoisson(model) => model.parameter_names(),
      Self::Gmm(fit) => fit.result.parameter_names.clone(),
      Self::Gee(result) => result.parameter_names(),
      Self::Ph(result) => result.parameter_names(),
      Self::Quantile(result) => result.covariance_parameter_names.clone(),
      Self::Re(result) => result.gls.parameter_names.clone(),
      Self::Sur(result) => result.parameter_names(),
      Self::Binary(result) => result
        .coefficients
        .iter()
        .map(|coefficient| coefficient.name.clone())
        .collect(),
      Self::Poisson(result) => result
        .coefficients
        .iter()
        .map(|coefficient| coefficient.name.clone())
        .collect(),
      Self::Nb2(result) => result
        .coefficients
        .iter()
        .map(|coefficient| coefficient.name.clone())
        .collect(),
    }
  }

  fn linear_combination(
    self,
    weights: &[f64],
    offset: f64,
    confidence_level: f64,
  ) -> Result<tabdat_stats::NormalLinearCombinationInferenceResult, tabdat_stats::StatsError> {
    match self {
      Self::Binary(result) => {
        tabdat_stats::binary_linear_combination(result, weights, offset, confidence_level)
      }
      Self::PanelPoisson(model) => model.lincom(weights, offset, confidence_level),
      Self::Gmm(fit) => fit.result.lincom(weights, offset, confidence_level),
      Self::Gee(result) => result.lincom(weights, offset, confidence_level),
      Self::Ph(result) => result.lincom(weights, offset, confidence_level),
      Self::Quantile(result) => result.lincom(weights, offset, confidence_level),
      Self::Re(result) => result.lincom(weights, offset, confidence_level),
      Self::Sur(result) => result.lincom(weights, offset, confidence_level),
      Self::Poisson(result) => {
        tabdat_stats::poisson_linear_combination(result, weights, offset, confidence_level)
      }
      Self::Nb2(result) => {
        tabdat_stats::nb2_linear_combination(result, weights, offset, confidence_level)
      }
    }
  }
  fn test(
    self,
    r_matrix: &[Vec<f64>],
    r_vector: &[f64],
  ) -> Result<tabdat_stats::WaldChiSquareTestResult, tabdat_stats::StatsError> {
    match self {
      Self::PanelPoisson(model) => model.test(r_matrix, r_vector),
      Self::Gmm(fit) => fit.result.test(r_matrix, r_vector),
      Self::Gee(result) => result.test(r_matrix, r_vector),
      Self::Ph(result) => result.test(r_matrix, r_vector),
      Self::Quantile(result) => result.test(r_matrix, r_vector),
      Self::Re(result) => result.test(r_matrix, r_vector),
      Self::Sur(result) => result.test(r_matrix, r_vector),
      Self::Binary(result) => tabdat_stats::binary_wald_test(result, r_matrix, r_vector),
      Self::Poisson(result) => tabdat_stats::poisson_wald_test(result, r_matrix, r_vector),
      Self::Nb2(result) => tabdat_stats::nb2_wald_test(result, r_matrix, r_vector),
    }
  }
}

impl Session {
  /// Execute a linear regression command (OLS, WLS, GLS, robust, cluster).
  pub fn execute_regress(
    &mut self,
    command: &RegressCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.execute_regression_sample(command, None)
  }

  pub(crate) fn execute_regress_query(
    &mut self,
    command: &RegressCommand,
    condition: &GenerateExpression,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.execute_regression_sample(command, Some(condition))
  }

  pub(crate) fn prepare_regression_problem(
    &self,
    command: &RegressCommand,
    condition: Option<&GenerateExpression>,
    exact_cluster_keys: bool,
  ) -> Result<tabdat_stats::EstimationProblem, RuntimeError> {
    self
      .prepare_regression_design(command, condition, exact_cluster_keys)
      .map(|prepared| prepared.problem)
  }

  pub(crate) fn prepare_regression_design(
    &self,
    command: &RegressCommand,
    condition: Option<&GenerateExpression>,
    exact_cluster_keys: bool,
  ) -> Result<PreparedRegression, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "regress" })?
      .clone();
    let terms = parse_regress_terms(&command.predictors)?;

    let predicate = condition
      .map(|condition| {
        let predicate = bounded_expression_to_assert(condition)
          .ok_or(RuntimeError::RegressUnsupportedPredicate)?;
        let unknown = expression_identifiers(&predicate)
          .into_iter()
          .filter(|name| !dataset.columns.iter().any(|column| column.name == *name))
          .collect::<Vec<_>>();
        if !unknown.is_empty() {
          return Err(RuntimeError::RegressUnknownVariable { variables: unknown });
        }
        let domain = expression_domain(&predicate, &dataset).map_err(|error| match error {
          RuntimeError::AssertTypeMismatch { message } => {
            RuntimeError::RegressPredicateTypeMismatch { message }
          }
          other => other,
        })?;
        if !matches!(domain, ExpressionDomain::Boolean | ExpressionDomain::Null) {
          return Err(RuntimeError::RegressRequiresBoolean);
        }
        compile_assert_expression(&predicate, &dataset).map_err(|_| RuntimeError::RegressFailed {
          message: "could not compile predicate".into(),
        })
      })
      .transpose()?;

    let mut referenced_variables = Vec::new();
    referenced_variables.push(command.outcome.clone());
    referenced_variables.extend(
      terms
        .iter()
        .flat_map(|term| term.variables().into_iter().map(str::to_owned)),
    );
    if let Some(w) = &command.weight_variable {
      referenced_variables.push(w.clone());
    }
    if let Some(c) = &command.cluster_variable {
      referenced_variables.push(c.clone());
    }

    let column_types: HashMap<&str, &str> = dataset
      .columns
      .iter()
      .map(|col| (col.name.as_str(), col.data_type.as_str()))
      .collect();

    let missing = referenced_variables
      .iter()
      .filter(|var| !column_types.contains_key(var.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      return Err(RuntimeError::RegressUnknownVariable { variables: missing });
    }

    if exact_cluster_keys && let Some(key) = &command.cluster_variable {
      let data_type = column_types[key.as_str()];
      if !is_numeric_data_type(data_type) && !matches!(data_type, "VARCHAR" | "BOOLEAN") {
        return Err(RuntimeError::BootstrapFailed(
          "cluster keys must be numeric, text or boolean".into(),
        ));
      }
    }

    // Verify outcome, continuous predictors, and weight (if present) are numeric.
    // Factor variables are explicitly categorical and may be text/boolean/numeric.
    let mut numeric_candidates = Vec::new();
    numeric_candidates.push(command.outcome.clone());
    numeric_candidates.extend(terms.iter().flat_map(|term| match term {
      RegressTerm::Continuous { name } => vec![name.clone()],
      RegressTerm::ContinuousInteraction { first, second } => {
        vec![first.clone(), second.clone()]
      }
      RegressTerm::Factor { .. } | RegressTerm::FactorInteraction { .. } => Vec::new(),
    }));
    if let Some(w) = &command.weight_variable {
      numeric_candidates.push(w.clone());
    }

    let non_numeric = numeric_candidates
      .iter()
      .filter(|var| {
        column_types
          .get(var.as_str())
          .is_none_or(|data_type| !is_numeric_data_type(data_type))
      })
      .cloned()
      .collect::<Vec<_>>();
    if !non_numeric.is_empty() {
      return Err(RuntimeError::RegressRequiresNumeric {
        variables: non_numeric,
      });
    }

    let invalid_factors = terms
      .iter()
      .filter_map(|term| match term {
        RegressTerm::Factor { variable, .. } => {
          let data_type = column_types[variable.as_str()];
          (!is_numeric_data_type(data_type) && !matches!(data_type, "VARCHAR" | "BOOLEAN"))
            .then_some(variable.clone())
        }
        _ => None,
      })
      .collect::<Vec<_>>();
    if !invalid_factors.is_empty() {
      return Err(RuntimeError::RegressFailed {
        message: format!(
          "factor variables must be text, boolean, or numeric codes: {}",
          invalid_factors.join(", ")
        ),
      });
    }

    let backend = self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "regress" })?;

    // Prepare SELECT query
    let mut select_columns = Vec::new();
    select_columns.push(quote_identifier(&command.outcome));
    for term in &terms {
      select_columns.extend(term.variables().into_iter().map(quote_identifier));
    }
    if let Some(c) = &command.cluster_variable {
      select_columns.push(quote_identifier(c));
    }
    if let Some(w) = &command.weight_variable {
      select_columns.push(quote_identifier(w));
    }

    // Project the flag rather than filtering SQL rows: sample indices and total_rows
    // must still refer to the original active relation, including excluded rows.
    let selection_idx = predicate.as_ref().map(|predicate| {
      let index = select_columns.len();
      select_columns.push(format!("({predicate})"));
      index
    });
    let select_sql = select_columns.join(", ");
    // The backend sets preserve_insertion_order=true. A plain SELECT projection
    // preserves this physical sample order, including bootstrap index mapping.
    let query = format!("SELECT {select_sql} FROM {ACTIVE_TABLE}");

    let predictor_input_count: usize = terms.iter().map(|term| term.variables().len()).sum();
    let has_cluster = command.cluster_variable.is_some();
    let has_weight = command.weight_variable.is_some();
    let cluster_idx = 1 + predictor_input_count;
    let weight_idx = 1 + predictor_input_count + if has_cluster { 1 } else { 0 };

    let mut total_rows = 0usize;
    let mut retained_indices = Vec::new();
    let mut response = Vec::new();
    let mut raw_terms = Vec::new();
    let mut cluster_groups = Vec::new();
    let mut weights = Vec::new();

    backend.visit_rows(
      &query,
      |row| {
        let row_idx = total_rows;
        total_rows += 1;
        if let Some(index) = selection_idx {
          match read_owned_cell(row, index, true, "could not read predicate cell")? {
            CellValue::Boolean(true) => {}
            CellValue::Boolean(false) | CellValue::Null => return Ok(()),
            _ => {
              return Err(RuntimeError::RegressFailed {
                message: "predicate did not produce boolean or NULL".into(),
              });
            }
          }
        }

        // Extract outcome
        let outcome_cell = read_owned_cell(row, 0, true, "could not read outcome cell")?;
        let outcome_val = match cell_to_f64(outcome_cell) {
          Some(v) if v.is_finite() => v,
          _ => return Ok(()),
        };

        // Extract ordered terms. Factor cells retain their type so prediction
        // can reconstruct the same category comparisons.
        let mut term_values = Vec::with_capacity(terms.len());
        let mut terms_valid = true;
        let mut input_index = 0usize;
        for term in &terms {
          match term {
            RegressTerm::FactorInteraction { .. } => term_values.push(ObservedTermValue::Derived),
            RegressTerm::Continuous { .. } => {
              let cell =
                read_owned_cell(row, 1 + input_index, true, "could not read predictor cell")?;
              input_index += 1;
              match cell_to_f64(cell) {
                Some(value) if value.is_finite() => {
                  term_values.push(ObservedTermValue::Continuous(value));
                }
                _ => {
                  terms_valid = false;
                  break;
                }
              }
            }
            RegressTerm::ContinuousInteraction { .. } => {
              let first_cell = read_owned_cell(
                row,
                1 + input_index,
                true,
                "could not read first interaction predictor cell",
              )?;
              let second_cell = read_owned_cell(
                row,
                2 + input_index,
                true,
                "could not read second interaction predictor cell",
              )?;
              input_index += 2;
              let (Some(first), Some(second)) = (
                cell_to_f64(first_cell).filter(|value| value.is_finite()),
                cell_to_f64(second_cell).filter(|value| value.is_finite()),
              ) else {
                terms_valid = false;
                break;
              };
              let product = first * second;
              if product.is_finite() {
                term_values.push(ObservedTermValue::Interaction(product));
              } else {
                terms_valid = false;
                break;
              }
            }
            RegressTerm::Factor { .. } => {
              let cell = read_owned_cell(
                row,
                1 + input_index,
                true,
                "could not read factor predictor cell",
              )?;
              input_index += 1;
              match ObservedFactor::from_cell(cell)? {
                Some(value) => term_values.push(ObservedTermValue::Factor(value)),
                None => {
                  terms_valid = false;
                  break;
                }
              }
            }
          }
        }
        if !terms_valid {
          return Ok(());
        }

        // Extract cluster if present
        let cluster_val = if has_cluster {
          let cell = read_owned_cell(row, cluster_idx, true, "could not read cluster cell")?;
          let key = if exact_cluster_keys {
            bootstrap_cluster_key(cell)?
          } else {
            cell_to_string(cell)
          };
          match key {
            Some(s) => s,
            None => return Ok(()),
          }
        } else {
          String::new()
        };

        // Extract weight if present
        let weight_val = if has_weight {
          let cell = read_owned_cell(row, weight_idx, true, "could not read weight cell")?;
          let raw_w = match cell_to_f64(cell) {
            Some(v) if v.is_finite() => v,
            _ => return Ok(()),
          };
          match command.estimator {
            RegressEstimator::Wls => {
              if raw_w <= 0.0 {
                return Err(RuntimeError::RegressRequiresPositiveWeights);
              }
              raw_w
            }
            RegressEstimator::Gls => {
              if raw_w <= 0.0 {
                return Err(RuntimeError::RegressRequiresPositiveSigma);
              }
              1.0 / raw_w
            }
            RegressEstimator::Ols => raw_w,
          }
        } else {
          1.0
        };

        retained_indices.push(row_idx);
        response.push(outcome_val);
        raw_terms.push(term_values);
        if has_cluster {
          cluster_groups.push(cluster_val);
        }
        if has_weight {
          weights.push(weight_val);
        }
        Ok(())
      },
      |message| RuntimeError::RegressFailed { message },
    )?;

    if retained_indices.is_empty() {
      return Err(RuntimeError::RegressNoObservations);
    }

    let dropped_observations = total_rows - retained_indices.len();
    let sample = tabdat_stats::EstimationSample::new(
      retained_indices,
      total_rows,
      dropped_observations,
      has_weight.then_some(weights.clone()),
      has_cluster.then_some(cluster_groups),
    )
    .map_err(|e| RuntimeError::RegressFailed {
      message: e.to_string(),
    })?;

    let expanded = expand_design(&terms, &raw_terms, command.include_intercept)?;
    // Retained design metadata is additive: a purely continuous fit keeps the
    // established JSON/state shape, so only designs with an explicit factor
    // record their terms.
    let design_terms = if regress_design::has_explicit_design_terms(&expanded.design_terms) {
      expanded.design_terms
    } else {
      Vec::new()
    };
    let mut problem = tabdat_stats::EstimationProblem::new(
      command.outcome.clone(),
      expanded.parameter_names,
      response,
      expanded.design_matrix,
    )
    .map_err(|e| RuntimeError::RegressFailed {
      message: e.to_string(),
    })?
    .with_intercept(command.include_intercept)
    .with_sample(sample);

    if has_weight {
      problem = problem.with_weights(weights);
    }

    Ok(PreparedRegression {
      problem,
      design_terms,
    })
  }

  fn execute_regression_sample(
    &mut self,
    command: &RegressCommand,
    condition: Option<&GenerateExpression>,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let prepared = self.prepare_regression_design(command, condition, false)?;
    let problem = prepared.problem;
    let design_terms = prepared.design_terms;

    let covariance_type = if let Some(cluster_var) = &command.cluster_variable {
      tabdat_stats::CovarianceType::Cluster(cluster_var.clone())
    } else if command.robust {
      tabdat_stats::CovarianceType::RobustHc1
    } else {
      tabdat_stats::CovarianceType::NonRobust
    };

    let options = tabdat_stats::LeastSquaresOptions { covariance_type };
    let least_squares_result = tabdat_stats::fit_least_squares_with_options(&problem, &options)
      .map_err(|e| RuntimeError::RegressFailed {
        message: e.to_string(),
      })?;

    let predictor_names = problem.predictor_names.clone();
    self.estimation = Some(EstimationState::Linear(Box::new(LinearRegressionState {
      weight_variable: command.weight_variable.clone(),
      estimator: Some(
        match command.estimator {
          RegressEstimator::Ols => "ols",
          RegressEstimator::Wls => "wls",
          RegressEstimator::Gls => "gls",
        }
        .into(),
      ),
      outcome: command.outcome.clone(),
      predictors: predictor_names.clone(),
      predictor_design: problem.design_matrix,
      include_intercept: command.include_intercept,
      design_terms: design_terms.clone(),
      result: least_squares_result.clone(),
    })));

    let covariance_str = match &least_squares_result.covariance.covariance_type {
      tabdat_stats::CovarianceType::NonRobust => "nonrobust".to_string(),
      tabdat_stats::CovarianceType::RobustHc1 => "robust".to_string(),
      tabdat_stats::CovarianceType::Cluster(var) => format!("cluster({var})"),
    };
    let estimator_str = match command.estimator {
      RegressEstimator::Ols => "ols".to_string(),
      RegressEstimator::Wls => "wls".to_string(),
      RegressEstimator::Gls => "gls".to_string(),
    };

    let result = RegressionResult {
      outcome: command.outcome.clone(),
      predictors: predictor_names,
      estimator: estimator_str,
      covariance: covariance_str,
      observation_count: least_squares_result.fit_statistics.observation_count,
      include_intercept: command.include_intercept,
      r_squared: least_squares_result.fit_statistics.r_squared,
      adjusted_r_squared: least_squares_result.fit_statistics.adjusted_r_squared,
      root_mse: least_squares_result.fit_statistics.root_mse,
      coefficients: least_squares_result.coefficients.clone(),
      design_terms,
      first_stage: None,
      least_squares: least_squares_result,
    };

    Ok(ExecutionResult::Regression(Box::new(result)))
  }

  pub(crate) fn execute_ivregress(
    &mut self,
    command: &IvRegressCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    if command.estimator == IvEstimator::GeneralizedMethodOfMoments
      && !command.robust
      && command.cluster_variable.is_none()
    {
      return Err(RuntimeError::IvRegressUnsupportedEstimator {
        estimator: "gmm".to_owned(),
      });
    }
    let gmm = command.estimator == IvEstimator::GeneralizedMethodOfMoments;
    if gmm {
      let included = command.exogenous.len() + usize::from(command.include_intercept);
      if included + command.endogenous.len() > 8 || included + command.instruments.len() > 72 {
        return Err(RuntimeError::IvRegressFailed {
          message:
            "GMM permits up to 8 regressors and 72 instruments including the constant and controls"
              .into(),
        });
      }
    }
    if command.robust && command.cluster_variable.is_some() {
      return Err(RuntimeError::IvRegressConflictingCovariance);
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: "ivregress",
      })?
      .clone();

    let mut referenced_variables = Vec::new();
    referenced_variables.push(command.outcome.clone());
    referenced_variables.extend(command.exogenous.iter().cloned());
    referenced_variables.extend(command.endogenous.iter().cloned());
    referenced_variables.extend(command.instruments.iter().cloned());
    if let Some(cluster) = &command.cluster_variable {
      referenced_variables.push(cluster.clone());
    }
    let column_types = dataset
      .columns
      .iter()
      .map(|column| (column.name.as_str(), column.data_type.as_str()))
      .collect::<HashMap<_, _>>();
    let missing = referenced_variables
      .iter()
      .filter(|variable| !column_types.contains_key(variable.as_str()))
      .cloned()
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      return Err(RuntimeError::IvRegressUnknownVariable { variables: missing });
    }

    let mut numeric_variables = Vec::new();
    numeric_variables.push(command.outcome.clone());
    numeric_variables.extend(command.exogenous.iter().cloned());
    numeric_variables.extend(command.endogenous.iter().cloned());
    numeric_variables.extend(command.instruments.iter().cloned());
    let non_numeric = numeric_variables
      .iter()
      .filter(|variable| {
        column_types
          .get(variable.as_str())
          .is_none_or(|data_type| !is_numeric_data_type(data_type))
      })
      .cloned()
      .collect::<Vec<_>>();
    if !non_numeric.is_empty() {
      return Err(RuntimeError::IvRegressRequiresNumeric {
        variables: non_numeric,
      });
    }

    let backend = self.backend.as_ref().ok_or(RuntimeError::NoActiveDataset {
      command: "ivregress",
    })?;
    let mut select_columns = Vec::new();
    select_columns.push(quote_identifier(&command.outcome));
    select_columns.extend(command.exogenous.iter().map(|name| quote_identifier(name)));
    select_columns.extend(command.endogenous.iter().map(|name| quote_identifier(name)));
    select_columns.extend(
      command
        .instruments
        .iter()
        .map(|name| quote_identifier(name)),
    );
    if let Some(cluster) = &command.cluster_variable {
      select_columns.push(quote_identifier(cluster));
    }
    let query = format!("SELECT {} FROM {ACTIVE_TABLE}", select_columns.join(", "));
    let exogenous_count = command.exogenous.len();
    let endogenous_count = command.endogenous.len();
    let instrument_count = command.instruments.len();
    let endogenous_start = 1 + exogenous_count;
    let instrument_start = endogenous_start + endogenous_count;
    let cluster_index = instrument_start + instrument_count;
    let mut total_rows = 0usize;
    let mut retained_indices = Vec::new();
    let mut response = Vec::new();
    let mut exogenous = Vec::new();
    let mut endogenous = Vec::new();
    let mut instruments = Vec::new();
    let mut cluster_groups = Vec::new();

    backend.visit_rows(
      &query,
      |row| {
        let row_index = total_rows;
        total_rows += 1;
        let outcome = read_owned_cell(row, 0, true, "could not read IV outcome")?;
        let Some(outcome) = cell_to_f64(outcome).filter(|value| value.is_finite()) else {
          return Ok(());
        };
        let mut exogenous_row = Vec::with_capacity(exogenous_count);
        for column in 0..exogenous_count {
          let value = read_owned_cell(
            row,
            1 + column,
            true,
            "could not read IV exogenous regressor",
          )?;
          let Some(value) = cell_to_f64(value).filter(|value| value.is_finite()) else {
            return Ok(());
          };
          exogenous_row.push(value);
        }
        let mut endogenous_row = Vec::with_capacity(endogenous_count);
        for column in 0..endogenous_count {
          let value = read_owned_cell(
            row,
            endogenous_start + column,
            true,
            "could not read IV endogenous regressor",
          )?;
          let Some(value) = cell_to_f64(value).filter(|value| value.is_finite()) else {
            return Ok(());
          };
          endogenous_row.push(value);
        }
        let mut instrument_row = Vec::with_capacity(instrument_count);
        for column in 0..instrument_count {
          let value = read_owned_cell(
            row,
            instrument_start + column,
            true,
            "could not read excluded instrument",
          )?;
          let Some(value) = cell_to_f64(value).filter(|value| value.is_finite()) else {
            return Ok(());
          };
          instrument_row.push(value);
        }
        let cluster_group = if command.cluster_variable.is_some() {
          let value = read_owned_cell(row, cluster_index, true, "could not read IV cluster")?;
          let key = if command.estimator == IvEstimator::GeneralizedMethodOfMoments {
            bootstrap_cluster_key(value).map_err(|_| RuntimeError::IvRegressFailed {
              message: "cluster keys must be numeric, text or boolean".into(),
            })?
          } else {
            cell_to_string(value)
          };
          let Some(value) = key else {
            return Ok(());
          };
          Some(value)
        } else {
          None
        };

        if gmm && response.len() >= 10_000 {
          return Err(RuntimeError::IvRegressFailed {
            message: "linear GMM supports at most 10000 retained rows".into(),
          });
        }
        retained_indices.push(row_index);
        response.push(outcome);
        exogenous.push(exogenous_row);
        endogenous.push(endogenous_row);
        instruments.push(instrument_row);
        if let Some(group) = cluster_group {
          cluster_groups.push(group);
        }
        Ok(())
      },
      |message| RuntimeError::IvRegressFailed { message },
    )?;

    if retained_indices.is_empty() {
      return Err(RuntimeError::IvRegressNoObservations);
    }
    let sample = tabdat_stats::EstimationSample::new(
      retained_indices,
      total_rows,
      total_rows - response.len(),
      None,
      command.cluster_variable.is_some().then_some(cluster_groups),
    )
    .map_err(|error| RuntimeError::IvRegressFailed {
      message: error.to_string(),
    })?;
    let mut predictor_names = command.exogenous.clone();
    predictor_names.extend(command.endogenous.iter().cloned());
    let problem = tabdat_stats::InstrumentalVariablesProblem {
      outcome: command.outcome.clone(),
      exogenous_names: command.exogenous.clone(),
      endogenous_names: command.endogenous.clone(),
      instrument_names: command.instruments.clone(),
      response,
      exogenous,
      endogenous,
      instruments,
      include_intercept: command.include_intercept,
      sample: Some(sample),
    };
    if gmm {
      let result = tabdat_stats::fit_linear_two_step_gmm(&problem).map_err(|error| {
        RuntimeError::IvRegressFailed {
          message: error.to_string(),
        }
      })?;
      let fit = Box::new(LinearGmmFit {
        outcome: problem.outcome,
        instruments: problem.instrument_names,
        exogenous: problem.exogenous_names,
        include_intercept: problem.include_intercept,
        cluster_variable: command.cluster_variable.clone(),
        sample: problem.sample.expect("sample constructed above"),
        result,
      });
      if fit.cluster_variable.is_some() && !fit.include_intercept && fit.exogenous.is_empty() {
        self.estimation = Some(EstimationState::ClusterGmm(fit.clone()));
        return Ok(ExecutionResult::ClusterGmm(fit));
      }
      self.estimation = Some(EstimationState::LinearGmm(fit.clone()));
      return Ok(ExecutionResult::LinearGmm(fit));
    }
    let predictor_design = problem
      .exogenous
      .iter()
      .zip(&problem.endogenous)
      .map(|(exogenous, endogenous)| {
        exogenous
          .iter()
          .chain(endogenous)
          .copied()
          .collect::<Vec<_>>()
      })
      .collect::<Vec<_>>();
    let covariance_type = if let Some(cluster) = &command.cluster_variable {
      tabdat_stats::CovarianceType::Cluster(cluster.clone())
    } else if command.robust {
      tabdat_stats::CovarianceType::RobustHc1
    } else {
      tabdat_stats::CovarianceType::NonRobust
    };
    let iv_result = tabdat_stats::fit_two_stage_least_squares(
      &problem,
      &tabdat_stats::IvOptions { covariance_type },
    )
    .map_err(|error| RuntimeError::IvRegressFailed {
      message: error.to_string(),
    })?;

    self.estimation = Some(EstimationState::InstrumentalVariables(Box::new(
      InstrumentalVariablesState {
        linear: LinearRegressionState {
          estimator: Some("2sls".into()),
          weight_variable: None,
          outcome: command.outcome.clone(),
          predictors: predictor_names.clone(),
          predictor_design,
          include_intercept: command.include_intercept,
          design_terms: Vec::new(),
          result: iv_result.regression.clone(),
        },
        problem,
      },
    )));
    let covariance = match &iv_result.regression.covariance.covariance_type {
      tabdat_stats::CovarianceType::NonRobust => "nonrobust".to_owned(),
      tabdat_stats::CovarianceType::RobustHc1 => "robust".to_owned(),
      tabdat_stats::CovarianceType::Cluster(variable) => format!("cluster({variable})"),
    };
    let fit = &iv_result.regression.fit_statistics;
    Ok(ExecutionResult::Regression(Box::new(RegressionResult {
      outcome: command.outcome.clone(),
      predictors: predictor_names,
      estimator: "2sls".to_owned(),
      covariance,
      observation_count: fit.observation_count,
      include_intercept: command.include_intercept,
      r_squared: fit.r_squared,
      adjusted_r_squared: fit.adjusted_r_squared,
      root_mse: fit.root_mse,
      coefficients: iv_result.regression.coefficients.clone(),
      design_terms: Vec::new(),
      first_stage: Some(iv_result.first_stage),
      least_squares: iv_result.regression,
    })))
  }

  fn joint_quantile(&self) -> Option<&tabdat_stats::JointQuantileFit> {
    match &self.estimation {
      Some(EstimationState::JointQuantileFit(fit)) => Some(fit),
      _ => None,
    }
  }

  fn survey_regression(&self) -> Option<&tabdat_stats::SurveyRegression> {
    match &self.estimation {
      Some(EstimationState::SurveyRegression(result)) => Some(&result.fit),
      _ => None,
    }
  }

  fn normal_target(&self) -> Result<Option<NormalTarget<'_>>, &'static str> {
    use tabdat_stats::{PanelPoissonInference, PhInference};
    Ok(match &self.estimation {
      Some(EstimationState::ConditionalPoisson(state)) => Some(NormalTarget::PanelPoisson(
        PanelPoissonInference::Conditional(&state.result),
      )),
      Some(EstimationState::GammaPoisson(fit)) => Some(NormalTarget::PanelPoisson(
        PanelPoissonInference::Gamma(fit),
      )),
      Some(EstimationState::NormalPoisson(fit)) => Some(NormalTarget::PanelPoisson(
        PanelPoissonInference::Normal(fit),
      )),
      Some(EstimationState::LinearGmm(fit) | EstimationState::ClusterGmm(fit)) => {
        Some(NormalTarget::Gmm(fit))
      }
      Some(EstimationState::QuantileFit(state)) => Some(NormalTarget::Quantile(state)),
      Some(EstimationState::RandomEffects(state)) => Some(NormalTarget::Re(&state.result)),
      Some(EstimationState::Sureg(state)) => Some(NormalTarget::Sur(&state.fit.model)),
      Some(EstimationState::Reg3(state)) => Some(NormalTarget::Sur(&state.fit.model)),
      Some(EstimationState::Logit(state)) | Some(EstimationState::Probit(state)) => {
        Some(NormalTarget::Binary(&state.result))
      }
      Some(EstimationState::PoissonFit(state)) => Some(NormalTarget::Poisson(&state.result)),
      Some(EstimationState::NegativeBinomialFit(state)) => Some(NormalTarget::Nb2(&state.result)),
      Some(EstimationState::ExponentialFit(r)) => {
        Some(NormalTarget::Ph(PhInference::Exponential(r)))
      }
      Some(EstimationState::WeibullFit(r)) => Some(NormalTarget::Ph(PhInference::Weibull(r))),
      Some(EstimationState::GompertzFit(r)) => Some(NormalTarget::Ph(PhInference::Gompertz(r))),
      Some(EstimationState::CoxFit(r)) => Some(NormalTarget::Ph(PhInference::Cox(r))),
      _ => self
        .gee_fit()
        .map(|fit| fit.inference.map(NormalTarget::Gee))
        .transpose()?,
    })
  }

  fn inference_parameter_indices(
    &self,
    names: &[String],
    target: Option<NormalTarget<'_>>,
  ) -> HashMap<String, usize> {
    let mut indices = names
      .iter()
      .enumerate()
      .map(|(i, name)| (name.clone(), i))
      .collect::<HashMap<_, _>>();
    if matches!(
      self.estimation,
      Some(EstimationState::BetweenEffects(_) | EstimationState::SurveyRegression(_))
    ) && names.first().is_some_and(|s| s == "intercept")
    {
      indices.insert("_cons".into(), 0);
    }
    let has_intercept = match target {
      Some(NormalTarget::Ph(model)) => model.include_intercept(),
      Some(NormalTarget::Gmm(fit)) => fit.include_intercept,
      Some(NormalTarget::Quantile(model)) => model.include_intercept,
      Some(NormalTarget::Re(_)) => true,
      _ => false,
    };
    if has_intercept && names.first().is_some_and(|s| s == "intercept") {
      indices.entry("_cons".into()).or_insert(0);
    }
    indices
  }

  pub(crate) fn execute_lincom(
    &self,
    command: &LincomCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let normal_target = self
      .normal_target()
      .map_err(|message| RuntimeError::LincomFailed {
        message: message.into(),
      })?;
    if command.hazard_ratio && !matches!(normal_target, Some(NormalTarget::Ph(_))) {
      return Err(RuntimeError::LincomFailed {
        message: "lincom, hr requires a retained streg or stcox model".into(),
      });
    }
    if let Some(EstimationState::BayesMcmcFit(fit)) = &self.estimation {
      let names = fit
        .estimates
        .iter()
        .map(|e| e.name.clone())
        .collect::<Vec<_>>();
      let combination = affine_lincom_expression(
        &command.expression,
        &self.inference_parameter_indices(&names, normal_target),
        names.len(),
      )?;
      let contrast = fit
        .contrast(
          &format_lincom_expression(&command.expression),
          &combination.weights,
          combination.offset,
        )
        .map_err(|error| RuntimeError::LincomFailed {
          message: error.to_string(),
        })?;
      return Ok(ExecutionResult::BayesLincom(Box::new(contrast)));
    }
    let survey = self.survey_regression();
    let joint = self.joint_quantile();
    let post_estimation = if normal_target.is_none() && survey.is_none() && joint.is_none() {
      Some(
        self
          .linear_inference_model()
          .ok_or(RuntimeError::LincomRequiresPriorEstimation)?,
      )
    } else {
      None
    };
    let parameter_names = normal_target
      .map(NormalTarget::parameter_names)
      .or_else(|| survey.map(|fit| fit.parameter_names()))
      .or_else(|| joint.map(|fit| fit.report.bootstrap.covariance_parameter_names.clone()))
      .unwrap_or_else(|| {
        post_estimation
          .as_ref()
          .expect("non-count post-estimation model exists")
          .parameter_names
          .clone()
      });
    let parameter_indices = self.inference_parameter_indices(&parameter_names, normal_target);
    let combination = affine_lincom_expression(
      &command.expression,
      &parameter_indices,
      parameter_names.len(),
    )?;

    if let Some(target) = normal_target {
      if let NormalTarget::Ph(model) = target
        && command.hazard_ratio
      {
        let contrast = model
          .ratio(
            format_lincom_expression(&command.expression),
            &combination.weights,
            combination.offset,
          )
          .map_err(|error| RuntimeError::LincomFailed {
            message: error.to_string(),
          })?;
        return Ok(ExecutionResult::HazardContrast(Box::new(contrast)));
      }
      let inference = target
        .linear_combination(&combination.weights, combination.offset, 95.0)
        .map_err(|error| RuntimeError::LincomFailed {
          message: error.to_string(),
        })?;
      return Ok(ExecutionResult::Lincom(LincomResult {
        label: format_lincom_expression(&command.expression),
        estimate: inference.estimate,
        standard_error: inference.standard_error,
        statistic: inference.statistic.unwrap_or(f64::NAN),
        p_value: inference.p_value,
        ci_lower: inference.ci_lower,
        ci_upper: inference.ci_upper,
        ci_level: inference.confidence_level,
        df_residual: None,
        design_df: None,
      }));
    }

    let inference = if let Some(fit) = joint {
      fit.lincom(&combination.weights, combination.offset, 95.)
    } else if let Some(fit) = survey {
      fit.lincom(&combination.weights, combination.offset, 95.)
    } else {
      post_estimation
        .expect("linear inference model exists")
        .linear_combination_with_inference(&combination.weights, combination.offset, 95.0)
    }
    .map_err(|error| RuntimeError::LincomFailed {
      message: error.to_string(),
    })?;

    Ok(ExecutionResult::Lincom(LincomResult {
      label: format_lincom_expression(&command.expression),
      estimate: inference.estimate,
      standard_error: inference.standard_error,
      statistic: inference.statistic.unwrap_or(f64::NAN),
      p_value: inference.p_value,
      ci_lower: inference.ci_lower,
      ci_upper: inference.ci_upper,
      ci_level: inference.confidence_level,
      df_residual: Some(inference.degrees_of_freedom),
      design_df: survey.map(|fit| fit.summary.design_df),
    }))
  }
  pub(crate) fn execute_test(
    &self,
    command: &TestCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let wald_target = self
      .normal_target()
      .map_err(|message| RuntimeError::TestFailed {
        message: message.into(),
      })?;
    let survey = self.survey_regression();
    let joint = self.joint_quantile();
    let post_estimation = if wald_target.is_none() && survey.is_none() && joint.is_none() {
      Some(
        self
          .linear_inference_model()
          .ok_or(RuntimeError::TestRequiresPriorEstimation)?,
      )
    } else {
      None
    };
    if command.constraints.is_empty() {
      return Err(RuntimeError::TestFailed {
        message: "test command expects a list of variables or constraints".to_owned(),
      });
    }

    let parameter_names = wald_target
      .map(NormalTarget::parameter_names)
      .or_else(|| survey.map(|fit| fit.parameter_names()))
      .or_else(|| joint.map(|fit| fit.report.bootstrap.covariance_parameter_names.clone()))
      .unwrap_or_else(|| {
        post_estimation
          .as_ref()
          .expect("nonbinary post-estimation model exists")
          .parameter_names
          .clone()
      });
    let parameter_indices = self.inference_parameter_indices(&parameter_names, wald_target);
    let mut r_matrix = Vec::with_capacity(command.constraints.len());
    let mut r_vector = Vec::with_capacity(command.constraints.len());
    let mut constraints = Vec::with_capacity(command.constraints.len());
    for constraint in &command.constraints {
      let affine = affine_test_expression(constraint, &parameter_indices, parameter_names.len())
        .map_err(|message| RuntimeError::TestFailed { message })?;
      r_matrix.push(affine.weights);
      r_vector.push(-affine.offset);
      constraints.push(format_test_constraint(constraint));
    }

    if let Some(target) = wald_target {
      let wald = target
        .test(&r_matrix, &r_vector)
        .map_err(|error| RuntimeError::TestFailed {
          message: match error {
            tabdat_stats::StatsError::SingularMatrix(_) => {
              "constraints are collinear or singular".to_owned()
            }
            other => other.to_string(),
          },
        })?;
      return Ok(ExecutionResult::Test(TestResult {
        constraints,
        statistic: wald.statistic,
        p_value: wald.p_value,
        df: wald.degrees_of_freedom,
        df_residual: None,
        design_df: None,
        is_chi2: true,
      }));
    }

    let wald = if let Some(fit) = joint {
      fit.test(&r_matrix, &r_vector)
    } else if let Some(fit) = survey {
      fit.test(&r_matrix, &r_vector)
    } else {
      post_estimation
        .expect("linear inference model exists")
        .test_linear_hypothesis(&r_matrix, &r_vector)
    }
    .map_err(|error| RuntimeError::TestFailed {
      message: match error {
        tabdat_stats::StatsError::SingularMatrix(_) => {
          "constraints are collinear or singular".to_owned()
        }
        other => other.to_string(),
      },
    })?;
    if wald.df_denom == 0 {
      return Err(RuntimeError::TestFailed {
        message: "test requires positive residual degrees of freedom".to_owned(),
      });
    }

    let p_value = tabdat_stats::f_distribution_survival_probability(
      wald.f_statistic,
      wald.df_num as f64,
      wald.df_denom as f64,
    );
    Ok(ExecutionResult::Test(TestResult {
      constraints,
      statistic: wald.f_statistic,
      p_value,
      df: wald.df_num,
      df_residual: Some(wald.df_denom),
      design_df: survey.map(|fit| fit.summary.design_df),
      is_chi2: false,
    }))
  }
  pub(crate) fn execute_ttest(
    &self,
    command: &TtestCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "ttest" })?;

    if let Some(null_value) = command.value.as_deref() {
      validate_ttest_numeric(dataset, &[&command.varname1])?;
      let null_value = null_value
        .parse::<f64>()
        .map_err(|_| RuntimeError::TtestFailed {
          message: format!("ttest: invalid null value: {null_value}"),
        })?;
      let backend = self
        .backend
        .as_ref()
        .ok_or(RuntimeError::NoActiveDataset { command: "ttest" })?;
      let query = format!(
        "SELECT {} FROM {ACTIVE_TABLE}",
        quote_identifier(&command.varname1)
      );
      let mut observations = Vec::new();
      backend.visit_rows(
        &query,
        |row| {
          let value = read_owned_cell(row, 0, false, "ttest could not read a numeric observation")?;
          if let Some(value) = cell_to_f64(value).filter(|value| value.is_finite()) {
            observations.push(value);
          }
          Ok(())
        },
        |message| RuntimeError::TtestFailed { message },
      )?;
      if observations.is_empty() {
        return Err(RuntimeError::TtestNoValidNumericObservations);
      }
      let statistics =
        tabdat_stats::one_sample_ttest(&observations, null_value).map_err(|error| {
          RuntimeError::TtestFailed {
            message: error.to_string(),
          }
        })?;
      return Ok(ExecutionResult::Ttest(Box::new(TtestResult {
        varname1: command.varname1.clone(),
        varname2: None,
        by_variable: None,
        is_paired: false,
        is_welch: false,
        null_value,
        group1_stats: ttest_group_stats(&command.varname1, &statistics.group1),
        group2_stats: None,
        combined_stats: None,
        difference_stats: ttest_group_stats("mean", &statistics.difference),
        t_statistic: statistics.statistic,
        degrees_of_freedom: statistics.degrees_of_freedom,
        p_left: statistics.p_left,
        p_two: statistics.p_two,
        p_right: statistics.p_right,
      })));
    }

    if let Some(varname2) = command.varname2.as_deref() {
      validate_ttest_numeric(dataset, &[&command.varname1, varname2])?;
      let backend = self
        .backend
        .as_ref()
        .ok_or(RuntimeError::NoActiveDataset { command: "ttest" })?;
      let query = format!(
        "SELECT {}, {} FROM {ACTIVE_TABLE}",
        quote_identifier(&command.varname1),
        quote_identifier(varname2)
      );
      let mut first = Vec::new();
      let mut second = Vec::new();
      backend.visit_rows(
        &query,
        |row| {
          let first_value = read_owned_cell(
            row,
            0,
            false,
            "ttest could not read the first paired observation",
          )?;
          let second_value = read_owned_cell(
            row,
            1,
            false,
            "ttest could not read the second paired observation",
          )?;
          if let (Some(left), Some(right)) = (cell_to_f64(first_value), cell_to_f64(second_value))
            && left.is_finite()
            && right.is_finite()
          {
            first.push(left);
            second.push(right);
          }
          Ok(())
        },
        |message| RuntimeError::TtestFailed { message },
      )?;
      if first.is_empty() {
        return Err(RuntimeError::TtestNoValidPairedNumericObservations);
      }
      let statistics =
        tabdat_stats::paired_ttest(&first, &second).map_err(|error| RuntimeError::TtestFailed {
          message: error.to_string(),
        })?;
      let group2 = statistics
        .group2
        .as_ref()
        .expect("paired t-test has two groups");
      return Ok(ExecutionResult::Ttest(Box::new(TtestResult {
        varname1: command.varname1.clone(),
        varname2: Some(varname2.to_owned()),
        by_variable: None,
        is_paired: true,
        is_welch: false,
        null_value: 0.0,
        group1_stats: ttest_group_stats(&command.varname1, &statistics.group1),
        group2_stats: Some(ttest_group_stats(varname2, group2)),
        combined_stats: None,
        difference_stats: ttest_group_stats("diff", &statistics.difference),
        t_statistic: statistics.statistic,
        degrees_of_freedom: statistics.degrees_of_freedom,
        p_left: statistics.p_left,
        p_two: statistics.p_two,
        p_right: statistics.p_right,
      })));
    }

    if let Some(by_variable) = command.by_variable.as_deref() {
      if !dataset
        .columns
        .iter()
        .any(|column| column.name == by_variable)
      {
        return Err(RuntimeError::TtestUnknownVariable {
          variables: vec![by_variable.to_owned()],
        });
      }
      validate_ttest_numeric(dataset, &[&command.varname1])?;
      let group_type = dataset
        .columns
        .iter()
        .find(|column| column.name == by_variable)
        .map(|column| column.data_type.as_str())
        .expect("group variable was checked above");
      let (group_expression, group_kind) = ttest_group_expression(by_variable, group_type)?;
      let backend = self
        .backend
        .as_ref()
        .ok_or(RuntimeError::NoActiveDataset { command: "ttest" })?;
      let quoted_group = quote_identifier(by_variable);
      let query = format!(
        "SELECT {}, {group_expression} FROM {ACTIVE_TABLE} WHERE {quoted_group} IS NOT NULL",
        quote_identifier(&command.varname1)
      );
      let mut groups: BTreeMap<String, Vec<f64>> = BTreeMap::new();
      backend.visit_rows(
        &query,
        |row| {
          let value = read_owned_cell(row, 0, false, "ttest could not read a numeric observation")?;
          let Some(value) = cell_to_f64(value).filter(|value| value.is_finite()) else {
            return Ok(());
          };
          let group_name = match group_kind {
            TtestGroupValueKind::Numeric => {
              let group =
                read_owned_cell(row, 1, false, "ttest could not read a numeric group value")?;
              python_ttest_group_label(group).ok_or_else(|| RuntimeError::TtestFailed {
                message: "ttest could not stringify a numeric group value".to_owned(),
              })?
            }
            TtestGroupValueKind::Boolean | TtestGroupValueKind::Text => {
              read_owned_text(row, 1, "ttest could not stringify a group value")?
            }
            TtestGroupValueKind::Temporal => {
              let value =
                read_owned_text(row, 1, "ttest could not stringify a temporal group value")?;
              python_temporal_label(&value)
            }
            TtestGroupValueKind::Blob => {
              let hex = read_owned_text(row, 1, "ttest could not read a blob group value")?;
              let bytes = decode_hex(&hex).ok_or_else(|| RuntimeError::TtestFailed {
                message: "ttest could not decode a blob group value".to_owned(),
              })?;
              python_bytes_repr(&bytes)
            }
          };
          groups.entry(group_name).or_default().push(value);
          Ok(())
        },
        |message| RuntimeError::TtestFailed { message },
      )?;
      if groups.len() != 2 {
        return Err(RuntimeError::TtestInvalidGroupCount {
          found: groups.len(),
        });
      }
      let mut grouped_samples = groups.into_iter();
      let (group1_name, group1_values) = grouped_samples.next().expect("two groups were checked");
      let (group2_name, group2_values) = grouped_samples.next().expect("two groups were checked");
      let statistics =
        tabdat_stats::independent_ttest(&group1_values, &group2_values, command.welch).map_err(
          |error| RuntimeError::TtestFailed {
            message: error.to_string(),
          },
        )?;
      let group2 = statistics
        .group2
        .as_ref()
        .expect("independent t-test has two groups");
      let combined = statistics
        .combined
        .as_ref()
        .expect("independent t-test has a combined sample");
      return Ok(ExecutionResult::Ttest(Box::new(TtestResult {
        varname1: command.varname1.clone(),
        varname2: None,
        by_variable: Some(by_variable.to_owned()),
        is_paired: false,
        is_welch: command.welch,
        null_value: 0.0,
        group1_stats: ttest_group_stats(&group1_name, &statistics.group1),
        group2_stats: Some(ttest_group_stats(&group2_name, group2)),
        combined_stats: Some(ttest_group_stats("combined", combined)),
        difference_stats: ttest_group_stats("diff", &statistics.difference),
        t_statistic: statistics.statistic,
        degrees_of_freedom: statistics.degrees_of_freedom,
        p_left: statistics.p_left,
        p_two: statistics.p_two,
        p_right: statistics.p_right,
      })));
    }

    Err(RuntimeError::TtestFailed {
      message: "ttest: invalid state".to_owned(),
    })
  }
  pub(crate) fn execute_estat(
    &mut self,
    command: &EstatCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if let EstatSubcommand::GmmCompare { table_name } = &command.subcommand {
      return self.gmm_comparison(table_name.as_deref());
    }
    if command.subcommand == EstatSubcommand::Bayes {
      return self.execute_estat_bayes();
    }
    if command.subcommand == EstatSubcommand::Dml {
      return match &self.estimation {
        Some(EstimationState::DmlFit(fit)) => Ok(dml::diagnostics(fit)),
        _ => Err(RuntimeError::TreatmentFailed {
          command: "estat dml",
          message: "requires a prior dml model".into(),
        }),
      };
    }
    if command.subcommand == EstatSubcommand::Drdid {
      return match &self.estimation {
        Some(EstimationState::DrDidFit(fit)) => Ok(drdid::diagnostics(fit)),
        _ => Err(RuntimeError::TreatmentFailed {
          command: "estat drdid",
          message: "requires a prior drdid model".into(),
        }),
      };
    }
    if command.subcommand == EstatSubcommand::Did {
      return match &self.estimation {
        Some(EstimationState::DidFit(fit)) => Ok(did::diagnostics(fit)),
        _ => Err(RuntimeError::TreatmentFailed {
          command: "estat did",
          message: "requires a prior did model".into(),
        }),
      };
    }
    if let Some(EstimationState::IvProbitFit(fit)) = &self.estimation {
      match command.subcommand {
        EstatSubcommand::FirstStage => return Ok(iv_probit::diagnostics(fit, true)),
        EstatSubcommand::Endogenous => return Ok(iv_probit::diagnostics(fit, false)),
        _ => {}
      }
    }
    if let Some(EstimationState::ControlFunctionFit(fit)) = &self.estimation {
      match command.subcommand {
        EstatSubcommand::FirstStage => return Ok(control_function::first_stage(fit)),
        EstatSubcommand::Endogenous => return control_function::endogenous(fit),
        _ => {}
      }
    }
    if command.subcommand == EstatSubcommand::Gof
      && let Some(EstimationState::ZeroInflatedFit(fit) | EstimationState::HurdleFit(fit)) =
        &self.estimation
    {
      return Ok(crate::zero_inflated::goodness_of_fit(fit));
    }
    if let EstatSubcommand::HetTest { rhs, method } = command.subcommand {
      return self.execute_hettest(rhs, method);
    }
    if command.subcommand == EstatSubcommand::FirstStage {
      let Some(EstimationState::InstrumentalVariables(state)) = &self.estimation else {
        return Err(RuntimeError::EstatFirstStageRequiresPriorIv);
      };
      let report = tabdat_stats::first_stage_report(
        &state.problem,
        &state.linear.result.covariance.covariance_type,
      )
      .map_err(|error| RuntimeError::EstatFirstStageFailed(error.to_string()))?;
      return Ok(ExecutionResult::FirstStage(Box::new(report)));
    }
    if command.subcommand == EstatSubcommand::Condition {
      return self.execute_retained_condition();
    }
    if let EstatSubcommand::PhTest { scale, detail } = command.subcommand {
      let Some(EstimationState::CoxFit(fit)) = &self.estimation else {
        return Err(RuntimeError::EstatPhTestFailed {
          message: "requires a retained stcox fit".into(),
        });
      };
      let test = fit
        .ph_test(scale, detail)
        .map_err(|err| RuntimeError::EstatPhTestFailed {
          message: err.to_string(),
        })?;
      return Ok(ExecutionResult::CoxPhTest(Box::new(test)));
    }
    if command.subcommand == EstatSubcommand::ProportionalOdds {
      return self.execute_proportional_odds_test();
    }
    if let EstatSubcommand::DiscreteMargins { variable } = &command.subcommand {
      if let Some(EstimationState::OrdinalLogit(state)) = &self.estimation {
        return self.execute_ologit_margins(state, Some(variable));
      }
      return self.execute_binary_discrete_margins(variable);
    }
    if let EstatSubcommand::FactorMargins { variable } = &command.subcommand {
      return self.execute_binary_factor_margins(variable);
    }
    if matches!(
      command.subcommand,
      EstatSubcommand::Overdispersion | EstatSubcommand::OverdispersionNb1
    ) {
      let Some(EstimationState::PoissonFit(state)) = &self.estimation else {
        return Err(RuntimeError::EstatOverdispersionRequiresPriorPoisson);
      };
      let result = if command.subcommand == EstatSubcommand::OverdispersionNb1 {
        tabdat_stats::poisson_nb1_overdispersion_score_test(&state.problem, &state.result)
      } else {
        tabdat_stats::poisson_nb2_overdispersion_score_test(&state.problem, &state.result)
      };
      return result
        .map(|result| ExecutionResult::PoissonOverdispersionScoreTest(Box::new(result)))
        .map_err(|error| RuntimeError::EstatOverdispersionFailed {
          message: error.to_string(),
        });
    }
    if let EstatSubcommand::CountProbabilities { tail_from } = command.subcommand {
      return self.execute_count_probability_table(tail_from);
    }
    if let EstatSubcommand::CountGoodnessOfFit { tail_from } = command.subcommand {
      return self.execute_nb2_count_goodness_of_fit(tail_from);
    }
    if let EstatSubcommand::BinaryClassification { cutoff } = &command.subcommand {
      let (problem, result) = match &self.estimation {
        Some(EstimationState::Logit(state)) | Some(EstimationState::Probit(state)) => {
          (&state.problem, &state.result)
        }
        _ => return Err(RuntimeError::EstatClassificationRequiresPriorBinary),
      };
      let cutoff = cutoff
        .parse::<f64>()
        .map_err(|_| RuntimeError::EstatClassificationFailed {
          message: "cutoff must be a finite number from 0 to 1".into(),
        })?;
      let metrics = tabdat_stats::binary_classification(
        &problem.response,
        &result.fitted_probabilities,
        cutoff,
      )
      .map_err(|error| RuntimeError::EstatClassificationFailed {
        message: error.to_string(),
      })?;
      return Ok(ExecutionResult::BinaryClassification(Box::new(
        BinaryClassificationReport {
          model: result.model,
          outcome: problem.outcome.clone(),
          sample: problem.sample.clone(),
          metrics,
        },
      )));
    }
    if let EstatSubcommand::BinaryGoodnessOfFit { group_count } = &command.subcommand {
      let (problem, result) = match &self.estimation {
        Some(EstimationState::Logit(state)) | Some(EstimationState::Probit(state)) => {
          (&state.problem, &state.result)
        }
        _ => return Err(RuntimeError::EstatGofRequiresPriorBinary),
      };
      if result.robust || result.cluster.is_some() {
        return Err(RuntimeError::EstatGofRequiresModelBasedBinary);
      }
      let test = tabdat_stats::binary_hosmer_lemeshow_test(problem, result, *group_count).map_err(
        |error| RuntimeError::EstatGofFailed {
          message: error.to_string(),
        },
      )?;
      return Ok(ExecutionResult::BinaryGoodnessOfFit(Box::new(
        BinaryGoodnessOfFitResult {
          model: result.model,
          outcome: problem.outcome.clone(),
          sample: problem.sample.clone(),
          test,
        },
      )));
    }
    if matches!(
      &command.subcommand,
      EstatSubcommand::AndersonRubin { .. }
        | EstatSubcommand::AndersonRubinConfidenceSet { .. }
        | EstatSubcommand::AndersonRubinProjectedConfidenceSet { .. }
        | EstatSubcommand::SubsetAndersonRubin { .. }
        | EstatSubcommand::SubsetAndersonRubinConfidenceSet { .. }
    ) {
      let Some(EstimationState::InstrumentalVariables(state)) = &self.estimation else {
        return Err(RuntimeError::EstatArRequiresPriorIv);
      };
      if matches!(
        &command.subcommand,
        EstatSubcommand::SubsetAndersonRubin { .. }
          | EstatSubcommand::SubsetAndersonRubinConfidenceSet { .. }
      ) && state.linear.result.covariance.covariance_type
        != tabdat_stats::CovarianceType::NonRobust
      {
        return Err(RuntimeError::EstatArFailed(
          "subset AR requires a homoskedastic 2SLS fit".into(),
        ));
      }
      return match &command.subcommand {
        EstatSubcommand::SubsetAndersonRubin {
          coefficients,
          null_values,
        } => {
          let nulls = null_values
            .iter()
            .map(|s| s.parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| {
              RuntimeError::EstatArFailed("null values must be finite numbers".into())
            })?;
          tabdat_stats::subset_anderson_rubin_test(&state.problem, coefficients, &nulls)
            .map(ExecutionResult::SubsetAndersonRubin)
            .map_err(|e| RuntimeError::EstatArFailed(e.to_string()))
        }
        EstatSubcommand::SubsetAndersonRubinConfidenceSet { coefficient, level } => {
          let level = level
            .parse::<f64>()
            .map_err(|_| RuntimeError::EstatArFailed("confidence level must be numeric".into()))?;
          tabdat_stats::subset_anderson_rubin_confidence_set(&state.problem, coefficient, level)
            .map(ExecutionResult::SubsetAndersonRubinConfidenceSet)
            .map_err(|e| RuntimeError::EstatArFailed(e.to_string()))
        }
        EstatSubcommand::AndersonRubin { null_values } => {
          let null_values = null_values
            .iter()
            .map(|value| value.parse::<f64>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| {
              RuntimeError::EstatArFailed("null values must be finite numbers".into())
            })?;
          let covariance_type = &state.linear.result.covariance.covariance_type;
          if *covariance_type != tabdat_stats::CovarianceType::NonRobust {
            return tabdat_stats::robust_anderson_rubin_test(
              &state.problem,
              &null_values,
              covariance_type,
            )
            .map(ExecutionResult::RobustAndersonRubin)
            .map_err(|error| RuntimeError::EstatArFailed(error.to_string()));
          }
          tabdat_stats::anderson_rubin_test(&state.problem, &null_values)
            .map(ExecutionResult::AndersonRubin)
            .map_err(|error| RuntimeError::EstatArFailed(error.to_string()))
        }
        EstatSubcommand::AndersonRubinConfidenceSet { level } => {
          let level = level
            .parse::<f64>()
            .map_err(|_| RuntimeError::EstatArFailed("confidence level must be numeric".into()))?;
          let covariance_type = &state.linear.result.covariance.covariance_type;
          if *covariance_type == tabdat_stats::CovarianceType::NonRobust {
            tabdat_stats::anderson_rubin_confidence_set(&state.problem, level)
              .map(ExecutionResult::AndersonRubinConfidenceSet)
              .map_err(|error| RuntimeError::EstatArFailed(error.to_string()))
          } else {
            match state.problem.instrument_names.len() {
              1 => tabdat_stats::robust_anderson_rubin_confidence_set(
                &state.problem,
                level,
                covariance_type,
              )
              .map(ExecutionResult::RobustAndersonRubinConfidenceSet)
              .map_err(|error| RuntimeError::EstatArFailed(error.to_string())),
              2..=25 => tabdat_stats::robust_multiple_instrument_anderson_rubin_confidence_set(
                &state.problem,
                level,
                covariance_type,
              )
              .map(ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet)
              .map_err(|error| RuntimeError::EstatArFailed(error.to_string())),
              _ => Err(RuntimeError::EstatArFailed(
                "robust AR confidence sets currently support at most twenty-five excluded instruments"
                  .into(),
              )),
            }
          }
        }
        EstatSubcommand::AndersonRubinProjectedConfidenceSet { coefficient, level } => {
          let level = level
            .parse::<f64>()
            .map_err(|_| RuntimeError::EstatArFailed("confidence level must be numeric".into()))?;
          let covariance_type = &state.linear.result.covariance.covariance_type;
          if *covariance_type == tabdat_stats::CovarianceType::NonRobust {
            tabdat_stats::projected_anderson_rubin_confidence_set(
              &state.problem,
              coefficient,
              level,
            )
            .map(ExecutionResult::ProjectedAndersonRubinConfidenceSet)
            .map_err(|error| RuntimeError::EstatArFailed(error.to_string()))
          } else {
            tabdat_stats::robust_projected_anderson_rubin_confidence_set(
              &state.problem,
              coefficient,
              level,
              covariance_type,
            )
            .map(ExecutionResult::RobustProjectedAndersonRubinConfidenceSet)
            .map_err(|error| RuntimeError::EstatArFailed(error.to_string()))
          }
        }
        _ => unreachable!("AR command checked above"),
      };
    }
    if command.subcommand == EstatSubcommand::Hausman {
      let Some(EstimationState::RandomEffects(state)) = &self.estimation else {
        return Err(RuntimeError::EstatHausmanFailed(
          "requires a prior supported model-based RE-GLS fit: balanced one-slope Swamy–Arora or bounded equal-group-between".into(),
        ));
      };
      if state.result.component_method
        == tabdat_stats::RandomEffectsComponentMethod::EqualGroupBetween
      {
        if !(1..=16).contains(&state.result.predictor_names.len())
          || state.result.gls.fit_statistics.observation_count > 40000
        {
          return Err(RuntimeError::EstatHausmanFailed(
            "joint equal-group-between Hausman requires 1..16 slopes and N<=40000".into(),
          ));
        }
        let problem = state.hausman_problem.as_ref().ok_or_else(|| {
          RuntimeError::EstatHausmanFailed(
            "retained original design unavailable; refit a supported equal-group-between RE model"
              .into(),
          )
        })?;
        let comparison = tabdat_stats::joint_equal_group_panel_hausman(problem, &state.result)
          .map_err(|error| RuntimeError::EstatHausmanFailed(error.to_string()))?;
        return Ok(ExecutionResult::JointPanelHausman(comparison));
      }
      if state.result.ml.is_some()
        || state.result.component_method != tabdat_stats::RandomEffectsComponentMethod::SwamyArora
        || state.result.group_size == 0
        || state.result.predictor_names.len() != 1
        || state.result.gls.covariance.covariance_type != tabdat_stats::CovarianceType::NonRobust
      {
        return Err(RuntimeError::EstatHausmanFailed(
          "requires balanced nonclustered one-slope Swamy–Arora RE-GLS or bounded model-based equal-group-between; ML and robust/cluster fits are unsupported".into(),
        ));
      }
      let problem = state.hausman_problem.as_ref().ok_or_else(|| {
        RuntimeError::EstatHausmanFailed(
          "retained original design unavailable; refit the supported RE model".into(),
        )
      })?;
      if problem.outcome != state.result.outcome
        || problem.predictor_names != state.result.predictor_names
        || problem.sample != state.result.gls.sample
      {
        return Err(RuntimeError::EstatHausmanFailed(
          "retained RE design does not match its sample or model".into(),
        ));
      }
      let comparison =
        tabdat_stats::classical_panel_hausman(problem, &state.result.entity_variable)
          .map_err(|error| RuntimeError::EstatHausmanFailed(error.to_string()))?;
      let stored_beta = state.result.gls.coefficients.get(1).map(|c| c.value);
      let stored_variance = state
        .result
        .gls
        .covariance
        .matrix
        .get(1)
        .and_then(|row| row.get(1))
        .copied();
      if stored_beta != Some(comparison.re_coefficient)
        || stored_variance != Some(comparison.re_variance)
      {
        return Err(RuntimeError::EstatHausmanFailed(
          "retained RE fit does not match the refitted original design".into(),
        ));
      }
      return Ok(ExecutionResult::ClassicalPanelHausman(comparison));
    }
    if command.subcommand == EstatSubcommand::DynamicPanelSerialCorrelation {
      let Some(EstimationState::DifferenceGmm(state)) = &self.estimation else {
        return Err(RuntimeError::EstatAbondRequiresPriorFit);
      };
      if state.serial_correlation.is_empty() {
        return Err(RuntimeError::EstatAbondRequiresPriorFit);
      }
      return Ok(ExecutionResult::DifferenceGmmSerialCorrelation(
        DifferenceGmmSerialReport {
          outcome: state.outcome.clone(),
          two_step: state.two_step,
          covariance_method: state.covariance_method.clone(),
          tests: state.serial_correlation.clone(),
        },
      ));
    }
    if command.subcommand == EstatSubcommand::Overid {
      if let Some(EstimationState::LinearGmm(fit) | EstimationState::ClusterGmm(fit)) =
        &self.estimation
      {
        return fit.hansen_j().map(ExecutionResult::HansenJ).ok_or_else(|| {
          RuntimeError::EstatOveridFailed(
            "Hansen J needs more instruments than coefficients".into(),
          )
        });
      }
      if let Some(EstimationState::HausmanTaylor(state)) = &self.estimation {
        return state
          .fit
          .overidentification
          .clone()
          .map(ExecutionResult::Sargan)
          .ok_or_else(|| {
            RuntimeError::EstatOveridFailed(
              "Hausman–Taylor needs excess instruments for this test".into(),
            )
          });
      }
      if let Some(EstimationState::DifferenceGmm(state)) = &self.estimation {
        let test = state.overidentification.clone().ok_or_else(|| {
          RuntimeError::EstatOveridFailed(
            "difference GMM needs excess instruments and either two-step or model-based one-step covariance for this test".into(),
          )
        })?;
        let method = if state.two_step { "hansen_j" } else { "sargan" };
        return Ok(ExecutionResult::DifferenceGmmOverid(
          DifferenceGmmOveridReport {
            method: method.into(),
            test,
          },
        ));
      }
      let Some(EstimationState::InstrumentalVariables(state)) = &self.estimation else {
        return Err(RuntimeError::EstatOveridRequiresPriorIv);
      };
      match &state.linear.result.covariance.covariance_type {
        tabdat_stats::CovarianceType::RobustHc1 => {
          return tabdat_stats::robust_overid_score_test(
            &state.problem,
            &state.linear.result.residuals,
          )
          .map(ExecutionResult::RobustOveridScore)
          .map_err(|error| RuntimeError::EstatOveridFailed(error.to_string()));
        }
        tabdat_stats::CovarianceType::Cluster(variable) => {
          return tabdat_stats::cluster_robust_overid_score_test(
            &state.problem,
            &state.linear.result.residuals,
            variable,
          )
          .map(ExecutionResult::RobustOveridScore)
          .map_err(|error| RuntimeError::EstatOveridFailed(error.to_string()));
        }
        tabdat_stats::CovarianceType::NonRobust => {}
      }
      return tabdat_stats::sargan_test(&state.problem, &state.linear.result.residuals)
        .map(ExecutionResult::Sargan)
        .map_err(|error| RuntimeError::EstatOveridFailed(error.to_string()));
    }
    if let EstatSubcommand::MultinomialIia { excluded_category } = command.subcommand {
      let Some(EstimationState::MultinomialLogit(state)) = &self.estimation else {
        return Err(RuntimeError::EstatIiaFailed {
          message: "requires a prior mlogit fit".into(),
        });
      };
      return tabdat_stats::multinomial_iia_test(&state.problem, &state.result, excluded_category)
        .map(|result| ExecutionResult::MultinomialIia(Box::new(result)))
        .map_err(|error| RuntimeError::EstatIiaFailed {
          message: error.to_string(),
        });
    }
    if command.subcommand == EstatSubcommand::MarginsAtMeans {
      let Some(EstimationState::MultinomialLogit(state)) = &self.estimation else {
        return Err(RuntimeError::EstatMarginsFailed {
          message: "atmeans requires a prior mlogit fit".into(),
        });
      };
      return tabdat_stats::multinomial_marginal_effects_at_means(&state.problem, &state.result)
        .map(|result| ExecutionResult::MultinomialEffectsAtMeans(Box::new(result)))
        .map_err(|error| RuntimeError::EstatMarginsFailed {
          message: error.to_string(),
        });
    }
    if command.subcommand == EstatSubcommand::Margins {
      return match &self.estimation {
        Some(EstimationState::TobitFit(state)) => self.execute_tobit_margins(state),
        Some(EstimationState::TruncatedGaussianFit(state)) => self.execute_truncreg_margins(state),
        Some(EstimationState::Probit(state)) => self.execute_probit_margins(state),
        Some(EstimationState::MultinomialLogit(state)) => self.execute_mlogit_margins(state),
        Some(EstimationState::OrdinalLogit(state)) => self.execute_ologit_margins(state, None),
        Some(EstimationState::NormalizedCommonNestedLogit(_)) => Err(RuntimeError::EstatMarginsFailed {
          message: "normalized common-scale nested-choice effect inference is not implemented; explicit current-set probability contrasts are point predictions only".into(),
        }),
        Some(EstimationState::NonNormalizedNestedLogit(_)) => Err(RuntimeError::EstatMarginsFailed {
          message: "non-normalized nested-choice effect inference is not implemented; explicit current-set probability contrasts are point predictions only".into(),
        }),
        Some(EstimationState::ConditionalLogit(state)) => {
          tabdat_stats::conditional_logit_marginal_effects(&state.problem, &state.result)
            .map(|result| ExecutionResult::ConditionalLogitMarginalEffects(Box::new(result)))
            .map_err(|error| RuntimeError::EstatMarginsFailed { message: error.to_string() })
        },
        Some(EstimationState::PoissonFit(state)) => self.execute_poisson_margins(state),
        Some(EstimationState::NegativeBinomialFit(state)) => self.execute_nbreg_margins(state),
        // Preserves the pinned logit margins contract, including its
        // prior-logit wording when no installed GLM fit precedes the call.
        _ => self.execute_logit_margins(),
      };
    }
    if command.subcommand == EstatSubcommand::Endogenous {
      let Some(EstimationState::InstrumentalVariables(state)) = &self.estimation else {
        return Err(RuntimeError::EstatEndogenousRequiresPriorIv);
      };
      if state.linear.result.covariance.covariance_type != tabdat_stats::CovarianceType::NonRobust {
        return tabdat_stats::robust_endogeneity_test(
          &state.problem,
          &state.linear.result.covariance.covariance_type,
        )
        .map(ExecutionResult::RobustEndogeneity)
        .map_err(|error| RuntimeError::EstatEndogenousFailed(error.to_string()));
      }
      return tabdat_stats::wu_hausman_test(&state.problem)
        .map(ExecutionResult::WuHausman)
        .map_err(|error| RuntimeError::EstatEndogenousFailed(error.to_string()));
    }
    if command.subcommand != EstatSubcommand::Vif {
      return Err(RuntimeError::UnsupportedCommand { name: "estat" });
    }
    if self.active_dataset.is_none() {
      return Err(RuntimeError::NoActiveDataset { command: "estat" });
    }
    let model = self
      .linear_state()
      .ok_or(RuntimeError::EstatRequiresPriorRegression)?;
    let vif_values = tabdat_stats::variance_inflation_factors(
      &model.predictors,
      &model.predictor_design,
      model.include_intercept,
    )
    .map_err(|_| RuntimeError::EstatVifFailed)?;

    let mut rows = Vec::with_capacity(vif_values.len() + 1);
    let mut available_values = Vec::with_capacity(vif_values.len());
    for (variable, vif) in model.predictors.iter().zip(vif_values) {
      let vif = vif.filter(|value| !value.is_nan());
      if let Some(value) = vif {
        available_values.push(value);
        rows.push(vec![
          CellValue::Text(variable.clone()),
          CellValue::Float(value),
        ]);
      } else {
        rows.push(vec![CellValue::Text(variable.clone()), CellValue::Null]);
      }
    }
    if !available_values.is_empty() {
      let mean_vif =
        tabdat_stats::mean(&available_values).map_err(|_| RuntimeError::EstatVifFailed)?;
      rows.push(vec![
        CellValue::Text("mean_vif".to_owned()),
        CellValue::Float(mean_vif),
      ]);
    }

    Ok(ExecutionResult::Table(TableResult {
      headers: vec!["Variable".to_owned(), "VIF".to_owned()],
      rows,
    }))
  }
  /// All row computations must succeed before publishing any column.
  /// The first cell holds the estimate, or the SE for a standalone standard error.
  pub(crate) fn publish_prediction_columns(
    &mut self,
    command: &PredictCommand,
    dataset: DatasetInfo,
    values: Vec<PredictionOutput>,
  ) -> Result<ExecutionResult, RuntimeError> {
    if u64::try_from(values.len()).ok() != Some(dataset.row_count) {
      return Err(RuntimeError::PredictFailed);
    }
    let backend = self.backend.as_mut().ok_or(RuntimeError::PredictFailed)?;
    let added = if command.interval {
      let lower_target = format!("{}_lower", command.target_variable);
      let upper_target = format!("{}_upper", command.target_variable);
      let estimates = values.iter().map(|row| row.0).collect::<Vec<_>>();
      let lower = values.iter().map(|row| row.1).collect::<Vec<_>>();
      let upper = values.iter().map(|row| row.2).collect::<Vec<_>>();
      backend.add_numeric_prediction_interval_columns(
        &dataset,
        [
          command.target_variable.as_str(),
          lower_target.as_str(),
          upper_target.as_str(),
        ],
        [&estimates, &lower, &upper],
      )
    } else {
      let output = values.iter().map(|row| row.0).collect::<Vec<_>>();
      backend.add_numeric_prediction_column(&dataset, &command.target_variable, &output)
    }
    .map_err(|_| RuntimeError::PredictFailed)?;
    let next = self.sync_active_dataset(added)?;
    Ok(ExecutionResult::Prediction(PredictionResult {
      dataset: next,
    }))
  }

  pub(crate) fn execute_predict(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    if (matches!(
      command.kind,
      PredictKind::MultinomialPrStandardError(_) | PredictKind::MultinomialXbStandardError(_)
    ) || (command.interval
      && matches!(
        command.kind,
        PredictKind::MultinomialPr(_) | PredictKind::MultinomialXb(_)
      )))
      && !matches!(self.estimation, Some(EstimationState::MultinomialLogit(_)))
    {
      return Err(RuntimeError::MlogitFailed {
        message: "outcome() prediction uncertainty requires mlogit".into(),
      });
    }
    if matches!(&self.estimation,Some(EstimationState::BayesMcmcFit(fit)) if fit.sur.is_some()) {
      return self.execute_bayes_mcmc_prediction(command, None);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::Sureg(_) | EstimationState::Reg3(_))
    ) {
      return self.execute_sur_prediction(command, None);
    }
    if self.joint_quantile().is_some() {
      return Err(RuntimeError::SqregFailed(
        "prediction requires equation(name), such as equation(q25)".into(),
      ));
    }
    if self.survey_regression().is_some() {
      return self.execute_linear_prediction_inference(command);
    }
    if matches!(
      command.kind,
      PredictKind::FittedCountMean | PredictKind::FittedCountMeanStandardError
    ) {
      if self.gee_fit().is_some() || count::count_prediction_fit(&self.estimation).is_some() {
        return self.execute_linear_prediction_inference(command);
      }
      return Err(RuntimeError::LinearPredictionFailed {
        message: "mu requires poisson, nbreg, svy: poisson or xtgee with covariance()".into(),
      });
    }
    // Binary fits already own the diagnostics for unsupported index
    // uncertainty. Keep those requests on the binary prediction path.
    if (command.kind == PredictKind::LinearIndexStandardError
      || (command.kind == PredictKind::Xb && command.interval))
      && !matches!(
        self.estimation,
        Some(EstimationState::Logit(_) | EstimationState::Probit(_))
      )
    {
      return self.execute_linear_prediction_inference(command);
    }
    if matches!(
      command.kind,
      PredictKind::CoxHazardJump
        | PredictKind::CoxMartingale
        | PredictKind::CoxCumulativeHazardStandardError
        | PredictKind::CoxSurvivalStandardError
        | PredictKind::CoxKpSurvivalStandardError
    ) || (command.interval
      && matches!(
        command.kind,
        PredictKind::CumulativeHazard | PredictKind::Survival | PredictKind::KpSurvival
      ))
    {
      return self.execute_cox_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::IvProbitFit(_)))
      || matches!(
        command.kind,
        PredictKind::IvConditionalPr
          | PredictKind::IvConditionalPrStandardError
          | PredictKind::IvFirstStage
      )
    {
      return self.execute_iv_probit_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::Fractional(_))) {
      return self.execute_fractional_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::EivLogitFit(_))) {
      return self.execute_eiv_prediction(command);
    }
    if command.kind == PredictKind::PosteriorPredictive
      || matches!(self.estimation, Some(EstimationState::BayesMcmcFit(_)))
    {
      return self.execute_bayes_mcmc_prediction(command, None);
    }
    if command.kind == PredictKind::HurdlePositiveMean
      && !matches!(self.estimation, Some(EstimationState::HurdleFit(_)))
    {
      return Err(RuntimeError::HurdleFailed {
        message: "predict positive requires a prior successful hurdle fit".into(),
      });
    }
    if matches!(
      self.estimation,
      Some(
        EstimationState::RegularizedFit(_)
          | EstimationState::RegularizedCvFit(_)
          | EstimationState::BayesLinearFit(_)
      )
    ) {
      return self.execute_shrinkage_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::DidFit(_))) {
      return self.execute_did_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::PanelLogitFit(_))) {
      return self.execute_xtlogit_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::ControlFunctionFit(_))
    ) {
      return self.execute_cf_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::ZeroInflatedFit(_) | EstimationState::HurdleFit(_))
    ) {
      return self.execute_two_part_prediction(command);
    }
    if matches!(
      command.kind,
      PredictKind::RandomEffectsTheta | PredictKind::IdiosyncraticResidual
    ) && !matches!(
      self.estimation,
      Some(EstimationState::RandomEffects(_) | EstimationState::FixedEffects(_))
    ) {
      return Err(RuntimeError::RandomEffectsPredictionFailed {
        message: "theta requires xtreg re or mle, e requires xtreg fe, re or mle".into(),
      });
    }
    if command.kind == PredictKind::KpSurvival
      && !matches!(self.estimation, Some(EstimationState::CoxFit(_)))
    {
      return Err(RuntimeError::StcoxFailed(
        "predict kpsurvival requires a prior stcox ..., kp fit".into(),
      ));
    }
    if matches!(self.estimation, Some(EstimationState::CladFit { .. }))
      || command.kind == PredictKind::CensoredMedian
    {
      return self.execute_clad_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::MaximumScoreFit(_)))
      || command.kind == PredictKind::MaximumScoreClass
    {
      return self.execute_maximum_score_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::NonlinearFit(_))) {
      return self.execute_nls_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::CoxFit(_))) {
      return self.execute_cox_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(
        EstimationState::ExponentialFit(_)
          | EstimationState::WeibullFit(_)
          | EstimationState::GompertzFit(_)
      )
    ) {
      return self.execute_streg_prediction(command);
    }
    if matches!(
      command.kind,
      PredictKind::Hazard | PredictKind::CumulativeHazard | PredictKind::Survival
    ) {
      return Err(RuntimeError::StregFailed(
        "hazard requires an exponential, Weibull or Gompertz streg fit. cumhaz and survival also accept a Cox fit".into(),
      ));
    }
    if matches!(
      command.kind,
      PredictKind::SelectionMills
        | PredictKind::SelectionConditionalMean
        | PredictKind::SelectionObservedContribution
        | PredictKind::SelectionExpConditional
        | PredictKind::SelectionExpAll
        | PredictKind::SelectionSigma
    ) && !matches!(self.estimation, Some(EstimationState::HeckmanTwoStepFit(_)))
      && !matches!(self.estimation, Some(EstimationState::HeckmanMlFit(_)))
    {
      return Err(RuntimeError::HeckmanFailed(
        "predict mills/ycond/yexpected/expcond/expall/sigma requires a prior successful Heckman fit".into(),
      ));
    }
    if matches!(
      self.estimation,
      Some(EstimationState::TruncatedGaussianFit(_))
    ) {
      return self.execute_truncreg_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::GaussianLogGee(_))) {
      return self.execute_gaussian_gee_prediction(command);
    }
    if command.kind == PredictKind::TobitMean
      && !matches!(self.estimation, Some(EstimationState::TobitFit(_)))
    {
      return Err(RuntimeError::TobitFailed(
        "predict mean requires a prior successful lower-censored Gaussian Tobit fit".into(),
      ));
    }
    if matches!(
      self.estimation,
      Some(EstimationState::HeckmanTwoStepFit(_) | EstimationState::HeckmanMlFit(_))
    ) {
      return self.execute_heckman_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::TobitFit(_))) {
      return self.execute_tobit_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::QuantileFit(_))) {
      return self.execute_qreg_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(
        EstimationState::RandomEffects(_)
          | EstimationState::HausmanTaylor(_)
          | EstimationState::BetweenEffects(_)
      )
    ) {
      return self.execute_linear_panel_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::FixedEffects(_))) {
      return self.execute_fixed_effects_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::DifferenceGmm(_))) {
      return self.execute_difference_gmm_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::Logit(_))) {
      return self.execute_logit_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::Probit(_))) {
      return self.execute_probit_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::MultinomialLogit(_))) {
      return self.execute_mlogit_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::OrdinalLogit(_))) {
      return self.execute_ologit_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::NonNormalizedNestedLogit(_))
    ) {
      return self.execute_nlogit_prediction(command, false);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::NormalizedCommonNestedLogit(_))
    ) {
      return self.execute_nlogit_prediction(command, true);
    }
    if matches!(self.estimation, Some(EstimationState::ConditionalLogit(_))) {
      return self.execute_clogit_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::ConditionalPoisson(_))
    ) {
      return self.execute_conditional_poisson_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::GammaPoisson(_) | EstimationState::NormalPoisson(_))
    ) {
      return self.execute_poisson_re_prediction(command);
    }
    if matches!(self.estimation, Some(EstimationState::PoissonGee(_))) {
      return self.execute_poisson_gee_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(
        EstimationState::GaussianGee(_)
          | EstimationState::GaussianGeeUnstructured(_)
          | EstimationState::GaussianGeeAr1(_)
      )
    ) {
      return self.execute_gaussian_gee_prediction(command);
    }
    if matches!(
      self.estimation,
      Some(EstimationState::PoissonFit(_) | EstimationState::NegativeBinomialFit(_))
    ) {
      return self.execute_count_prediction(command);
    }
    if command.kind == PredictKind::MeanCount {
      return Err(RuntimeError::PredictMeanCountRequiresPoisson);
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();

    if !matches!(command.kind, PredictKind::Xb | PredictKind::Residuals) {
      return Err(RuntimeError::UnsupportedCommand { name: "predict" });
    }

    // Retained factor and interaction designs must be rebuilt from their source
    // variables; expanded coefficient names do not exist in the active data.
    // `linear_state` already excludes clustered GMM, and IV carries no factor terms.
    if let Some(model) = self.linear_state()
      && regress_design::has_explicit_design_terms(&model.design_terms)
    {
      let design_terms = model.design_terms.clone();
      let include_intercept = model.include_intercept;
      let outcome = model.outcome.clone();
      let coefficients: Vec<f64> = model
        .result
        .coefficients
        .iter()
        .map(|coefficient| coefficient.value)
        .collect();
      return self.execute_design_prediction(
        command,
        &dataset,
        design_terms,
        include_intercept,
        &outcome,
        coefficients,
      );
    }

    let (outcome, predictors, intercept, coefficients) = match &self.estimation {
      Some(EstimationState::LinearGmm(model) | EstimationState::ClusterGmm(model)) => (
        model.outcome.clone(),
        model.predictors().to_vec(),
        model
          .include_intercept
          .then(|| model.result.coefficients[0]),
        model.result.coefficients[usize::from(model.include_intercept)..].to_vec(),
      ),
      _ => {
        let model = self
          .linear_state()
          .ok_or(RuntimeError::PredictRequiresPriorRegression)?;
        let offset = usize::from(model.include_intercept);
        if model.result.coefficients.len() != model.predictors.len() + offset {
          return Err(RuntimeError::PredictFailed);
        }
        (
          model.outcome.clone(),
          model.predictors.clone(),
          model
            .include_intercept
            .then(|| model.result.coefficients[0].value),
          model.result.coefficients[offset..]
            .iter()
            .map(|c| c.value)
            .collect(),
        )
      }
    };
    if coefficients.len() != predictors.len() {
      return Err(RuntimeError::PredictFailed);
    }
    if dataset
      .columns
      .iter()
      .any(|column| column.name == command.target_variable)
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: command.target_variable.clone(),
      });
    }
    let mut required = predictors.clone();
    if command.kind == PredictKind::Residuals {
      required.push(outcome.clone());
    }
    let missing = required
      .iter()
      .filter(|variable| {
        !dataset
          .columns
          .iter()
          .any(|column| column.name == **variable)
      })
      .cloned()
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }

    let prediction = LinearPrediction {
      target_variable: &command.target_variable,
      predictor_names: &predictors,
      predictor_coefficients: &coefficients,
      exposure_variable: None,
      intercept,
      outcome_variable: &outcome,
      residuals: command.kind == PredictKind::Residuals,
    };
    let next_dataset = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_linear_prediction_column(&dataset, &prediction)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let next_dataset = self.sync_active_dataset(next_dataset)?;
    Ok(ExecutionResult::Prediction(PredictionResult {
      dataset: next_dataset,
    }))
  }

  /// Current-data `xb`/residual prediction for a retained explicit design.
  ///
  /// The retained design defines source variables, product construction and
  /// dummy-column order, so invalid products or unknown levels yield NULL
  /// instead of silently scoring a different model.
  fn execute_design_prediction(
    &mut self,
    command: &PredictCommand,
    dataset: &DatasetInfo,
    design_terms: Vec<LinearDesignTerm>,
    include_intercept: bool,
    outcome: &str,
    coefficients: Vec<f64>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let required_columns = if include_intercept { 1 } else { 0 };
    let design_columns: usize = design_terms.iter().map(LinearDesignTerm::width).sum();
    if coefficients.len() != required_columns + design_columns {
      return Err(RuntimeError::PredictFailed);
    }
    if dataset
      .columns
      .iter()
      .any(|column| column.name == command.target_variable)
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: command.target_variable.clone(),
      });
    }
    let mut required = regress_design::design_input_variables(&design_terms);
    let residual = command.kind == PredictKind::Residuals;
    if residual {
      required.push(outcome.to_owned());
    }
    let missing = required
      .iter()
      .filter(|variable| {
        !dataset
          .columns
          .iter()
          .any(|column| column.name == variable.as_str())
      })
      .cloned()
      .collect::<Vec<_>>();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }

    let term_count = required.len() - usize::from(residual);
    let query = format!(
      "SELECT {} FROM {ACTIVE_TABLE}",
      required
        .iter()
        .map(|name| quote_identifier(name))
        .collect::<Vec<_>>()
        .join(", ")
    );
    let mut values = Vec::with_capacity(usize::try_from(dataset.row_count).unwrap_or(0));
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &query,
        |row| {
          let cells = (0..term_count)
            .map(|index| read_owned_cell(row, index, true, "could not read predictor cell"))
            .collect::<Result<Vec<_>, _>>()?;
          let value =
            match regress_design::expand_current_row(&design_terms, include_intercept, &cells)? {
              None => None,
              Some(columns) => {
                let mut index = 0usize;
                let mut xb = if include_intercept {
                  let value = coefficients[0];
                  index = 1;
                  value
                } else {
                  0.0
                };
                for column in columns {
                  xb += coefficients[index] * column;
                  index += 1;
                }
                if !xb.is_finite() {
                  return Err(RuntimeError::PredictFailed);
                }
                if residual {
                  let cell = read_owned_cell(row, term_count, true, "could not read outcome cell")?;
                  cell_to_f64(cell)
                    .filter(|value| value.is_finite())
                    .map(|value| value - xb)
                } else {
                  Some(xb)
                }
              }
            };
          if value.is_some_and(|value| !value.is_finite()) {
            return Err(RuntimeError::PredictFailed);
          }
          values.push(value);
          Ok(())
        },
        |message| RuntimeError::RegressFailed { message },
      )?;
    if u64::try_from(values.len()).ok() != Some(dataset.row_count) {
      return Err(RuntimeError::PredictFailed);
    }
    let next_dataset = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_numeric_prediction_column(dataset, &command.target_variable, &values)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let next_dataset = self.sync_active_dataset(next_dataset)?;
    Ok(ExecutionResult::Prediction(PredictionResult {
      dataset: next_dataset,
    }))
  }
}

fn affine_lincom_expression(
  expression: &GenerateExpression,
  parameter_indices: &HashMap<String, usize>,
  parameter_count: usize,
) -> Result<AffineCombination, RuntimeError> {
  match expression {
    GenerateExpression::Identifier(name) => {
      let Some(&index) = parameter_indices.get(name) else {
        return Err(RuntimeError::LincomFailed {
          message: format!("variable '{name}' not found in active model coefficients"),
        });
      };
      let mut weights = vec![0.0; parameter_count];
      weights[index] = 1.0;
      Ok(AffineCombination {
        offset: 0.0,
        weights,
      })
    }
    GenerateExpression::Number(text) => {
      let value = text
        .parse::<f64>()
        .map_err(|_| RuntimeError::LincomFailed {
          message: "unsupported expression type in linear testing".to_owned(),
        })?;
      Ok(AffineCombination {
        offset: value,
        weights: vec![0.0; parameter_count],
      })
    }
    GenerateExpression::UnaryMinus(operand) => {
      let mut affine = affine_lincom_expression(operand, parameter_indices, parameter_count)?;
      affine.offset = -affine.offset;
      for weight in &mut affine.weights {
        *weight = -*weight;
      }
      Ok(affine)
    }
    GenerateExpression::Binary {
      left,
      operator,
      right,
    } => {
      let left_depends = lincom_expression_depends_on_coefficients(left);
      let right_depends = lincom_expression_depends_on_coefficients(right);
      if *operator == GenerateBinaryOperator::Multiply && left_depends && right_depends {
        return Err(RuntimeError::LincomFailed {
          message: "nonlinear coefficient multiplication is not supported in linear testing"
            .to_owned(),
        });
      }
      if *operator == GenerateBinaryOperator::Divide && right_depends {
        return Err(RuntimeError::LincomFailed {
          message: "nonlinear coefficient division is not supported in linear testing".to_owned(),
        });
      }

      let left = affine_lincom_expression(left, parameter_indices, parameter_count)?;
      let right = affine_lincom_expression(right, parameter_indices, parameter_count)?;
      match operator {
        GenerateBinaryOperator::Add => Ok(combine_affine(left, right, false)),
        GenerateBinaryOperator::Subtract => Ok(combine_affine(left, right, true)),
        GenerateBinaryOperator::Multiply => {
          let (mut affine, scale) = if left_depends {
            (left, right.offset)
          } else if right_depends {
            (right, left.offset)
          } else {
            (left, right.offset)
          };
          affine.offset *= scale;
          for weight in &mut affine.weights {
            *weight *= scale;
          }
          Ok(affine)
        }
        GenerateBinaryOperator::Divide => {
          if right.offset == 0.0 {
            return Err(RuntimeError::LincomFailed {
              message: "division by zero in expression".to_owned(),
            });
          }
          let scale = 1.0 / right.offset;
          let mut affine = left;
          affine.offset *= scale;
          for weight in &mut affine.weights {
            *weight *= scale;
          }
          Ok(affine)
        }
        unsupported => Err(RuntimeError::LincomFailed {
          message: format!(
            "unsupported binary operator: {}",
            lincom_operator_text(*unsupported)
          ),
        }),
      }
    }
    GenerateExpression::FunctionCall { .. } => Err(RuntimeError::LincomFailed {
      message: "functions are not supported in linear testing".to_owned(),
    }),
    GenerateExpression::String(_) | GenerateExpression::Null => Err(RuntimeError::LincomFailed {
      message: "unsupported expression type in linear testing".to_owned(),
    }),
  }
}

fn affine_test_expression(
  expression: &GenerateExpression,
  parameter_indices: &HashMap<String, usize>,
  parameter_count: usize,
) -> Result<AffineCombination, String> {
  match affine_lincom_expression(expression, parameter_indices, parameter_count) {
    Ok(affine) => Ok(affine),
    Err(RuntimeError::LincomFailed { message }) => Err(message),
    Err(error) => Err(error.to_string()),
  }
}

fn combine_affine(
  left: AffineCombination,
  right: AffineCombination,
  subtract: bool,
) -> AffineCombination {
  let sign = if subtract { -1.0 } else { 1.0 };
  AffineCombination {
    offset: left.offset + sign * right.offset,
    weights: left
      .weights
      .iter()
      .zip(right.weights.iter())
      .map(|(&left, &right)| left + sign * right)
      .collect(),
  }
}

fn lincom_expression_depends_on_coefficients(expression: &GenerateExpression) -> bool {
  match expression {
    GenerateExpression::Identifier(_) => true,
    GenerateExpression::UnaryMinus(operand) => lincom_expression_depends_on_coefficients(operand),
    GenerateExpression::Binary { left, right, .. } => {
      lincom_expression_depends_on_coefficients(left)
        || lincom_expression_depends_on_coefficients(right)
    }
    GenerateExpression::FunctionCall { arguments, .. } => arguments
      .iter()
      .any(lincom_expression_depends_on_coefficients),
    GenerateExpression::Number(_) | GenerateExpression::String(_) | GenerateExpression::Null => {
      false
    }
  }
}

fn lincom_operator_text(operator: GenerateBinaryOperator) -> &'static str {
  match operator {
    GenerateBinaryOperator::Add => "+",
    GenerateBinaryOperator::Subtract => "-",
    GenerateBinaryOperator::Multiply => "*",
    GenerateBinaryOperator::Divide => "/",
    GenerateBinaryOperator::Equal => "==",
    GenerateBinaryOperator::NotEqual => "!=",
    GenerateBinaryOperator::Less => "<",
    GenerateBinaryOperator::LessOrEqual => "<=",
    GenerateBinaryOperator::Greater => ">",
    GenerateBinaryOperator::GreaterOrEqual => ">=",
  }
}

fn format_lincom_expression(expression: &GenerateExpression) -> String {
  match expression {
    GenerateExpression::Identifier(name) => name.clone(),
    GenerateExpression::Number(text) => format_lincom_number(text),
    GenerateExpression::UnaryMinus(operand) => {
      format!("-({})", format_lincom_expression(operand))
    }
    GenerateExpression::Binary {
      left,
      operator,
      right,
    } => format!(
      "({} {} {})",
      format_lincom_expression(left),
      lincom_operator_text(*operator),
      format_lincom_expression(right)
    ),
    GenerateExpression::String(_)
    | GenerateExpression::Null
    | GenerateExpression::FunctionCall { .. } => "<expr>".to_owned(),
  }
}

fn format_test_constraint(expression: &GenerateExpression) -> String {
  match expression {
    GenerateExpression::Binary {
      left,
      operator: GenerateBinaryOperator::Subtract,
      right,
    } => format!(
      "{} = {}",
      format_lincom_expression(left),
      format_lincom_expression(right)
    ),
    _ => format!("{} = 0", format_lincom_expression(expression)),
  }
}

fn format_lincom_number(text: &str) -> String {
  if !text.contains('.') {
    let integer = text.trim_start_matches('0');
    return if integer.is_empty() {
      "0".to_owned()
    } else {
      integer.to_owned()
    };
  }
  let Ok(value) = text.parse::<f64>() else {
    return text.to_owned();
  };
  python_float_literal(value)
}

fn python_float_literal(value: f64) -> String {
  if !value.is_finite() {
    return value.to_string();
  }
  if value == 0.0 {
    return "0.0".to_owned();
  }

  let rendered = value.to_string();
  let (mantissa, exponent) = rendered
    .split_once('e')
    .or_else(|| rendered.split_once('E'))
    .map(|(mantissa, exponent)| (mantissa, exponent.parse::<i32>().unwrap_or(0)))
    .unwrap_or((&rendered, 0));
  let (sign, unsigned_mantissa) = mantissa
    .strip_prefix('-')
    .map(|unsigned| ("-", unsigned))
    .unwrap_or(("", mantissa));
  let decimal_position = unsigned_mantissa
    .find('.')
    .unwrap_or(unsigned_mantissa.len()) as i32;
  let digits = unsigned_mantissa
    .chars()
    .filter(char::is_ascii_digit)
    .collect::<String>();
  let Some(first_nonzero) = digits.bytes().position(|digit| digit != b'0') else {
    return "0.0".to_owned();
  };
  let order = exponent + decimal_position - first_nonzero as i32 - 1;
  let significant = digits[first_nonzero..].trim_end_matches('0');

  // Python keeps this exponent range in fixed notation when formatting float literals.
  if !(-4..16).contains(&order) {
    let mantissa = if significant.len() == 1 {
      significant.to_owned()
    } else {
      format!("{}.{}", &significant[..1], &significant[1..])
    };
    return format!("{sign}{mantissa}e{order:+03}");
  }

  let decimal_position = order + 1;
  let fixed = if decimal_position <= 0 {
    format!(
      "0.{}{significant}",
      "0".repeat((-decimal_position) as usize)
    )
  } else if decimal_position as usize >= significant.len() {
    format!(
      "{}{zeros}.0",
      significant,
      zeros = "0".repeat(decimal_position as usize - significant.len())
    )
  } else {
    let split = decimal_position as usize;
    format!("{}.{}", &significant[..split], &significant[split..])
  };
  format!("{sign}{fixed}")
}

// Preserve decimal/wide identity for the new resampling contract without
// changing historical regression grouping. Floating nonfinite keys are excluded.
fn bootstrap_cluster_key(cell: &CellValue) -> Result<Option<String>, RuntimeError> {
  match cell {
    CellValue::Decimal { value, scale, .. } => Ok(Some(python_decimal_label(*value, *scale))),
    CellValue::Float(v) if !v.is_finite() => Ok(None),
    CellValue::Float(v) if *v == 0.0 => Ok(Some("0".into())),
    CellValue::Null
    | CellValue::Text(_)
    | CellValue::SignedInteger(_)
    | CellValue::UnsignedInteger(_)
    | CellValue::Float(_)
    | CellValue::Boolean(_) => Ok(cell_to_string(cell)),
    _ => Err(RuntimeError::BootstrapFailed(
      "cluster keys must be numeric, text or boolean".into(),
    )),
  }
}

fn cell_to_string(cell: &CellValue) -> Option<String> {
  match cell {
    CellValue::Null => None,
    CellValue::Text(s) => Some(s.clone()),
    CellValue::SignedInteger(i) => Some(i.to_string()),
    CellValue::UnsignedInteger(u) => Some(u.to_string()),
    CellValue::Float(f) => Some(f.to_string()),
    CellValue::Boolean(b) => Some(b.to_string()),
    CellValue::Decimal { value, scale, .. } => {
      let divisor = 10f64.powi(*scale as i32);
      Some(((*value as f64) / divisor).to_string())
    }
    _ => None,
  }
}

fn validate_ttest_numeric(dataset: &DatasetInfo, variables: &[&str]) -> Result<(), RuntimeError> {
  let unknown = variables
    .iter()
    .filter(|variable| {
      !dataset
        .columns
        .iter()
        .any(|column| column.name == **variable)
    })
    .map(|variable| (*variable).to_owned())
    .collect::<Vec<_>>();
  if !unknown.is_empty() {
    return Err(RuntimeError::TtestUnknownVariable { variables: unknown });
  }

  let non_numeric = variables
    .iter()
    .filter(|variable| {
      dataset
        .columns
        .iter()
        .find(|column| column.name == **variable)
        .is_none_or(|column| !is_numeric_data_type(&column.data_type))
    })
    .map(|variable| (*variable).to_owned())
    .collect::<Vec<_>>();
  if !non_numeric.is_empty() {
    return Err(RuntimeError::TtestRequiresNumeric {
      variables: non_numeric,
    });
  }
  Ok(())
}

#[derive(Debug, Clone, Copy)]
enum TtestGroupValueKind {
  Numeric,
  Boolean,
  Blob,
  Temporal,
  Text,
}

fn ttest_group_expression(
  variable: &str,
  data_type: &str,
) -> Result<(String, TtestGroupValueKind), RuntimeError> {
  let quoted = quote_identifier(variable);
  let base_type = data_type
    .trim()
    .to_ascii_uppercase()
    .split('(')
    .next()
    .unwrap_or_default()
    .trim()
    .to_owned();
  if is_numeric_data_type(data_type) {
    return Ok((quoted, TtestGroupValueKind::Numeric));
  }
  if matches!(base_type.as_str(), "BOOLEAN" | "BOOL") {
    return Ok((
      format!("CASE WHEN {quoted} THEN 'True' ELSE 'False' END"),
      TtestGroupValueKind::Boolean,
    ));
  }
  if base_type == "BLOB" {
    return Ok((format!("hex({quoted})"), TtestGroupValueKind::Blob));
  }
  if matches!(
    base_type.as_str(),
    "DATE" | "TIME" | "TIMESTAMP" | "TIMESTAMP_S" | "TIMESTAMP_MS" | "TIMESTAMP_NS"
  ) {
    return Ok((
      format!("CAST({quoted} AS VARCHAR)"),
      TtestGroupValueKind::Temporal,
    ));
  }
  if matches!(
    base_type.as_str(),
    "VARCHAR" | "CHAR" | "BPCHAR" | "STRING" | "TEXT" | "UUID" | "JSON" | "ENUM" | "BIT"
  ) {
    return Ok((
      format!("CAST({quoted} AS VARCHAR)"),
      TtestGroupValueKind::Text,
    ));
  }
  Err(RuntimeError::TtestUnsupportedGroupType {
    variable: variable.to_owned(),
    data_type: data_type.to_owned(),
  })
}

fn ttest_group_stats(
  name: &str,
  statistics: &tabdat_stats::TtestSampleStatistics,
) -> TtestGroupStats {
  TtestGroupStats {
    name: name.to_owned(),
    observations: statistics.observations,
    mean: statistics.mean,
    standard_error: statistics.standard_error,
    standard_deviation: statistics.standard_deviation,
    ci_lower: statistics.ci_lower,
    ci_upper: statistics.ci_upper,
  }
}

fn python_ttest_group_label(value: &CellValue) -> Option<String> {
  match value {
    CellValue::Null => None,
    CellValue::Boolean(value) => Some(if *value { "True" } else { "False" }.to_owned()),
    CellValue::SignedInteger(value) => Some(value.to_string()),
    CellValue::UnsignedInteger(value) => Some(value.to_string()),
    CellValue::Float(value) => Some(python_ttest_float_label(*value)),
    CellValue::Decimal { scale, value, .. } => Some(python_decimal_label(*value, *scale)),
    CellValue::Text(value) => Some(value.clone()),
    CellValue::Bytes(value) => Some(python_bytes_repr(value)),
  }
}

fn python_ttest_float_label(value: f64) -> String {
  if value.is_nan() {
    "nan".to_owned()
  } else if value == f64::INFINITY {
    "inf".to_owned()
  } else if value == f64::NEG_INFINITY {
    "-inf".to_owned()
  } else if value == 0.0 && value.is_sign_negative() {
    "-0.0".to_owned()
  } else {
    python_float_literal(value)
  }
}

fn python_decimal_label(value: i128, scale: u8) -> String {
  let negative = value < 0;
  let digits = value.unsigned_abs().to_string();
  let scale = usize::from(scale);
  let rendered = if scale == 0 {
    digits
  } else if digits.len() <= scale {
    format!("0.{}{digits}", "0".repeat(scale - digits.len()))
  } else {
    let split = digits.len() - scale;
    format!("{}.{}", &digits[..split], &digits[split..])
  };
  if negative {
    format!("-{rendered}")
  } else {
    rendered
  }
}

fn python_temporal_label(value: &str) -> String {
  let Some((prefix, fractional)) = value.rsplit_once('.') else {
    return value.to_owned();
  };
  let precision = fractional.bytes().take_while(u8::is_ascii_digit).count();
  if precision == 0 {
    return value.to_owned();
  }
  let mut micros = fractional[..precision.min(6)].to_owned();
  micros.push_str(&"0".repeat(6 - micros.len()));
  let micros_value = micros.parse::<u32>().unwrap_or(0);
  let suffix = &fractional[precision..];
  if micros_value == 0 {
    format!("{prefix}{suffix}")
  } else {
    format!("{prefix}.{micros}{suffix}")
  }
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
  let (pairs, remainder) = value.as_bytes().as_chunks::<2>();
  if !remainder.is_empty() {
    return None;
  }
  pairs
    .iter()
    .map(|&[high, low]| {
      let high = char::from(high).to_digit(16)?;
      let low = char::from(low).to_digit(16)?;
      Some(((high << 4) | low) as u8)
    })
    .collect()
}

fn python_bytes_repr(value: &[u8]) -> String {
  let quote = if value.contains(&b'\'') && !value.contains(&b'"') {
    b'"'
  } else {
    b'\''
  };
  let mut rendered = String::from("b");
  rendered.push(char::from(quote));
  for &byte in value {
    match byte {
      b'\\' => rendered.push_str("\\\\"),
      b'\t' => rendered.push_str("\\t"),
      b'\n' => rendered.push_str("\\n"),
      b'\r' => rendered.push_str("\\r"),
      byte if byte == quote => {
        rendered.push('\\');
        rendered.push(char::from(byte));
      }
      0x20..=0x7e => rendered.push(char::from(byte)),
      byte => rendered.push_str(&format!("\\x{byte:02x}")),
    }
  }
  rendered.push(char::from(quote));
  rendered
}

#[cfg(test)]
mod tests {
  use super::decode_hex;
  use crate::{
    Command, EstatCommand, EstatSubcommand, EstimationState, ExecutionResult, RandomEffectsState,
    Session,
  };

  fn equal_group_state() -> RandomEffectsState {
    let rows: Vec<_> = include_str!(
      "../../tabdat-stats/tests/fixtures/panel_joint_equal_group_hausman/balanced_input.csv"
    )
    .lines()
    .skip(1)
    .map(|l| l.split(',').collect::<Vec<_>>())
    .collect();
    let n = rows.len();
    let sample = tabdat_stats::EstimationSample::new(
      (0..n).collect(),
      n,
      0,
      None,
      Some(rows.iter().map(|r| r[8].to_owned()).collect()),
    )
    .unwrap();
    let problem = tabdat_stats::EstimationProblem::new(
      "lnexp12m",
      ["lnhhexp", "age", "sex", "hhsize", "farm", "educ"]
        .map(str::to_owned)
        .to_vec(),
      rows.iter().map(|r| r[1].parse().unwrap()).collect(),
      rows
        .iter()
        .map(|r| [7, 2, 3, 4, 5, 6].map(|j| r[j].parse().unwrap()).to_vec())
        .collect(),
    )
    .unwrap()
    .with_sample(sample);
    let result = tabdat_stats::fit_random_effects_equal_group_between(&problem, "commune").unwrap();
    RandomEffectsState {
      time_variable: "source_row".into(),
      entity_data_type: "BIGINT".into(),
      result,
      unit_predictions: Vec::new(),
      hausman_problem: Some(problem),
    }
  }
  fn hausman() -> Command {
    Command::Estat {
      command: EstatCommand {
        subcommand: EstatSubcommand::Hausman,
      },
    }
  }

  #[test]
  fn owned_joint_comparison_needs_no_active_data_or_backend_and_is_read_only() {
    let mut session = Session::new();
    session.estimation = Some(EstimationState::RandomEffects(
      Box::new(equal_group_state()),
    ));
    let before = session.state();
    let ExecutionResult::JointPanelHausman(h) = session.execute(hausman()).unwrap() else {
      panic!()
    };
    assert_eq!((h.observation_count, h.group_count, h.df), (192, 32, 6));
    assert_eq!(session.state(), before);
    assert!(session.backend.is_none());
  }

  #[test]
  fn joint_legacy_missing_and_forged_design_or_model_fail_without_mutation() {
    let original = equal_group_state();
    // Domain wire tests separately verify that old snapshots decode this way.
    let mut old = original.clone();
    old.hausman_problem = None;
    let mut variants = vec![old];
    let mut bad = original.clone();
    bad.result.gls.coefficients[0].value += 0.1;
    variants.push(bad);
    let mut bad = original.clone();
    bad.result.gls.covariance.matrix[1][1] *= 1.2;
    variants.push(bad);
    let mut bad = original.clone();
    bad
      .result
      .gls
      .sample
      .as_mut()
      .unwrap()
      .retained_indices
      .swap(0, 1);
    variants.push(bad);
    let mut bad = original.clone();
    bad.hausman_problem.as_mut().unwrap().response[0] += 0.1;
    variants.push(bad);
    let mut bad = original.clone();
    bad.result.predictor_names = vec!["x".into(); 17];
    variants.push(bad);
    let mut bad = original.clone();
    bad.result.gls.fit_statistics.observation_count = 40001;
    variants.push(bad);
    let mut bad = original;
    bad.result.gls.covariance.covariance_type = tabdat_stats::CovarianceType::RobustHc1;
    variants.push(bad);
    for (i, state) in variants.into_iter().enumerate() {
      let mut session = Session::new();
      session.estimation = Some(EstimationState::RandomEffects(Box::new(state)));
      let before = session.state();
      assert!(session.execute(hausman()).is_err(), "forgery {i} accepted");
      assert_eq!(session.state(), before, "forgery {i}");
      assert!(session.backend.is_none());
    }
  }

  #[test]
  fn hex_decoding_requires_complete_valid_pairs() {
    for (text, expected) in [
      ("", vec![]),
      ("00", vec![0]),
      ("aF01", vec![175, 1]),
      ("Ff", vec![255]),
    ] {
      assert_eq!(decode_hex(text), Some(expected), "{text}");
    }
    for text in ["0", "abc", "gg", "0g", "g0", "λ", "aλ", "00 1", "0x00"] {
      assert_eq!(decode_hex(text), None, "{text}");
    }
  }
}

use crate::*;
use tabdat_stats::ZeroInflatedLaw;

pub(crate) const MAX_COUNT_POINT_EXPANSION_WORK: usize = 10_000_000;

#[derive(Clone, Copy)]
pub(crate) enum CountFamily {
  Poisson,
  Nb2,
  Hurdle(ZeroInflatedLaw),
  ZeroInflated(ZeroInflatedLaw),
  ConditionalPoisson,
  GammaPoisson,
  NormalPoisson,
}

#[derive(Clone, Copy)]
pub(crate) enum CountFixedTerm<'a> {
  Offset(&'a str),
  Exposure(&'a str),
}

impl<'a> CountFixedTerm<'a> {
  pub(crate) fn from_options(
    family: CountFamily,
    offset_variable: Option<&'a str>,
    exposure_variable: Option<&'a str>,
  ) -> Result<Option<Self>, RuntimeError> {
    match (offset_variable, exposure_variable) {
      (Some(_), Some(_)) => Err(family.error("cannot combine offset and exposure")),
      (Some(variable), None) => Ok(Some(Self::Offset(variable))),
      (None, Some(variable)) => Ok(Some(Self::Exposure(variable))),
      (None, None) => Ok(None),
    }
  }

  pub(crate) fn variable(self) -> &'a str {
    match self {
      Self::Offset(variable) | Self::Exposure(variable) => variable,
    }
  }
}
/// Retained count-model inputs shared by the distribution and mean paths.
pub(crate) struct CountPredictionFit<'a> {
  pub family: CountFamily,
  pub problem: &'a tabdat_stats::EstimationProblem,
  pub estimates: &'a [tabdat_stats::PoissonEstimate],
  pub covariance: &'a [Vec<f64>],
  pub law: tabdat_stats::CountProbabilityLaw,
  pub offset_variable: Option<&'a String>,
  pub exposure_variable: Option<&'a String>,
}

pub(crate) fn count_prediction_fit(
  fit: &Option<EstimationState>,
) -> Option<CountPredictionFit<'_>> {
  use tabdat_stats::CountProbabilityLaw;
  match fit {
    Some(EstimationState::PoissonFit(state)) => Some(CountPredictionFit {
      family: CountFamily::Poisson,
      problem: &state.problem,
      estimates: &state.result.coefficients,
      covariance: &state.result.covariance,
      law: CountProbabilityLaw::Poisson,
      offset_variable: state.result.offset_variable.as_ref(),
      exposure_variable: state.result.exposure_variable.as_ref(),
    }),
    Some(EstimationState::NegativeBinomialFit(state)) => Some(CountPredictionFit {
      family: CountFamily::Nb2,
      problem: &state.problem,
      estimates: &state.result.coefficients,
      covariance: &state.result.covariance,
      law: CountProbabilityLaw::Nb2 {
        alpha: state.result.dispersion.alpha,
      },
      offset_variable: state.result.offset_variable.as_ref(),
      exposure_variable: state.result.exposure_variable.as_ref(),
    }),
    _ => None,
  }
}

impl CountFamily {
  pub(crate) fn command(self) -> &'static str {
    match self {
      Self::Poisson => "poisson",
      Self::Nb2 => "nbreg",
      Self::Hurdle(_) => "hurdle",
      Self::ZeroInflated(ZeroInflatedLaw::Poisson) => "zip",
      Self::ZeroInflated(ZeroInflatedLaw::Nb2) => "zinb",
      Self::ConditionalPoisson | Self::GammaPoisson | Self::NormalPoisson => "xtpoisson",
    }
  }
  pub(crate) fn maximum(self) -> i128 {
    match self {
      Self::Poisson => 9_007_199_254_740_991,
      Self::Nb2
      | Self::Hurdle(_)
      | Self::ZeroInflated(_)
      | Self::ConditionalPoisson
      | Self::GammaPoisson
      | Self::NormalPoisson => 100_000,
    }
  }
  pub(crate) fn error(self, message: impl Into<String>) -> RuntimeError {
    match self {
      Self::Poisson => RuntimeError::PoissonFailed {
        message: message.into(),
      },
      Self::Hurdle(_) => RuntimeError::HurdleFailed {
        message: message.into(),
      },
      Self::ZeroInflated(_) => RuntimeError::ZeroInflatedFailed {
        command: self.command(),
        message: message.into(),
      },
      Self::Nb2 => RuntimeError::NbregFailed {
        message: message.into(),
      },
      Self::ConditionalPoisson | Self::GammaPoisson | Self::NormalPoisson => {
        RuntimeError::XtPoissonFailed {
          message: message.into(),
        }
      }
    }
  }
  fn count_error(self) -> RuntimeError {
    self.error(match self {
      Self::Poisson => "outcome must be an exact nonnegative integer at most 2^53-1 on the complete finite estimation sample",
      Self::Hurdle(_)|Self::ZeroInflated(_) => "outcome must be an exact nonnegative integer in 0..100000 on the joint sample",
      Self::Nb2 => "NB2 outcome must be an exact nonnegative integer in 0..100000 on the complete finite estimation sample",
      Self::ConditionalPoisson => "conditional Poisson outcome must be an exact nonnegative integer in 0..100000 on the complete finite estimation sample",
      Self::GammaPoisson => "gamma RE Poisson outcome must be an exact nonnegative integer in 0..100000 on the complete finite estimation sample",
      Self::NormalPoisson => "normal RE Poisson outcome must be an exact nonnegative integer in 0..100000 on the complete finite estimation sample",
    })
  }
  pub(crate) fn current_outcome_error(self) -> RuntimeError {
    self.error(format!(
      "current outcome must be an exact nonnegative integer in 0..={} or missing",
      self.maximum()
    ))
  }
  pub(crate) fn prediction_error(self) -> RuntimeError {
    match self {
      Self::Poisson => RuntimeError::PredictPoissonUnsupported,
      Self::Nb2 => RuntimeError::PredictNbregUnsupported,
      Self::Hurdle(_)=>self.error("predict supports xb, n, pr, positive, pmf(k), cdf(k), residuals or pearson without intervals"),
      Self::ZeroInflated(_) => self.error(
        "predict supports xb, n, pr, pmf(k), cdf(k), residuals or pearson without intervals",
      ),
      Self::ConditionalPoisson => {
        self.error("conditional Poisson supports xb, n or residuals only")
      }
      Self::GammaPoisson => {
        self.error("gamma RE Poisson supports marginal xb, n or residuals only")
      }
      Self::NormalPoisson => {
        self.error("normal RE Poisson supports fixed xb, marginal n or residuals only")
      }
    }
  }
}

// Validate loaded integer identity BEFORE f64 rounding, jointly with model
// missingness. This does not recover digits a loader already rounded to DOUBLE.
pub(crate) fn exact_count(cell: &CellValue, maximum: i128) -> Option<f64> {
  match cell {
    CellValue::Float(y)
      if y.is_finite() && *y >= 0.0 && *y <= maximum as f64 && y.fract() == 0.0 =>
    {
      Some(if *y == 0.0 { 0.0 } else { *y })
    }
    CellValue::SignedInteger(y) if (0..=maximum).contains(y) => Some(*y as f64),
    CellValue::UnsignedInteger(y) if *y <= maximum as u128 => Some(*y as f64),
    CellValue::Decimal { value, scale, .. } if *value >= 0 => {
      let divisor = 10_i128.checked_pow(u32::from(*scale))?;
      (*value % divisor == 0 && *value / divisor <= maximum).then(|| (*value / divisor) as f64)
    }
    _ => None,
  }
}
impl Session {
  pub(crate) fn count_problem(
    &self,
    family: CountFamily,
    outcome: &str,
    predictors: &[String],
    include_intercept: bool,
    cluster_variable: Option<&str>,
    fixed_term: Option<CountFixedTerm<'_>>,
  ) -> Result<(tabdat_stats::EstimationProblem, Vec<f64>), RuntimeError> {
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: family.command(),
      })?;
    let variables: Vec<&str> = std::iter::once(outcome)
      .chain(predictors.iter().map(String::as_str))
      .chain(fixed_term.map(CountFixedTerm::variable))
      .collect();
    for name in &variables {
      let column = dataset
        .columns
        .iter()
        .find(|c| c.name == *name)
        .ok_or_else(|| family.error(format!("unknown variable: {name}")))?;
      if !is_numeric_data_type(&column.data_type) {
        return Err(family.error(format!("numeric variable required: {name}")));
      }
    }
    let mut columns: Vec<String> = variables
      .iter()
      .map(|name| quote_identifier(name))
      .collect();
    if let Some(name) = cluster_variable {
      let column = dataset
        .columns
        .iter()
        .find(|c| c.name == name)
        .ok_or_else(|| family.error(format!("unknown cluster variable: {name}")))?;
      if !is_numeric_data_type(&column.data_type)
        && !matches!(column.data_type.as_str(), "VARCHAR" | "BOOLEAN")
      {
        return Err(family.error("cluster variable must be numeric, text or boolean"));
      }
      columns.push(quote_identifier(name));
    }
    let query = format!("SELECT {} FROM {ACTIVE_TABLE}", columns.join(", "));
    let (mut total, mut retained, mut response, mut design, mut cluster_groups, mut offsets) = (
      0,
      Vec::new(),
      Vec::new(),
      Vec::new(),
      Vec::new(),
      Vec::new(),
    );
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset {
        command: family.command(),
      })?
      .visit_rows(
        &query,
        |row| {
          let index = total;
          total += 1;
          let mut values = Vec::with_capacity(variables.len());
          let mut count = None;
          for j in 0..variables.len() {
            let cell = row.cell(j).map_err(|e| match e {
              CellReadError::Backend(message) => family.error(message),
              _ => family.error("could not read count-model numeric cell"),
            })?;
            if j == 0 {
              count = exact_count(cell, family.maximum());
            }
            match cell_to_f64(cell) {
              Some(value) if value.is_finite() => values.push(value),
              _ => return Ok(()),
            }
          }
          let group = if cluster_variable.is_some() {
            let cell = row
              .cell(variables.len())
              .map_err(|_| family.error("could not read cluster cell"))?;
            let Some(group) = cluster_key(cell).map_err(|message| family.error(message))? else {
              if matches!(family, CountFamily::Hurdle(_)) {
                return Err(
                  family.error("requires complete finite cluster keys on the joint hurdle sample"),
                );
              }
              if matches!(family, CountFamily::ZeroInflated(_)) {
                return Err(family.error(
                  "requires complete finite cluster keys on the joint count and inflation sample",
                ));
              }
              return Ok(());
            };
            Some(group)
          } else {
            None
          };
          // Joint model/cluster exclusions precede finite count-domain rejection.
          let count = count.ok_or_else(|| family.count_error())?;
          if matches!(
            family,
            CountFamily::Hurdle(_) | CountFamily::ZeroInflated(_)
          ) && retained.len() >= 100_000
          {
            return Err(family.error("two-part counts require N<=100000"));
          }
          retained.push(index);
          response.push(count);
          design.push(values[1..1 + predictors.len()].to_vec());
          let offset = match fixed_term {
            Some(CountFixedTerm::Offset(_)) => *values.last().unwrap(),
            Some(CountFixedTerm::Exposure(_)) => {
              let exposure = *values.last().unwrap();
              if exposure <= 0.0 {
                return Err(
                  family.error("exposure must be positive on complete finite estimation rows"),
                );
              }
              exposure
            }
            None => 0.0,
          };
          offsets.push(offset);
          if let Some(group) = group {
            cluster_groups.push(group);
          }
          Ok(())
        },
        |message| family.error(message),
      )?;
    if retained.is_empty() {
      return Err(family.error("no complete finite observations"));
    }
    let dropped = total - retained.len();
    let sample = tabdat_stats::EstimationSample::new(
      retained,
      total,
      dropped,
      None,
      cluster_variable.is_some().then_some(cluster_groups),
    )
    .map_err(|e| family.error(e.to_string()))?;
    Ok((
      tabdat_stats::EstimationProblem::new(outcome, predictors.to_vec(), response, design)
        .map_err(|e| family.error(e.to_string()))?
        .with_intercept(include_intercept)
        .with_sample(sample),
      offsets,
    ))
  }

  pub(crate) fn execute_count_probability_table(
    &self,
    tail_from: usize,
  ) -> Result<ExecutionResult, RuntimeError> {
    use tabdat_stats::CountProbabilityLaw;
    let (distribution, problem, means) = match &self.estimation {
      Some(EstimationState::PoissonFit(state)) => (
        CountProbabilityLaw::Poisson,
        &state.problem,
        &state.result.fitted_means,
      ),
      Some(EstimationState::NegativeBinomialFit(state)) => (
        CountProbabilityLaw::Nb2 {
          alpha: state.result.dispersion.alpha,
        },
        &state.problem,
        &state.result.fitted_means,
      ),
      _ => return Err(RuntimeError::EstatCountProbRequiresPriorCount),
    };
    let table =
      tabdat_stats::count_probability_table(distribution, &problem.response, means, tail_from)
        .map_err(|error| RuntimeError::EstatCountProbFailed {
          message: error.to_string(),
        })?;
    Ok(ExecutionResult::CountProbabilities(Box::new(
      CountProbabilityResult {
        outcome: problem.outcome.clone(),
        distribution,
        sample: problem.sample.clone(),
        table,
      },
    )))
  }

  pub(crate) fn execute_nb2_count_goodness_of_fit(
    &self,
    tail_from: usize,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::NegativeBinomialFit(state)) = &self.estimation else {
      return Err(RuntimeError::EstatCountGofRequiresPriorNb2);
    };
    let test = tabdat_stats::nb2_count_goodness_of_fit(&state.problem, &state.result, tail_from)
      .map_err(|error| RuntimeError::EstatCountGofFailed {
        message: error.to_string(),
      })?;
    Ok(ExecutionResult::CountGoodnessOfFit(Box::new(
      CountGoodnessOfFitResult {
        outcome: state.problem.outcome.clone(),
        sample: state.problem.sample.clone(),
        test,
      },
    )))
  }

  pub(crate) fn execute_count_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let CountPredictionFit {
      family,
      problem,
      estimates,
      covariance,
      law,
      offset_variable,
      exposure_variable,
    } =
      count_prediction_fit(&self.estimation).ok_or(RuntimeError::PredictRequiresPriorRegression)?;
    let interval_kind = matches!(
      command.kind,
      PredictKind::CountPmf(_)
        | PredictKind::CountCdf(_)
        | PredictKind::CountPmfVariable
        | PredictKind::CountCdfVariable
    ) || command.kind == PredictKind::MeanCount;
    let current_residual = matches!(
      command.kind,
      PredictKind::Residuals | PredictKind::PearsonResiduals | PredictKind::DevianceResiduals
    );
    if !matches!(
      command.kind,
      PredictKind::Xb
        | PredictKind::MeanCount
        | PredictKind::Residuals
        | PredictKind::PearsonResiduals
        | PredictKind::DevianceResiduals
        | PredictKind::CountPmf(_)
        | PredictKind::CountPmfStandardError(_)
        | PredictKind::CountCdf(_)
        | PredictKind::CountCdfStandardError(_)
        | PredictKind::CountPmfVariable
        | PredictKind::CountPmfVariableStandardError
        | PredictKind::CountCdfVariable
        | PredictKind::CountCdfVariableStandardError
    ) || (command.interval && !interval_kind)
      || command.std
      || command.saving.is_some()
    {
      return Err(family.prediction_error());
    }
    let variable_cutoff = matches!(
      command.kind,
      PredictKind::CountPmfVariable
        | PredictKind::CountPmfVariableStandardError
        | PredictKind::CountCdfVariable
        | PredictKind::CountCdfVariableStandardError
    );
    if variable_cutoff != command.count_cutoff_variable.is_some() {
      return Err(
        family.error("current-row probability prediction requires exactly one cutoff variable"),
      );
    }
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    let lower_target = format!("{}_lower", command.target_variable);
    let upper_target = format!("{}_upper", command.target_variable);
    let target_names = if command.interval {
      vec![
        command.target_variable.as_str(),
        lower_target.as_str(),
        upper_target.as_str(),
      ]
    } else {
      vec![command.target_variable.as_str()]
    };
    if let Some(existing) = dataset.columns.iter().find(|column| {
      target_names
        .iter()
        .any(|name| column.name.eq_ignore_ascii_case(name))
    }) {
      return Err(RuntimeError::PredictTargetExists {
        variable: existing.name.clone(),
      });
    }
    let interval_level = if command.interval {
      let level = command
        .level
        .parse::<f64>()
        .map_err(|_| family.error("predict interval level must be numeric"))?;
      if !level.is_finite() || !(0.0..100.0).contains(&level) {
        return Err(family.error("predict interval level must be between 0 and 100"));
      }
      if command.kind == PredictKind::MeanCount {
        let tail_probability = (100.0 - level) / 200.0;
        if tail_probability <= 0.0 || tail_probability >= 0.5 {
          return Err(
            family
              .error("predict interval level is too close to 0 or 100 to represent equal tails"),
          );
        }
      } else {
        let upper_probability = 0.5 + level / 200.0;
        if upper_probability <= 0.5 || upper_probability >= 1.0 {
          return Err(family.error(
            "predict interval level is too close to 0 or 100 to represent a finite normal critical value",
          ));
        }
      }
      level
    } else {
      95.0
    };
    let mut predictors = problem.predictor_names.clone();
    if let Some(name) = offset_variable {
      predictors.push(name.clone());
    }
    let mut required_variables = predictors.clone();
    if let Some(name) = exposure_variable {
      required_variables.push(name.clone());
    }
    if current_residual {
      required_variables.push(problem.outcome.clone());
    }
    let missing: Vec<_> = required_variables
      .iter()
      .filter(|name| !dataset.columns.iter().any(|c| c.name == **name))
      .cloned()
      .collect();
    if !missing.is_empty() {
      return Err(RuntimeError::PredictUnknownVariable { variables: missing });
    }
    if let Some(name) = &command.count_cutoff_variable
      && !dataset.columns.iter().any(|column| column.name == *name)
    {
      return Err(RuntimeError::PredictUnknownVariable {
        variables: vec![name.clone()],
      });
    }
    let mut selected_columns = predictors.clone();
    let exposure_index = exposure_variable.map(|name| {
      let index = selected_columns.len();
      selected_columns.push(name.clone());
      index
    });
    let outcome_index = if current_residual {
      let index = selected_columns.len();
      selected_columns.push(problem.outcome.clone());
      Some(index)
    } else {
      None
    };
    let cutoff_index = command.count_cutoff_variable.as_ref().map(|name| {
      let index = selected_columns.len();
      selected_columns.push(name.clone());
      index
    });
    for name in &selected_columns {
      if dataset
        .columns
        .iter()
        .any(|c| c.name == *name && !is_numeric_data_type(&c.data_type))
      {
        let role = if current_residual && name == &problem.outcome {
          "current outcome"
        } else {
          "predictor"
        };
        return Err(family.error(format!("prediction requires numeric {role}: {name}")));
      }
    }
    let offset = usize::from(problem.include_intercept);
    let mut coefficients: Vec<_> = estimates[offset..].iter().map(|c| c.value).collect();
    if offset_variable.is_some() {
      coefficients.push(1.0);
    }
    let prediction = LinearPrediction {
      target_variable: &command.target_variable,
      predictor_names: &predictors,
      predictor_coefficients: &coefficients,
      exposure_variable: exposure_variable.map(String::as_str),
      intercept: problem.include_intercept.then(|| estimates[0].value),
      outcome_variable: &problem.outcome,
      residuals: false,
    };
    let probability_request = match command.kind {
      PredictKind::CountPmf(count) => Some((true, Some(count), false, command.interval)),
      PredictKind::CountPmfStandardError(count) => Some((true, Some(count), true, false)),
      PredictKind::CountCdf(count) => Some((false, Some(count), false, command.interval)),
      PredictKind::CountCdfStandardError(count) => Some((false, Some(count), true, false)),
      PredictKind::CountPmfVariable => Some((true, None, false, command.interval)),
      PredictKind::CountPmfVariableStandardError => Some((true, None, true, false)),
      PredictKind::CountCdfVariable => Some((false, None, false, command.interval)),
      PredictKind::CountCdfVariableStandardError => Some((false, None, true, false)),
      _ => None,
    };
    if let Some((is_pmf, fixed_cutoff, standard_error, interval)) = probability_request {
      // Validate direct API commands even on empty data, before publication.
      if let Some(count) = fixed_cutoff {
        tabdat_stats::count_point_probabilities(law, 0.0, count)
          .map_err(|e| family.error(e.to_string()))?;
      }
      let mut expanded_cutoff_work = 0usize;
      let columns = if selected_columns.is_empty() {
        "1".to_owned()
      } else {
        selected_columns
          .iter()
          .map(|n| quote_identifier(n))
          .collect::<Vec<_>>()
          .join(", ")
      };
      let mut values = Vec::new();
      self
        .backend
        .as_ref()
        .ok_or(RuntimeError::PredictFailed)?
        .visit_rows(
          &format!("SELECT {columns} FROM {ACTIVE_TABLE}"),
          |row| {
            // Reject malformed cutoffs even when missing model inputs would otherwise mask them.
            let count = match (fixed_cutoff, cutoff_index) {
              (Some(count), None) => count,
              (None, Some(index)) => {
                let cell = row
                  .cell(index)
                  .map_err(|_| family.error("could not read count cutoff"))?;
                match cell {
                  CellValue::Null => {
                    values.push((None, None, None));
                    return Ok(());
                  }
                  CellValue::Float(value) if !value.is_finite() => {
                    values.push((None, None, None));
                    return Ok(());
                  }
                  _ => exact_count(cell, tabdat_stats::MAX_COUNT_POINT_CUTOFF as i128)
                    .ok_or_else(|| {
                      family.error(format!(
                        "count cutoff variable must contain exact integer values from 0 to {} or missing",
                        tabdat_stats::MAX_COUNT_POINT_CUTOFF
                      ))
                    })? as usize,
                }
              }
              _ => {
                return Err(family.error("invalid count probability cutoff request"));
              }
            };
            let mut xb = prediction.intercept.unwrap_or(0.0);
            let mut design = Vec::with_capacity(estimates.len());
            if problem.include_intercept {
              design.push(1.0);
            }
            for (j, coefficient) in coefficients.iter().enumerate() {
              let Some(x) = cell_to_f64(
                row
                  .cell(j)
                  .map_err(|_| family.error("could not read predictor"))?,
              )
              .filter(|v| v.is_finite()) else {
                values.push((None, None, None));
                return Ok(());
              };
              xb += coefficient * x;
              if j < problem.predictor_names.len() {
                design.push(x);
              }
            }
            if let Some(index) = exposure_index {
              let exposure = cell_to_f64(
                row
                  .cell(index)
                  .map_err(|_| family.error("could not read exposure"))?,
              )
              .filter(|value| value.is_finite() && *value > 0.0);
              let Some(exposure) = exposure else {
                values.push((None, None, None));
                return Ok(());
              };
              xb += exposure.ln();
            }
            let mean = xb.exp();
            if !xb.is_finite() || !mean.is_finite() {
              values.push((None, None, None));
              return Ok(());
            }
            let expansion = count.saturating_sub(tabdat_stats::MAX_COUNT_PROBABILITY_TAIL - 1);
            if mean > 0.0 && expansion > 0 {
              let work_multiplier = if interval {
                if is_pmf {
                  3
                } else if matches!(law, tabdat_stats::CountProbabilityLaw::Poisson) {
                  4
                } else {
                  7
                }
              } else if !standard_error {
                1
              } else if is_pmf || matches!(law, tabdat_stats::CountProbabilityLaw::Poisson) {
                2
              } else {
                4
              };
              let expansion = expansion
                .checked_mul(work_multiplier)
                .ok_or_else(|| family.error("expanded cutoff work overflowed"))?;
              expanded_cutoff_work = expanded_cutoff_work
                .checked_add(expansion)
                .ok_or_else(|| family.error("expanded cutoff work overflowed"))?;
              if expanded_cutoff_work > MAX_COUNT_POINT_EXPANSION_WORK {
                return Err(family.error(format!(
                  "expanded cutoff work exceeds {MAX_COUNT_POINT_EXPANSION_WORK} terms; reduce the cutoff or current row count"
                )));
              }
            }
            let row_values = if interval {
              let interval_result = if is_pmf {
                tabdat_stats::count_point_pmf_interval(
                  law,
                  mean,
                  count,
                  &design,
                  covariance,
                  interval_level,
                )
              } else {
                tabdat_stats::count_point_cdf_interval(
                  law,
                  mean,
                  count,
                  &design,
                  covariance,
                  interval_level,
                )
              }
              .map_err(|e| family.error(e.to_string()))?;
              (
                Some(interval_result.estimate),
                Some(interval_result.lower),
                Some(interval_result.upper),
              )
            } else {
              let value = if standard_error {
              let standard_error = if is_pmf {
                tabdat_stats::count_point_pmf_standard_error(law, mean, count, &design, covariance)
              } else {
                tabdat_stats::count_point_cdf_standard_error(law, mean, count, &design, covariance)
              };
              standard_error.map_err(|e| family.error(e.to_string()))?
            } else {
              let (pmf, cdf) = tabdat_stats::count_point_probabilities(law, mean, count)
                .map_err(|e| family.error(e.to_string()))?;
              if is_pmf { pmf } else { cdf }
              };
              (Some(value), None, None)
            };
            values.push(row_values);
            Ok(())
          },
          |message| family.error(message),
        )?;
      let backend = self.backend.as_mut().ok_or(RuntimeError::PredictFailed)?;
      let added = if interval {
        let estimates: Vec<_> = values.iter().map(|row| row.0).collect();
        let lower: Vec<_> = values.iter().map(|row| row.1).collect();
        let upper: Vec<_> = values.iter().map(|row| row.2).collect();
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
        let estimates: Vec<_> = values.iter().map(|row| row.0).collect();
        backend.add_numeric_prediction_column(&dataset, &command.target_variable, &estimates)
      }
      .map_err(|_| RuntimeError::PredictFailed)?;
      let next = self.sync_active_dataset(added)?;
      return Ok(ExecutionResult::Prediction(PredictionResult {
        dataset: next,
      }));
    }
    if current_residual {
      let outcome_index = outcome_index
        .ok_or_else(|| family.error("current outcome is required for count residual prediction"))?;
      let columns = selected_columns
        .iter()
        .map(|name| quote_identifier(name))
        .collect::<Vec<_>>()
        .join(", ");
      let mut values = Vec::new();
      self
        .backend
        .as_ref()
        .ok_or(RuntimeError::PredictFailed)?
        .visit_rows(
          &format!("SELECT {columns} FROM {ACTIVE_TABLE}"),
          |row| {
            let outcome = row
              .cell(outcome_index)
              .map_err(|_| family.error("could not read current outcome"))?;
            if matches!(outcome, CellValue::Null)
              || matches!(outcome, CellValue::Float(value) if !value.is_finite())
            {
              values.push(None);
              return Ok(());
            }
            let Some(outcome) = exact_count(outcome, family.maximum()) else {
              return Err(family.current_outcome_error());
            };

            let mut xb = prediction.intercept.unwrap_or(0.0);
            for (index, coefficient) in coefficients.iter().enumerate() {
              let Some(value) = cell_to_f64(
                row
                  .cell(index)
                  .map_err(|_| family.error("could not read predictor"))?,
              )
              .filter(|value| value.is_finite()) else {
                values.push(None);
                return Ok(());
              };
              xb += coefficient * value;
            }
            if let Some(index) = exposure_index {
              let exposure = cell_to_f64(
                row
                  .cell(index)
                  .map_err(|_| family.error("could not read exposure"))?,
              )
              .filter(|value| value.is_finite() && *value > 0.0);
              let Some(exposure) = exposure else {
                values.push(None);
                return Ok(());
              };
              xb += exposure.ln();
            }
            let mean = xb.exp();
            if !xb.is_finite() || !mean.is_finite() {
              values.push(None);
              return Ok(());
            }
            let residual = match command.kind {
              PredictKind::Residuals => Some(outcome - mean),
              PredictKind::PearsonResiduals => tabdat_stats::count_diagnostic_residual(
                law,
                outcome as i128,
                mean,
                tabdat_stats::CountResidualKind::Pearson,
              )
              .map_err(|error| family.error(error.to_string()))?,
              PredictKind::DevianceResiduals => tabdat_stats::count_diagnostic_residual(
                law,
                outcome as i128,
                mean,
                tabdat_stats::CountResidualKind::Deviance,
              )
              .map_err(|error| family.error(error.to_string()))?,
              _ => unreachable!("residual mode checked before execution"),
            };
            values.push(residual.filter(|value| value.is_finite()));
            Ok(())
          },
          |message| family.error(message),
        )?;
      let added = self
        .backend
        .as_mut()
        .ok_or(RuntimeError::PredictFailed)?
        .add_numeric_prediction_column(&dataset, &command.target_variable, &values)
        .map_err(|_| RuntimeError::PredictFailed)?;
      let next = self.sync_active_dataset(added)?;
      return Ok(ExecutionResult::Prediction(PredictionResult {
        dataset: next,
      }));
    }
    if command.kind == PredictKind::MeanCount && command.interval {
      let columns = if selected_columns.is_empty() {
        "1".to_owned()
      } else {
        selected_columns
          .iter()
          .map(|name| quote_identifier(name))
          .collect::<Vec<_>>()
          .join(", ")
      };
      let mut predictive_work = 0usize;
      let mut values = Vec::new();
      self
        .backend
        .as_ref()
        .ok_or(RuntimeError::PredictFailed)?
        .visit_rows(
          &format!("SELECT {columns} FROM {ACTIVE_TABLE}"),
          |row| {
            let mut xb = prediction.intercept.unwrap_or(0.0);
            for (index, coefficient) in coefficients.iter().enumerate() {
              let Some(value) = cell_to_f64(
                row
                  .cell(index)
                  .map_err(|_| family.error("could not read predictor"))?,
              )
              .filter(|value| value.is_finite()) else {
                values.push((None, None, None));
                return Ok(());
              };
              xb += coefficient * value;
            }
            if let Some(index) = exposure_index {
              let exposure = cell_to_f64(
                row
                  .cell(index)
                  .map_err(|_| family.error("could not read exposure"))?,
              )
              .filter(|value| value.is_finite() && *value > 0.0);
              let Some(exposure) = exposure else {
                values.push((None, None, None));
                return Ok(());
              };
              xb += exposure.ln();
            }
            let mean = xb.exp();
            if !xb.is_finite() || !mean.is_finite() {
              values.push((None, None, None));
              return Ok(());
            }
            let interval = tabdat_stats::count_point_predictive_interval(law, mean, interval_level)
              .map_err(|error| family.error(error.to_string()))?;
            predictive_work = predictive_work
              .checked_add(interval.work_terms)
              .ok_or_else(|| family.error("predictive count interval work overflowed"))?;
            if predictive_work > MAX_COUNT_POINT_EXPANSION_WORK {
              return Err(family.error(format!(
                "predictive count interval work exceeds {MAX_COUNT_POINT_EXPANSION_WORK} CDF-prefix terms; reduce the current row count or fitted means"
              )));
            }
            values.push((
              Some(mean),
              Some(interval.lower as f64),
              Some(interval.upper as f64),
            ));
            Ok(())
          },
          |message| family.error(message),
        )?;
      let estimates: Vec<_> = values.iter().map(|row| row.0).collect();
      let lower: Vec<_> = values.iter().map(|row| row.1).collect();
      let upper: Vec<_> = values.iter().map(|row| row.2).collect();
      let added = self
        .backend
        .as_mut()
        .ok_or(RuntimeError::PredictFailed)?
        .add_numeric_prediction_interval_columns(
          &dataset,
          [
            command.target_variable.as_str(),
            lower_target.as_str(),
            upper_target.as_str(),
          ],
          [&estimates, &lower, &upper],
        )
        .map_err(|_| RuntimeError::PredictFailed)?;
      let next = self.sync_active_dataset(added)?;
      return Ok(ExecutionResult::Prediction(PredictionResult {
        dataset: next,
      }));
    }
    let added = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::PredictFailed)?
      .add_count_prediction_column(
        &dataset,
        &prediction,
        command.kind == PredictKind::MeanCount,
      )
      .map_err(|_| RuntimeError::PredictFailed)?;
    let next = self.sync_active_dataset(added)?;
    Ok(ExecutionResult::Prediction(PredictionResult {
      dataset: next,
    }))
  }
}
#[test]
fn exact_counts_reject_fractional_decimal_and_wide_integer_rounding_for_each_family() {
  for family in [
    CountFamily::Poisson,
    CountFamily::Nb2,
    CountFamily::Hurdle(ZeroInflatedLaw::Poisson),
    CountFamily::Hurdle(ZeroInflatedLaw::Nb2),
    CountFamily::ZeroInflated(ZeroInflatedLaw::Poisson),
    CountFamily::ZeroInflated(ZeroInflatedLaw::Nb2),
    CountFamily::ConditionalPoisson,
    CountFamily::GammaPoisson,
    CountFamily::NormalPoisson,
  ] {
    let maximum = family.maximum();
    assert_eq!(exact_count(&CellValue::Float(-0.0), maximum), Some(0.0));
    assert_eq!(exact_count(&CellValue::Float(0.5), maximum), None);
    assert_eq!(
      exact_count(&CellValue::SignedInteger(maximum + 1), maximum),
      None
    );
    assert_eq!(
      exact_count(&CellValue::UnsignedInteger(maximum as u128 + 1), maximum),
      None
    );
    assert_eq!(
      exact_count(
        &CellValue::Decimal {
          width: 38,
          scale: 20,
          value: 100_000_000_000_000_000_001
        },
        maximum
      ),
      None
    );
    assert_eq!(
      exact_count(
        &CellValue::Decimal {
          width: 38,
          scale: 20,
          value: 300_000_000_000_000_000_000
        },
        maximum
      ),
      Some(3.0)
    );
  }
}

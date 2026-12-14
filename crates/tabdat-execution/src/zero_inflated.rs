use crate::count::{CountFamily, MAX_COUNT_POINT_EXPANSION_WORK, exact_count};
use crate::*;
use tabdat_stats::{ZeroInflatedCovariance, ZeroInflatedLaw, ZeroInflatedResult};

impl Session {
  pub(crate) fn execute_zero_inflated(
    &mut self,
    law: ZeroInflatedLaw,
    outcome: &str,
    (count, inflate): (&[String], &[String]),
    intercept: bool,
    robust: bool,
    key: Option<&str>,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let family = CountFamily::ZeroInflated(law);
    let mode = match (robust, key) {
      (true, Some(_)) => return Err(family.error("cannot combine robust and cluster")),
      (true, None) => ZeroInflatedCovariance::Robust,
      (false, Some(name)) => ZeroInflatedCovariance::Cluster(name),
      (false, None) => ZeroInflatedCovariance::ModelBased,
    };
    let variables = [count, inflate].concat();
    let (problem, _) = self.count_problem(family, outcome, &variables, intercept, key, None)?;
    let result = tabdat_stats::fit_zero_inflated(&problem, count.len(), law, mode)
      .map_err(|e| family.error(e.to_string()))?;
    self.estimation = Some(EstimationState::ZeroInflatedFit(Box::new(result.clone())));
    Ok(ExecutionResult::ZeroInflated(Box::new(result)))
  }

  pub(crate) fn execute_zero_inflated_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::ZeroInflatedFit(fit)) = &self.estimation else {
      return Err(RuntimeError::PredictRequiresPriorRegression);
    };
    let family = CountFamily::ZeroInflated(fit.law);
    if command.interval
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
    {
      return Err(family.prediction_error());
    }
    let terms = match command.kind {
      PredictKind::Xb
      | PredictKind::MeanCount
      | PredictKind::Pr
      | PredictKind::Residuals
      | PredictKind::PearsonResiduals => 0,
      PredictKind::CountPmf(k) | PredictKind::CountCdf(k)
        if k <= tabdat_stats::MAX_COUNT_POINT_CUTOFF =>
      {
        k + 1
      }
      _ => return Err(family.prediction_error()),
    };
    let dataset = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?
      .clone();
    if let Some(existing) = dataset
      .columns
      .iter()
      .find(|c| c.name.eq_ignore_ascii_case(&command.target_variable))
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: existing.name.clone(),
      });
    }
    let residual = matches!(
      command.kind,
      PredictKind::Residuals | PredictKind::PearsonResiduals
    );
    let predictors = fit.predictors.iter().chain(&fit.inflate_predictors);
    let required = predictors.chain(residual.then_some(&fit.outcome));
    let mut projection = Vec::new();
    for name in required {
      let Some(column) = dataset.columns.iter().find(|c| c.name == *name) else {
        return Err(family.error(format!("missing current variable: {name}")));
      };
      if !is_numeric_data_type(&column.data_type) {
        return Err(family.error(format!("numeric variable required: {name}")));
      }
      projection.push(quote_identifier(name));
    }
    let query = format!("SELECT {} FROM {ACTIVE_TABLE}", projection.join(", "));
    let width = fit.predictors.len() + fit.inflate_predictors.len();
    let mut values = Vec::new();
    let mut work = 0usize;
    let mut inputs = Vec::with_capacity(width);
    // Compute every result before publishing one column. The retained sample
    // and cluster key play no role in prediction on the current rows.
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &query,
        |row| {
          inputs.clear();
          for i in 0..width {
            let cell = row
              .cell(i)
              .map_err(|_| family.error("could not read predictor"))?;
            let Some(value) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
              values.push(None);
              return Ok(());
            };
            inputs.push(value);
          }
          let y = if residual {
            let cell = row
              .cell(width)
              .map_err(|_| family.error("could not read outcome"))?;
            if cell_to_f64(cell).is_none_or(|y| !y.is_finite()) {
              values.push(None);
              return Ok(());
            }
            exact_count(cell, family.maximum()).ok_or_else(|| family.current_outcome_error())?
          } else {
            0.0
          };
          work = work.saturating_add(terms);
          if work > MAX_COUNT_POINT_EXPANSION_WORK {
            return Err(family.error("probability prediction exceeds 10000000 prefix terms"));
          }
          let (x, z) = inputs.split_at(fit.predictors.len());
          let p = tabdat_stats::zero_inflated_predict_row(fit, x, z)
            .map_err(|e| family.error(e.to_string()))?;
          let value = match command.kind {
            PredictKind::Xb => p.xb,
            PredictKind::MeanCount => p.mean,
            PredictKind::Pr => p.structural_zero_probability,
            PredictKind::Residuals => y - p.mean,
            PredictKind::PearsonResiduals => (y - p.mean) / p.variance.sqrt(),
            PredictKind::CountPmf(k) | PredictKind::CountCdf(k) => {
              let (pmf, cdf) = p
                .probabilities(k)
                .map_err(|e| family.error(e.to_string()))?;
              if matches!(command.kind, PredictKind::CountPmf(_)) {
                pmf
              } else {
                cdf
              }
            }
            _ => unreachable!("validated prediction"),
          };
          if !value.is_finite() {
            return Err(family.error("prediction overflowed"));
          }
          values.push(Some(value));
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
    Ok(ExecutionResult::Prediction(PredictionResult {
      dataset: next,
    }))
  }
}

pub(crate) fn goodness_of_fit(fit: &ZeroInflatedResult) -> ExecutionResult {
  let mut rows = Vec::new();
  let mut add = |name: &str, value: Option<f64>| {
    rows.push(vec![
      CellValue::Text(name.into()),
      value.map_or(CellValue::Null, CellValue::Float),
    ]);
  };
  add("log_likelihood", Some(fit.log_likelihood));
  add("log_likelihood_null", fit.log_likelihood_null);
  add("pseudo_r_squared", fit.pseudo_r_squared);
  add("pearson_chi2", Some(fit.pearson_chi2));
  add("aic", Some(fit.aic));
  add("bic", Some(fit.bic));
  if fit.law == ZeroInflatedLaw::Nb2 {
    add("lnalpha", fit.coefficients.last().map(|c| c.value));
  }
  add("observation_count", Some(fit.observation_count as f64));
  add("observed_zeros", Some(fit.observed_zeros as f64));
  add("expected_zeros", Some(fit.expected_zeros));
  ExecutionResult::Table(TableResult {
    headers: vec!["Metric".into(), "Value".into()],
    rows,
  })
}

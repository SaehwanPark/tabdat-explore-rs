use crate::*;
use tabdat_stats::{EstimationSample, fit_iterated_sur, fit_sur};

fn failed(error: impl ToString) -> RuntimeError {
  RuntimeError::SuregFailed(error.to_string())
}

fn reg3_error(error: RuntimeError) -> RuntimeError {
  match error {
    RuntimeError::SuregFailed(reason) => RuntimeError::Reg3Failed(reason),
    other => other,
  }
}

fn projection(data: &DatasetInfo, names: &[&str]) -> Result<String, RuntimeError> {
  let mut sql = Vec::with_capacity(names.len());
  for &name in names {
    let col = data
      .columns
      .iter()
      .find(|col| col.name == name)
      .ok_or_else(|| failed(format!("unknown column {name:?}")))?;
    if !is_numeric_data_type(&col.data_type) {
      return Err(failed(format!("column {name:?} must be numeric")));
    }
    sql.push(quote_identifier(name));
  }
  Ok(sql.join(", "))
}

fn values(row: &DataRow, p: usize) -> Result<Option<Vec<f64>>, RuntimeError> {
  let mut output = Vec::with_capacity(p);
  for i in 0..p {
    let cell = row
      .cell(i)
      .map_err(|_| failed("could not read numeric cell"))?;
    let Some(x) = cell_to_f64(cell).filter(|x| x.is_finite()) else {
      return Ok(None);
    };
    output.push(x);
  }
  Ok(Some(output))
}

impl Session {
  pub(crate) fn sur_sample(
    &self,
    command: &SuregCommand,
  ) -> Result<(Vec<Vec<f64>>, EstimationSample), RuntimeError> {
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "sureg" })?;
    let n = usize::try_from(data.row_count).map_err(|_| failed("too many observations"))?;
    command.validate(n).map_err(failed)?;
    let names = command
      .equations
      .iter()
      .flat_map(|eq| std::iter::once(&eq.outcome).chain(&eq.predictors))
      .map(String::as_str)
      .collect::<Vec<_>>();
    self.system_sample(data, &names, n)
  }

  fn system_sample(
    &self,
    data: &DatasetInfo,
    names: &[&str],
    n: usize,
  ) -> Result<(Vec<Vec<f64>>, EstimationSample), RuntimeError> {
    let p = names.len();
    let select = projection(data, names)?;
    let mut rows = Vec::new();
    let mut retained = Vec::new();
    let mut total = 0;
    self
      .backend
      .as_ref()
      .ok_or_else(|| failed("data backend unavailable"))?
      .visit_rows(
        &format!("SELECT {select} FROM {ACTIVE_TABLE}"),
        |row| {
          if total >= n {
            return Err(failed("active row count changed"));
          }
          if let Some(v) = values(row, p)? {
            rows.push(v);
            retained.push(total);
          }
          total += 1;
          Ok(())
        },
        failed,
      )?;
    if n != total {
      return Err(failed("active row count changed"));
    }
    let sample = EstimationSample::new(retained, n, n - rows.len(), None, None).map_err(failed)?;
    Ok((rows, sample))
  }

  pub(crate) fn execute_reg3(
    &mut self,
    command: Reg3Spec,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "reg3" })?;
    let n = usize::try_from(data.row_count)
      .map_err(|_| RuntimeError::Reg3Failed("too many observations".into()))?;
    let design = command
      .design(n)
      .map_err(|e| RuntimeError::Reg3Failed(e.to_string()))?;
    let names = design
      .columns
      .iter()
      .map(String::as_str)
      .collect::<Vec<_>>();
    let (rows, sample) = self.system_sample(data, &names, n).map_err(reg3_error)?;
    let fit = tabdat_stats::fit_reg3(&command, &rows)
      .map_err(|e| RuntimeError::Reg3Failed(e.to_string()))?;
    let result = Box::new(Reg3Result { fit, sample });
    self.estimation = Some(EstimationState::Reg3(result.clone()));
    Ok(ExecutionResult::Reg3(result))
  }

  pub(crate) fn execute_sureg(
    &mut self,
    command: SuregCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let (rows, sample) = self.sur_sample(&command)?;
    let solve = if command.isure {
      fit_iterated_sur
    } else {
      fit_sur
    };
    let fit = solve(&command.equations, &rows).map_err(failed)?;
    let result = Box::new(SuregResult {
      fit,
      sample,
      corr: command.corr,
    });
    self.estimation = Some(EstimationState::Sureg(result.clone()));
    Ok(ExecutionResult::Sureg(result))
  }

  pub(crate) fn execute_sur_prediction(
    &mut self,
    c: &PredictCommand,
    selected: Option<&str>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let reg3 = matches!(self.estimation, Some(EstimationState::Reg3(_)));
    let result = self.system_prediction(c, selected);
    if reg3 {
      result.map_err(reg3_error)
    } else if matches!(self.estimation, Some(EstimationState::JointQuantileFit(_))) {
      result.map_err(|error| match error {
        RuntimeError::SuregFailed(reason) => RuntimeError::SqregFailed(reason),
        other => other,
      })
    } else {
      result
    }
  }

  fn system_prediction(
    &mut self,
    c: &PredictCommand,
    selected: Option<&str>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let fit = match &self.estimation {
      Some(EstimationState::Sureg(result)) => Some(&result.fit.model),
      Some(EstimationState::Reg3(result)) => Some(&result.fit.model),
      Some(EstimationState::JointQuantileFit(_)) => None,
      _ => {
        return Err(failed(
          "equation() requires a retained sureg, reg3 or sqreg fit",
        ));
      }
    };
    let residual = c.kind == PredictKind::Residuals;
    let se = c.kind == PredictKind::LinearIndexStandardError;
    if (c.kind != PredictKind::Xb && (!residual && !se || c.interval))
      || c.std
      || c.saving.is_some()
      || c.count_cutoff_variable.is_some()
    {
      return Err(failed(
        "use xb, stdp, xb se, xb interval or residuals after sureg, reg3 or sqreg",
      ));
    }
    let level = c
      .level
      .parse::<f64>()
      .map_err(|_| failed("invalid confidence level"))?;
    if !c.interval && level != 95. {
      return Err(failed("level requires interval"));
    }
    let data = self
      .active_dataset
      .clone()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    statistics::prediction_targets(&data, c)?;
    let level = c.interval.then_some(level);
    let (predictors, outcome, intercept, score) = if let Some(fit) = fit {
      let index = if let Some(name) = selected {
        fit
          .equations
          .iter()
          .position(|eq| eq.outcome == name)
          .ok_or_else(|| failed(format!("unknown equation {name:?}")))?
      } else {
        0
      };
      let eq = &fit.equations[index];
      (
        &eq.predictors,
        &eq.outcome,
        true,
        fit.prediction(index, level).map_err(failed)?,
      )
    } else {
      let Some(EstimationState::JointQuantileFit(fit)) = &self.estimation else {
        return Err(failed("no joint quantile fit"));
      };
      let eq = selected.ok_or_else(|| failed("sqreg prediction requires equation(name)"))?;
      let b = &fit.report.bootstrap;
      (
        &b.predictors,
        &b.outcome,
        b.include_intercept,
        fit.index_inference(eq, level).map_err(failed)?,
      )
    };
    let p = predictors.len() as u64 + u64::from(intercept);
    if data.row_count.saturating_mul(p * p) > 100_000_000 {
      return Err(failed(
        "current rows times squared equation width exceeds 100000000",
      ));
    }
    let mut names = predictors.iter().map(String::as_str).collect::<Vec<_>>();
    if residual {
      names.push(outcome);
    }
    let select = projection(&data, &names)?;
    let mut output = Vec::new();
    self
      .backend
      .as_ref()
      .ok_or(RuntimeError::PredictFailed)?
      .visit_rows(
        &format!("SELECT {select} FROM {ACTIVE_TABLE}"),
        |row| {
          let Some(mut x) = values(row, names.len())? else {
            output.push((None, None, None));
            return Ok(());
          };
          let y = if residual { x.pop() } else { None };
          if intercept {
            x.insert(0, 1.);
          }
          let pred = score.predict(&x).map_err(failed)?;
          let value = if let Some(y) = y {
            y - pred.estimate
          } else if se {
            pred.standard_error
          } else {
            pred.estimate
          };
          if !value.is_finite() {
            return Err(failed("nonfinite fitted value or residual"));
          }
          let (lo, hi) = pred.interval.unzip();
          output.push((Some(value), lo, hi));
          Ok(())
        },
        failed,
      )?;
    self.publish_prediction_columns(c, data, output)
  }
}

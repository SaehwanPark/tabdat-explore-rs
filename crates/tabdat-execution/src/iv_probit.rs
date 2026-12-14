use crate::control_function::SingleEndogenousRows;
use crate::*;
use tabdat_stats::{BinaryModel, IvProbitCovariance, IvProbitResult, response_mean_prediction};

fn failed(reason: impl ToString) -> RuntimeError {
  RuntimeError::IvProbitFailed(reason.to_string())
}

impl Session {
  pub(crate) fn execute_iv_probit(
    &mut self,
    command: &IvProbitCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    if command.instruments.len() != 1 {
      return Err(failed("expected exactly one excluded instrument"));
    }
    let covariance = match (command.robust, command.cluster_variable.as_deref()) {
      (true, Some(_)) => return Err(failed("cannot combine robust and cluster")),
      (false, Some(group)) => IvProbitCovariance::Cluster(group),
      (true, None) => IvProbitCovariance::Robust,
      (false, None) => IvProbitCovariance::Observed,
    };
    let problem = self.single_endogenous_problem(command, SingleEndogenousRows::Binary)?;
    let fit = Box::new(tabdat_stats::fit_iv_probit(&problem, covariance).map_err(failed)?);
    self.estimation = Some(EstimationState::IvProbitFit(fit.clone()));
    Ok(ExecutionResult::IvProbit(fit))
  }

  pub(crate) fn execute_iv_probit_prediction(
    &mut self,
    command: &PredictCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::IvProbitFit(fit)) = &self.estimation else {
      return Err(failed("this prediction requires a prior ivprobit fit"));
    };
    use PredictKind::*;
    if !matches!(
      command.kind,
      Xb | Pr | PrStandardError | IvConditionalPr | IvConditionalPrStandardError | IvFirstStage
    ) || (command.interval && !matches!(command.kind, Pr | IvConditionalPr))
      || command.std
      || command.saving.is_some()
      || command.count_cutoff_variable.is_some()
    {
      return Err(failed(
        "predict supports xb, firststage, pr or prcond with optional probability se or interval",
      ));
    }
    let dataset = self
      .active_dataset
      .clone()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    if let Some(existing) = dataset
      .columns
      .iter()
      .find(|c| c.name.eq_ignore_ascii_case(&command.target_variable))
    {
      return Err(RuntimeError::PredictTargetExists {
        variable: existing.name.clone(),
      });
    }
    let level = if command.interval {
      Some(
        command
          .level
          .parse::<f64>()
          .map_err(|_| failed("invalid confidence level"))?,
      )
    } else {
      None
    };
    let first = command.kind == IvFirstStage;
    let conditional = matches!(command.kind, IvConditionalPr | IvConditionalPrStandardError);
    // Each estimand needs a different set of current-row variables.
    let names = fit
      .exogenous
      .iter()
      .chain((!first).then_some(&fit.endogenous))
      .chain((first || conditional).then_some(&fit.instrument))
      .collect::<Vec<_>>();
    let coefficients = if first {
      &fit.first_stage_coefficients
    } else if conditional {
      &fit.conditional_coefficients
    } else {
      &fit.coefficients
    };
    if coefficients.len() != names.len() + usize::from(fit.include_intercept) {
      return Err(failed("inconsistent prediction design"));
    }
    let structural = fit.structural_covariance();
    let covariance = if conditional {
      &fit.conditional_covariance
    } else {
      &structural
    };
    let mut output = Vec::new();
    let mut design = Vec::with_capacity(coefficients.len());
    self.visit_single_endogenous_rows(
      SingleEndogenousRows::BinaryPrediction,
      &names,
      None,
      |row, _| {
        let Some(row) = row else {
          output.push((None, None, None));
          return Ok(());
        };
        design.clear();
        design.extend(fit.include_intercept.then_some(1.));
        design.extend_from_slice(row);
        if first || command.kind == Xb {
          let value: f64 = coefficients
            .iter()
            .zip(&design)
            .map(|(b, x)| b.value * x)
            .sum();
          if !value.is_finite() {
            return Err(failed("nonfinite current-row index"));
          }
          output.push((Some(value), None, None));
        } else {
          let p = response_mean_prediction(
            BinaryModel::Probit,
            coefficients,
            covariance,
            &design,
            level,
          )
          .map_err(failed)?;
          let point = if matches!(command.kind, PrStandardError | IvConditionalPrStandardError) {
            p.standard_error
          } else {
            p.estimate
          };
          output.push((Some(point), p.lower, p.upper));
        }
        Ok(())
      },
    )?;
    self.publish_probability_prediction(command, dataset, output)
  }
}

/// Both tests use the selected joint covariance, without a second fit.
pub(crate) fn diagnostics(fit: &IvProbitResult, first: bool) -> ExecutionResult {
  use CellValue::{Float, SignedInteger, Text};
  let (label, test, coefficient) = if first {
    (
      "excluded_instrument",
      &fit.excluded_instrument_test,
      fit.first_stage_coefficients.last().unwrap(),
    )
  } else {
    ("exogeneity", &fit.exogeneity_test, &fit.atanh_rho)
  };
  let fields = [
    ("parameter", Text(test.parameter.clone())),
    ("estimate", Float(coefficient.value)),
    ("std_error", Float(coefficient.standard_error)),
    ("chi2", Float(test.statistic)),
    ("df", SignedInteger(test.degrees_of_freedom as i128)),
    ("p_value", Float(test.p_value)),
    (
      "observation_count",
      SignedInteger(fit.observation_count as i128),
    ),
  ];
  let mut rows = fields
    .into_iter()
    .map(|(metric, value)| vec![Text(label.into()), Text(metric.into()), value])
    .collect::<Vec<_>>();
  if first {
    rows.push(vec![
      Text(label.into()),
      Text("sigma".into()),
      Float(fit.sigma),
    ]);
    rows.push(vec![
      Text(label.into()),
      Text("r_squared".into()),
      fit.first_stage_r_squared.map_or(CellValue::Null, Float),
    ]);
  } else {
    rows.push(vec![Text(label.into()), Text("rho".into()), Float(fit.rho)]);
  }
  ExecutionResult::Table(TableResult {
    headers: vec!["Test".into(), "Metric".into(), "Value".into()],
    rows,
  })
}

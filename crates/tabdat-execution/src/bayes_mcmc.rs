use crate::*;
use tabdat_stats::{
  BayesMcmcOptions, BayesMcmcResult, BayesPrior, fit_bayes_gaussian, fit_bayes_logit,
};

fn failed(message: impl ToString) -> RuntimeError {
  RuntimeError::BayesMcmcFailed {
    message: message.to_string(),
  }
}

fn prior(spec: &str) -> Result<BayesPrior, RuntimeError> {
  let syntax = || failed("prior expects normal(mean,sd) or uniform(lower,upper)");
  let (family, body) = spec.trim().split_once('(').ok_or_else(syntax)?;
  let (a, b) = body
    .strip_suffix(')')
    .and_then(|v| v.split_once(','))
    .ok_or_else(syntax)?;
  let a = a.trim().parse::<f64>().map_err(|_| syntax())?;
  let b = b.trim().parse::<f64>().map_err(|_| syntax())?;
  match family.trim().to_ascii_lowercase().as_str() {
    "normal" => Ok(BayesPrior::Normal { mean: a, sd: b }),
    "uniform" => Ok(BayesPrior::Uniform { lower: a, upper: b }),
    _ => Err(syntax()),
  }
}

fn options(c: &BayesPrefixCommand) -> Result<BayesMcmcOptions, RuntimeError> {
  let mut opts = BayesMcmcOptions::default();
  for (value, dest) in [
    (c.draws, &mut opts.draws),
    (c.burnin, &mut opts.burnin),
    (c.chains, &mut opts.chains),
    (c.thin, &mut opts.thin),
  ] {
    if let Some(v) = value {
      *dest = usize::try_from(v).map_err(|_| failed("invalid sampler count"))?;
    }
  }
  if let Some(seed) = c.seed {
    opts.seed = u64::try_from(seed).map_err(|_| failed("seed must be nonnegative"))?;
  }
  for (name, spec) in &c.priors {
    opts.priors.push((name.clone(), prior(spec)?));
  }
  Ok(opts)
}

impl Session {
  pub(crate) fn execute_bayes_mcmc(
    &mut self,
    c: &BayesPrefixCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    if let Command::Sureg { command } = c.command.as_ref() {
      if command.corr
        || command.isure
        || command.equations.len() != 2
        || command.equations.iter().any(|eq| eq.predictors.len() != 1)
      {
        return Err(failed(
          "bayes: sureg expects (y1 x1) (y2 x2) without corr or isure",
        ));
      }
      if self
        .active_dataset
        .as_ref()
        .is_some_and(|d| d.row_count > 10_000)
      {
        return Err(failed("bayes: sureg requires at most 10000 input rows"));
      }
      let opts = options(c)?;
      let (rows, sample) = self.sur_sample(command).map_err(failed)?;
      let fit =
        tabdat_stats::fit_bayes_sur(&command.equations, &rows, sample, &opts).map_err(failed)?;
      return Ok(self.retain_mcmc(fit));
    }
    let (name, outcome, predictors, intercept, binary) = match c.command.as_ref() {
      Command::Regress { command }
        if command.estimator == RegressEstimator::Ols
          && command.weight_variable.is_none()
          && !command.robust
          && command.cluster_variable.is_none() =>
      {
        (
          "bayes: regress",
          &command.outcome,
          &command.predictors,
          command.include_intercept,
          false,
        )
      }
      Command::Logit { command } if !command.robust && command.cluster_variable.is_none() => (
        "bayes: logit",
        &command.outcome,
        &command.predictors,
        command.include_intercept,
        true,
      ),
      _ => {
        return Err(failed(
          "requires unweighted regress or logit without robust or cluster",
        ));
      }
    };
    let opts = options(c)?;
    let problem =
      self.numeric_linear_sample(name, outcome, predictors, intercept, binary, failed)?;
    let fit = if binary {
      fit_bayes_logit(&problem, &opts)
    } else {
      fit_bayes_gaussian(&problem, &opts)
    }
    .map_err(failed)?;
    Ok(self.retain_mcmc(fit))
  }

  fn retain_mcmc(&mut self, fit: BayesMcmcResult) -> ExecutionResult {
    self.estimation = Some(EstimationState::BayesMcmcFit(Box::new(fit.clone())));
    ExecutionResult::BayesMcmc(Box::new(fit))
  }

  pub(crate) fn execute_estat_bayes(&self) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::BayesMcmcFit(fit)) = &self.estimation else {
      return Err(failed("estat bayes requires a prior successful MCMC fit"));
    };
    let mut rows = Vec::new();
    for (estimate, d) in fit.estimates.iter().zip(&fit.diagnostics) {
      for (name, value) in [
        ("ess_bulk", d.ess_bulk),
        ("ess_tail", d.ess_tail),
        ("r_hat", d.r_hat),
        ("mcse_mean", d.mcse_mean),
        ("mcse_sd", d.mcse_sd),
      ] {
        rows.push(vec![
          CellValue::Text(estimate.name.clone()),
          CellValue::Text(name.into()),
          value.map_or(CellValue::Null, CellValue::Float),
        ]);
      }
    }
    // Non-Hamiltonian samplers do not have a divergence diagnostic.
    rows.push(vec![
      CellValue::Text("sampler".into()),
      CellValue::Text("divergence_count".into()),
      CellValue::Null,
    ]);
    Ok(ExecutionResult::Table(TableResult {
      headers: vec!["Variable".into(), "Metric".into(), "Value".into()],
      rows,
    }))
  }

  pub(crate) fn execute_bayes_mcmc_prediction(
    &mut self,
    c: &PredictCommand,
    selected: Option<&str>,
  ) -> Result<ExecutionResult, RuntimeError> {
    let data = self
      .active_dataset
      .as_ref()
      .ok_or(RuntimeError::NoActiveDataset { command: "predict" })?;
    let Some(EstimationState::BayesMcmcFit(fit)) = &self.estimation else {
      return Err(failed(
        "posterior_predictive requires a prior successful MCMC fit",
      ));
    };
    let equation = match (&fit.sur, selected) {
      (Some(design), Some(y)) => Some(
        design
          .equations
          .iter()
          .position(|eq| eq.outcome == y)
          .ok_or_else(|| failed(format!("unknown equation {y:?}")))?,
      ),
      (Some(_), None) => Some(0),
      (None, Some(_)) => return Err(failed("equation() requires sureg")),
      (None, None) => None,
    };
    let mean = equation.is_some() && c.kind == PredictKind::Xb;
    let probability = fit.command_name == "logit" && c.kind == PredictKind::Pr;
    if (!probability && !mean && c.kind != PredictKind::PosteriorPredictive)
      || ((probability || mean) && (c.std || c.saving.is_some()))
      || c.count_cutoff_variable.is_some()
      || c.saving.is_some() && (c.std || c.interval)
    {
      if equation.is_some() {
        return Err(failed(
          "after bayes: sureg use xb [interval] or posterior_predictive [std] [interval] or posterior_predictive saving(path)",
        ));
      }
      return Err(failed(
        "use posterior_predictive with std and/or interval or saving(path) alone, or pr [interval] after bayes: logit",
      ));
    }
    if data.row_count > 100_000 {
      return Err(failed(
        "posterior prediction requires at most 100000 current rows",
      ));
    }
    let targets = statistics::prediction_targets(data, c)?;
    let level = c
      .interval
      .then(|| {
        c.level
          .parse::<f64>()
          .ok()
          .filter(|v| {
            *v > 0. && *v < 100. && (100. - v) / 200. < 0.5 && 1. - (100. - v) / 200. < 1.
          })
          .ok_or_else(|| failed("invalid predictive interval level"))
      })
      .transpose()?;
    let db = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::BackendInitialization)?;
    let predictors = if let (Some(design), Some(i)) = (&fit.sur, equation) {
      &design.equations[i].predictors
    } else {
      &fit.predictors
    };
    let rows = current_rows(db, data, fit, predictors, c.saving.is_some())?;
    if let Some(path) = &c.saving {
      let sampled = rows
        .iter()
        .map(|(i, x)| {
          let draws = match equation {
            Some(j) => fit.sur_predictive_draws(*i, j, x[0]),
            None => fit.predictive_draws(*i, x),
          }
          .map_err(failed)?;
          Ok((*i, draws))
        })
        .collect::<Result<Vec<_>, RuntimeError>>()?;
      tabdat_io::publish_parquet(Path::new(path), |stage| {
        db.stage_posterior_draws(stage, fit.chains, fit.draws, &sampled)
          .map_err(|_| RuntimeError::SaveFailed { path: path.into() })
      })?;
      return Ok(ExecutionResult::PosteriorDrawsSaved {
        path: path.into(),
        complete_observations: rows.len(),
        chains: fit.chains,
        draws: fit.draws,
      });
    }
    let mut columns = vec![vec![None; data.row_count as usize]; targets.len()];
    for (row, x) in rows {
      let v = if let Some(j) = equation {
        fit.sur_summary(row, j, x[0], !mean, level)
      } else if probability {
        fit.probability_summary(&x, level)
      } else {
        fit.predictive_summary(row, &x, level)
      }
      .map_err(failed)?;
      columns[0][row] = Some(v.mean);
      if let Some((lower, upper)) = v.interval {
        columns[1][row] = Some(lower);
        columns[2][row] = Some(upper);
      }
      if c.std {
        columns[targets.len() - 1][row] = Some(v.std);
      }
    }
    let names = targets.iter().map(String::as_str).collect::<Vec<_>>();
    let slices = columns.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let added = db
      .add_numeric_prediction_columns(data, &names, &slices)
      .map_err(|_| RuntimeError::PredictFailed)?;
    let dataset = self.sync_active_dataset(added)?;
    Ok(ExecutionResult::Prediction(PredictionResult { dataset }))
  }
}

fn current_rows(
  db: &DuckDbBackend,
  data: &DatasetInfo,
  fit: &BayesMcmcResult,
  predictors: &[String],
  saving: bool,
) -> Result<Vec<(usize, Vec<f64>)>, RuntimeError> {
  let mut projection = Vec::new();
  for name in predictors {
    let Some(col) = data.columns.iter().find(|col| col.name == *name) else {
      return Err(RuntimeError::PredictUnknownVariable {
        variables: vec![name.clone()],
      });
    };
    if !is_numeric_data_type(&col.data_type) {
      return Err(failed(format!("numeric variable required: {name}")));
    }
    projection.push(quote_identifier(name));
  }
  let mut rows = Vec::new();
  let mut count = 0;
  let limit = if saving { 2_000_000 } else { 12_000_000 };
  db.visit_rows(
    &format!("SELECT {} FROM {ACTIVE_TABLE}", projection.join(", ")),
    |row| {
      let index = count;
      count += 1;
      let mut x = Vec::with_capacity(projection.len());
      for j in 0..projection.len() {
        let cell = row.cell(j).map_err(|_| RuntimeError::PredictFailed)?;
        let Some(v) = cell_to_f64(cell).filter(|v| v.is_finite()) else {
          return Ok(());
        };
        x.push(v);
      }
      let draws = (rows.len() + 1) as u64 * fit.chains as u64 * fit.draws as u64;
      if draws > limit || draws * x.len() as u64 > 100_000_000 {
        return Err(failed("posterior predictive work exceeds the limit"));
      }
      rows.push((index, x));
      Ok(())
    },
    failed,
  )?;
  if count as u64 != data.row_count {
    return Err(RuntimeError::PredictFailed);
  }
  Ok(rows)
}

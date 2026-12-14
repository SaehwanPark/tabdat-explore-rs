use crate::*;

impl Session {
  pub(crate) fn execute_normal_poisson_bootstrap(
    &self,
    command: &PoissonBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let p = command.predictors.len();
    if !(1..=14).contains(&p) {
      return Err(RuntimeError::BootstrapFailed(
        "normal Poisson RE requires 1 to 14 slopes".into(),
      ));
    }
    self
      .validate_xtpoisson_group_structure(&command.cluster_variable, p + 2, 176)
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let (problem, _) = self
      .count_problem(
        crate::count::CountFamily::NormalPoisson,
        &command.outcome,
        &command.predictors,
        true,
        Some(&command.cluster_variable),
        None,
      )
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let result = tabdat_stats::bootstrap_normal_poisson_clustered(
      &problem.with_intercept_name("_cons"),
      &command.cluster_variable,
      command.replications,
      command.seed,
    )
    .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    Ok(ExecutionResult::NormalPoissonBootstrap(Box::new(result)))
  }

  pub(crate) fn execute_gamma_poisson_bootstrap(
    &self,
    command: &PoissonBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let p = command.predictors.len();
    if !(1..=14).contains(&p) {
      return Err(RuntimeError::BootstrapFailed(
        "shared-gamma Poisson RE requires 1 to 14 slopes".into(),
      ));
    }
    self
      .validate_xtpoisson_group_structure(&command.cluster_variable, p + 2, 1)
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let (problem, _) = self
      .count_problem(
        crate::count::CountFamily::GammaPoisson,
        &command.outcome,
        &command.predictors,
        true,
        Some(&command.cluster_variable),
        None,
      )
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let result = tabdat_stats::bootstrap_gamma_poisson_clustered(
      &problem.with_intercept_name("_cons"),
      &command.cluster_variable,
      command.replications,
      command.seed,
    )
    .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    Ok(ExecutionResult::GammaPoissonBootstrap(Box::new(result)))
  }

  pub(crate) fn execute_conditional_poisson_bootstrap(
    &self,
    command: &PoissonBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let k = command.predictors.len();
    if !(1..=16).contains(&k) {
      return Err(RuntimeError::BootstrapFailed(
        "conditional Poisson FE requires 1 to 16 slopes".into(),
      ));
    }
    self
      .validate_xtpoisson_group_structure(&command.cluster_variable, k, 1)
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let (problem, _) = self
      .count_problem(
        crate::count::CountFamily::ConditionalPoisson,
        &command.outcome,
        &command.predictors,
        false,
        Some(&command.cluster_variable),
        None,
      )
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let result = tabdat_stats::bootstrap_conditional_poisson_clustered(
      &problem,
      &command.cluster_variable,
      command.replications,
      command.seed,
    )
    .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    Ok(ExecutionResult::ConditionalPoissonBootstrap(Box::new(
      result,
    )))
  }

  pub(crate) fn execute_poisson_bootstrap(
    &self,
    command: &PoissonBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let (problem, _) = self
      .count_problem(
        crate::count::CountFamily::Poisson,
        &command.outcome,
        &command.predictors,
        true,
        Some(&command.cluster_variable),
        None,
      )
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    let mut result =
      tabdat_stats::bootstrap_poisson_clustered(&problem, command.replications, command.seed)
        .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    result.cluster_variable = Some(command.cluster_variable.clone());
    Ok(ExecutionResult::ClusterPoissonBootstrap(Box::new(result)))
  }

  pub(crate) fn execute_quantile_bootstrap(
    &mut self,
    command: &QuantileBootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let r = &command.bootstrap.regression;
    let error = RuntimeError::BootstrapFailed;
    if r.estimator != RegressEstimator::Ols || r.weight_variable.is_some() || r.robust {
      return Err(error(
        "quantile bootstrap supports only unweighted pairs resampling".into(),
      ));
    }
    if let Some(table) = &command.draw_table {
      self.check_draw_table(table)?;
    }
    let quantiles = command
      .quantiles
      .iter()
      .map(|q| q.parse::<f64>())
      .collect::<Result<Vec<_>, _>>()
      .map_err(|_| error("invalid quantiles".into()))?;
    let clustered = r.cluster_variable.is_some();
    let problem = self
      .prepare_regression_problem(r, None, clustered)
      .map_err(|e| error(e.to_string()))?;
    if let Some(table) = &command.draw_table {
      let (mut report, draws) = tabdat_stats::bootstrap_quantiles_with_draws(
        &problem,
        &quantiles,
        command.bootstrap.replications,
        command.bootstrap.seed,
        command.contrast.as_deref(),
        clustered,
      )
      .map_err(|e| error(e.to_string()))?;
      report.cluster_variable = r.cluster_variable.clone();
      return self.publish_bootstrap_draws(table, BootstrapDrawsReport::Quantile(report), draws);
    }
    let result = match (clustered, command.contrast.as_deref()) {
      (false, Some(parameter)) => tabdat_stats::bootstrap_quantiles_with_contrast(
        &problem,
        &quantiles,
        command.bootstrap.replications,
        command.bootstrap.seed,
        parameter,
      ),
      (false, None) => tabdat_stats::bootstrap_quantiles(
        &problem,
        &quantiles,
        command.bootstrap.replications,
        command.bootstrap.seed,
      ),
      (true, Some(parameter)) => tabdat_stats::bootstrap_quantiles_clustered_with_contrast(
        &problem,
        &quantiles,
        command.bootstrap.replications,
        command.bootstrap.seed,
        parameter,
      ),
      (true, None) => tabdat_stats::bootstrap_quantiles_clustered(
        &problem,
        &quantiles,
        command.bootstrap.replications,
        command.bootstrap.seed,
      ),
    };
    result
      .map(|mut result| {
        result.cluster_variable = r.cluster_variable.clone();
        ExecutionResult::QuantileBootstrap(Box::new(result))
      })
      .map_err(|e| error(e.to_string()))
  }

  fn bootstrap_ols_problem(
    &self,
    command: &BootstrapCommand,
  ) -> Result<tabdat_stats::EstimationProblem, RuntimeError> {
    let r = &command.regression;
    if r.estimator != RegressEstimator::Ols || r.weight_variable.is_some() || r.robust {
      return Err(RuntimeError::BootstrapFailed(
        "only unweighted pairs OLS is supported; no robust or weighted bootstrap".into(),
      ));
    }
    self
      .prepare_regression_problem(r, None, r.cluster_variable.is_some())
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))
  }

  pub(crate) fn check_draw_table(&self, table_name: &str) -> Result<(), RuntimeError> {
    tabdat_language::validate_named_table_name(table_name)
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    if self.named_tables.contains_key(table_name) {
      return Err(RuntimeError::BootstrapFailed(format!(
        "table already exists: {table_name}"
      )));
    }
    Ok(())
  }

  pub(crate) fn execute_bootstrap_draws(
    &mut self,
    command: &BootstrapCommand,
    table_name: &str,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.check_draw_table(table_name)?;
    let problem = self.bootstrap_ols_problem(command)?;
    let reps = command.replications;
    let seed = command.seed;
    let (report, draws) = if command.regression.cluster_variable.is_some() {
      tabdat_stats::bootstrap_ols_clustered_with_draws(&problem, reps, seed)
        .map(|(r, d)| (BootstrapDrawsReport::ClusterOls(r), d))
    } else {
      tabdat_stats::bootstrap_ols_with_draws(&problem, reps, seed)
        .map(|(r, d)| (BootstrapDrawsReport::Ols(r), d))
    }
    .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))?;
    self.publish_bootstrap_draws(table_name, report, draws)
  }

  pub(crate) fn publish_bootstrap_draws(
    &mut self,
    table_name: &str,
    report: BootstrapDrawsReport,
    draws: tabdat_stats::BootstrapCoefficientDraws,
  ) -> Result<ExecutionResult, RuntimeError> {
    let names = match &report {
      BootstrapDrawsReport::Quantile(r) => &r.covariance_parameter_names,
      BootstrapDrawsReport::Ols(r) => &r.covariance_parameter_names,
      BootstrapDrawsReport::ClusterOls(r) => &r.bootstrap.covariance_parameter_names,
      BootstrapDrawsReport::Ar1Gee(r) => &r.covariance_parameter_names,
      BootstrapDrawsReport::ExchangeableGee(r) => &r.covariance_parameter_names,
    };
    let dataset = self
      .backend
      .as_mut()
      .ok_or(RuntimeError::BackendInitialization)?
      .create_bootstrap_draws(table_name, names, &draws)
      .map_err(|_| RuntimeError::BootstrapFailed("could not publish coefficient draws".into()))?;
    self
      .named_tables
      .insert(table_name.to_owned(), dataset.clone());
    Ok(ExecutionResult::BootstrapDraws(Box::new(
      BootstrapDrawsResult {
        table_name: table_name.to_owned(),
        dataset,
        report,
      },
    )))
  }

  pub(crate) fn execute_bootstrap(
    &self,
    command: &BootstrapCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let problem = self.bootstrap_ols_problem(command)?;
    if command.regression.cluster_variable.is_some() {
      return tabdat_stats::bootstrap_ols_clustered(&problem, command.replications, command.seed)
        .map(|r| ExecutionResult::ClusterBootstrap(Box::new(r)))
        .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()));
    }
    tabdat_stats::bootstrap_ols(&problem, command.replications, command.seed)
      .map(|r| ExecutionResult::Bootstrap(Box::new(r)))
      .map_err(|e| RuntimeError::BootstrapFailed(e.to_string()))
  }
}

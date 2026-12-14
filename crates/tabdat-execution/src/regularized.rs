use crate::*;
use tabdat_stats::{RegularizedEstimator::*, fit_regularized};

impl Session {
  pub(crate) fn execute_regularized(
    &mut self,
    cmd: &Command,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let (estimator, outcome, predictors, constant, alpha, ratio, robust) = match cmd {
      Command::Lasso { command: c } => (
        Lasso,
        &c.outcome,
        &c.predictors,
        c.include_intercept,
        &c.alpha,
        None,
        false,
      ),
      Command::Ridge { command: c } => (
        Ridge,
        &c.outcome,
        &c.predictors,
        c.include_intercept,
        &c.alpha,
        None,
        false,
      ),
      Command::Elasticnet { command: c } => (
        Elasticnet,
        &c.outcome,
        &c.predictors,
        c.include_intercept,
        &c.alpha,
        Some(&c.l1_ratio),
        false,
      ),
      Command::Postlasso { command: c } => (
        Postlasso,
        &c.outcome,
        &c.predictors,
        c.include_intercept,
        &c.alpha,
        None,
        c.robust,
      ),
      _ => unreachable!("regularized dispatch"),
    };
    let command = estimator.name();
    let fail = |message| RuntimeError::RegularizedFailed { command, message };
    let alpha = alpha
      .parse::<f64>()
      .map_err(|_| fail("invalid alpha".into()))?;
    let ratio = ratio
      .map(|r| r.parse::<f64>())
      .transpose()
      .map_err(|_| fail("invalid l1_ratio".into()))?;
    let problem =
      self.numeric_linear_sample(command, outcome, predictors, constant, false, fail)?;
    let fit = fit_regularized(&problem, estimator, alpha, ratio, robust)
      .map_err(|e| fail(e.to_string()))?;
    self.estimation = Some(EstimationState::RegularizedFit(Box::new(fit.clone())));
    Ok(ExecutionResult::Regularized(Box::new(fit)))
  }
}

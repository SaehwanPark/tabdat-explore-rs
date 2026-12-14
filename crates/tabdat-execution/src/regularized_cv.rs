use crate::*;
use tabdat_stats::{CvEstimator::*, fit_regularized_cv};

impl Session {
  pub(crate) fn execute_regularized_cv(
    &mut self,
    cmd: &Command,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let (kind, outcome, predictors, constant, cv, raw) = match cmd {
      Command::Cvlasso { command: c } => (
        Cvlasso,
        &c.outcome,
        &c.predictors,
        c.include_intercept,
        c.cv,
        None,
      ),
      Command::Cvridge { command: c } => (
        Cvridge,
        &c.outcome,
        &c.predictors,
        c.include_intercept,
        c.cv,
        None,
      ),
      Command::Cvelasticnet { command: c } => (
        Cvelasticnet,
        &c.outcome,
        &c.predictors,
        c.include_intercept,
        c.cv,
        Some(&c.l1_ratio),
      ),
      _ => unreachable!("CV dispatch"),
    };
    let command = kind.name();
    let fail = |message| RuntimeError::RegularizedFailed { command, message };
    let raw = match raw {
      None => &[][..],
      Some(CvelasticnetL1Ratio::Single(r)) => std::slice::from_ref(r),
      Some(CvelasticnetL1Ratio::Multiple(rs)) => rs.as_slice(),
    };
    if raw.len() > 16 {
      return Err(fail("at most 16 l1_ratio candidates".into()));
    }
    let ratios = raw
      .iter()
      .map(|r| r.parse::<f64>())
      .collect::<Result<Vec<_>, _>>()
      .map_err(|_| fail("invalid l1_ratio".into()))?;
    let cv = usize::try_from(cv).map_err(|_| fail("invalid fold count".into()))?;
    let problem =
      self.numeric_linear_sample(command, outcome, predictors, constant, false, fail)?;
    let result =
      fit_regularized_cv(&problem, kind, cv, &ratios).map_err(|e| fail(e.to_string()))?;
    let report = tabdat_reporting::regularized_cv::tuning_report(&result);
    let report_path = tabdat_io::publish_tuning_report(command, outcome, predictors, &report)
      .map_err(|e| fail(format!("could not publish tuning report in artifacts: {e}")))?;
    self.estimation = Some(EstimationState::RegularizedCvFit(Box::new(result.clone())));
    Ok(ExecutionResult::RegularizedCv {
      result: Box::new(result),
      report_path,
    })
  }
}

use crate::*;
use tabdat_stats::{DrDidEstimator, DrDidResult};

fn failed(reason: impl ToString) -> RuntimeError {
  RuntimeError::TreatmentFailed {
    command: "drdid",
    message: reason.to_string(),
  }
}

impl Session {
  pub(crate) fn execute_drdid(
    &mut self,
    c: &DrDidCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    self.estimation = None;
    let panel = self.treatment_panel(
      "drdid",
      &c.outcome,
      &c.covariates,
      &c.treatment_variable,
      &c.post_variable,
    )?;
    let method = match c.method {
      DrDidMethod::Or => DrDidEstimator::Or,
      DrDidMethod::Ipw => DrDidEstimator::Ipw,
      DrDidMethod::Aipw => DrDidEstimator::Aipw,
    };
    let bootstrap = match c.bootstrap {
      Some(count) => Some((
        usize::try_from(count).map_err(|_| failed("invalid bootstrap count"))?,
        u64::try_from(c.seed.unwrap_or(0)).map_err(|_| failed("invalid seed"))?,
      )),
      None if c.seed.is_some() => return Err(failed("seed requires bootstrap")),
      None => None,
    };
    let fit =
      Box::new(tabdat_stats::fit_drdid(&panel, method, c.robust, bootstrap).map_err(failed)?);
    self.estimation = Some(EstimationState::DrDidFit(fit.clone()));
    Ok(ExecutionResult::DrDid(fit))
  }
}

pub(crate) fn diagnostics(fit: &DrDidResult) -> ExecutionResult {
  let mut rows = Vec::new();
  let mut metric = |label: &str, value: String| {
    rows.push(vec![CellValue::Text(label.into()), CellValue::Text(value)])
  };
  let paired = |n| format!("{n} / {n}");
  metric(
    "Estimation Method",
    format!("{:?}", fit.method).to_ascii_uppercase(),
  );
  metric("Treated Units (Pre/Post)", paired(fit.treated_units));
  metric("Untreated Units (Pre/Post)", paired(fit.control_units));
  if let Some(p) = &fit.overlap {
    metric("Propensity Score Min", format!("{:.6}", p.minimum));
    metric("Propensity Score Max", format!("{:.6}", p.maximum));
    metric("Propensity Score Mean", format!("{:.6}", p.mean));
    metric(
      "Common Support / Overlap Check Passed",
      if p.extreme_scores {
        "Warning (Extreme PS detected)"
      } else {
        "Yes"
      }
      .into(),
    );
    metric("Trimmed Controls", p.trimmed_controls.to_string());
    metric("Effective Controls", format!("{:.6}", p.effective_controls));
    metric(
      "Largest Control Weight Share",
      format!("{:.6}", p.largest_control_share),
    );
    metric(
      "Overlap Screen",
      "Extreme scores only. Check the distributions by group.".into(),
    );
  }
  ExecutionResult::Table(TableResult {
    headers: vec!["Diagnostic Metric".into(), "Value".into()],
    rows,
  })
}

use crate::*;
use tabdat_reporting::bayes_svg::render_bayes_svg;

fn failed(message: impl Into<String>) -> RuntimeError {
  RuntimeError::BayesPlotFailed {
    message: message.into(),
  }
}

impl Session {
  pub(crate) fn execute_bayesplot(
    &self,
    command: &BayesPlotCommand,
  ) -> Result<ExecutionResult, RuntimeError> {
    let Some(EstimationState::BayesMcmcFit(fit)) = &self.estimation else {
      return Err(failed("requires a prior successful bayes: prefix model"));
    };
    let path = command
      .saving
      .as_deref()
      .map(Path::new)
      .ok_or_else(|| failed("requires saving(\"file.svg\") noopen"))?;
    if command.open_artifact {
      return Err(failed("automatic opening is unavailable, add noopen"));
    }
    tabdat_io::validate_svg_path(path)?;
    let plot = render_bayes_svg(fit, command.kind).map_err(failed)?;
    tabdat_io::publish_svg(path, &plot.svg)?;
    Ok(ExecutionResult::BayesPlot(BayesPlotResult {
      path: path.to_owned(),
      format: "svg".into(),
      kind: command.kind,
      width: plot.width,
      height: plot.height,
      command_name: fit.command_name.clone(),
      outcome: fit.outcome.clone(),
      parameters: fit.estimates.iter().map(|v| v.name.clone()).collect(),
      chains: fit.chains,
      draws: fit.draws,
      thin: fit.thin,
      seed: fit.seed,
      bins: plot.bins,
      max_lag: plot.max_lag,
      constant_chain_count: plot.constant_chain_count,
    }))
  }
}

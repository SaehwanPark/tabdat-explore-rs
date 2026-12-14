use serde::{Deserialize, Serialize};
pub use tabdat_stats::{LinearSystemFit, Reg3Spec, SurEquation};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reg3Result {
  pub sample: tabdat_stats::EstimationSample,
  pub fit: tabdat_stats::Reg3Fit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuregCommand {
  pub equations: Vec<SurEquation>,
  /// Print the OLS residual correlation matrix and the independence test.
  pub corr: bool,
  /// Iterate GLS and the common covariance until both stabilize.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub isure: bool,
}

impl SuregCommand {
  pub fn validate(&self, rows: usize) -> Result<usize, String> {
    tabdat_stats::validate_sur_design(&self.equations, rows).map_err(|err| err.to_string())
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuregResult {
  pub sample: tabdat_stats::EstimationSample,
  pub fit: tabdat_stats::SurResult,
  pub corr: bool,
}

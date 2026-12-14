//! Survival declarations belong to a single active table. Store roles only,
//! so a later fit must establish its own complete sample and current support.
use serde::{Deserialize, Serialize};
pub use tabdat_stats::CoxTimeScale;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurvivalDeclaration {
  pub time_variable: String,
  /// Missing means every observed exit is a failure.
  pub failure_variable: Option<String>,
  pub entry_variable: Option<String>,
  pub id_variable: Option<String>,
}

impl SurvivalDeclaration {
  pub fn columns(&self) -> impl Iterator<Item = &str> {
    [
      Some(self.time_variable.as_str()),
      self.failure_variable.as_deref(),
      self.entry_variable.as_deref(),
      self.id_variable.as_deref(),
    ]
    .into_iter()
    .flatten()
  }

  pub fn valid(&self) -> bool {
    let mut names = std::collections::BTreeSet::new();
    self
      .columns()
      .all(|s| !s.trim().is_empty() && names.insert(s.to_ascii_lowercase()))
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum StsetCommand {
  Show,
  Clear,
  Set { declaration: SurvivalDeclaration },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurvivalSummary {
  pub sample: tabdat_stats::EstimationSample,
  pub observation_count: usize,
  pub subject_count: usize,
  pub multiple_record_subjects: usize,
  pub failure_count: usize,
  pub distinct_failure_times: usize,
  pub gap_count: usize,
  pub earliest_entry: f64,
  pub latest_exit: f64,
  pub time_at_risk: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsetResult {
  pub declaration: Option<SurvivalDeclaration>,
  pub summary: Option<SurvivalSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclaredStcoxCommand {
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub efron: bool,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub exactp: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub strata_variable: Option<String>,
  /// Display one-unit hazard ratios while retaining PH coefficients.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub hazard_ratios: bool,
  pub predictors: Vec<String>,
  pub robust: bool,
  pub cluster_variable: Option<String>,
  pub kp: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclaredStregCommand {
  /// Display one-unit hazard ratios while retaining PH coefficients.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub hazard_ratios: bool,
  pub predictors: Vec<String>,
  pub distribution: crate::StregDistribution,
  pub frailty: Option<crate::StregFrailty>,
  pub robust: bool,
  pub cluster_variable: Option<String>,
  pub include_intercept: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsumRow {
  pub group: Option<String>,
  pub subjects: usize,
  pub intervals: usize,
  #[serde(flatten)]
  pub statistics: tabdat_stats::SurvivalTimeSummary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsumResult {
  pub declaration: SurvivalDeclaration,
  pub summary: SurvivalSummary,
  pub by: Option<String>,
  pub total: StsumRow,
  pub groups: Vec<StsumRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StdescribeResult {
  pub declaration: SurvivalDeclaration,
  pub summary: SurvivalSummary,
  pub per_subject: tabdat_stats::SurvivalDescription,
}

use serde::{Deserialize, Serialize};
pub use tabdat_stats::{MAX_SURVEY_COLUMNS, SurveyGlm, SurveyStatistic};

/// Column names only. Each use rechecks identifiers, weights and PSU counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurveySpecification {
  pub psu: String,
  pub weight: String,
  pub strata: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub fpc: Option<String>,
}

impl SurveySpecification {
  pub fn columns(&self) -> impl Iterator<Item = &str> {
    [
      Some(self.psu.as_str()),
      Some(self.weight.as_str()),
      self.strata.as_deref(),
      self.fpc.as_deref(),
    ]
    .into_iter()
    .flatten()
  }
  pub fn valid(&self) -> bool {
    let mut names = std::collections::BTreeSet::new();
    self
      .columns()
      .all(|name| !name.is_empty() && names.insert(name.to_ascii_lowercase()))
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum SvysetCommand {
  Show,
  Clear,
  Set { design: SurveySpecification },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SvyCommand {
  pub statistic: SurveyStatistic,
  pub variables: Vec<String>,
  pub subpopulation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvysetResult {
  pub design: Option<SurveySpecification>,
  pub summary: Option<tabdat_stats::SurveySummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SvyResult {
  pub design: SurveySpecification,
  pub variables: Vec<String>,
  pub subpopulation: Option<String>,
  pub sample: tabdat_stats::EstimationSample,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub domain_indices: Option<Vec<usize>>,
  pub estimates: tabdat_stats::SurveyEstimates,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SvyRegressCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub subpopulation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurveyRegressionResult {
  pub design: SurveySpecification,
  pub outcome: String,
  pub predictors: Vec<String>,
  pub subpopulation: Option<String>,
  pub sample: tabdat_stats::EstimationSample,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub domain_indices: Option<Vec<usize>>,
  pub fit: tabdat_stats::SurveyRegression,
}

//! Nonparametric estimates use the table's current survival declaration.
use serde::{Deserialize, Serialize};
use tabdat_stats::{CoxBaselineEstimate, SurvivalStep};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StsCurve {
  Survival,
  Failure,
  CumulativeHazard,
}

impl StsCurve {
  pub fn estimate(self, step: &SurvivalStep) -> CoxBaselineEstimate {
    match self {
      Self::Survival => step.survival,
      Self::Failure => step.failure_probability(),
      Self::CumulativeHazard => step.cumulative_hazard,
    }
  }
  pub fn label(self) -> &'static str {
    match self {
      Self::Survival => "Kaplan-Meier survival",
      Self::Failure => "Kaplan-Meier failure probability",
      Self::CumulativeHazard => "Nelson-Aalen cumulative hazard",
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StsField {
  Value,
  StandardError,
  Lower,
  Upper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "statistic", rename_all = "snake_case")]
pub enum StsStatistic {
  HazardIncrement,
  Estimate { curve: StsCurve, field: StsField },
}

impl StsStatistic {
  pub fn value(self, step: &SurvivalStep) -> Option<f64> {
    match self {
      Self::HazardIncrement => Some(step.hazard_increment),
      Self::Estimate { curve, field } => {
        let e = curve.estimate(step);
        match field {
          StsField::Value => Some(e.value),
          StsField::StandardError => e.standard_error,
          StsField::Lower => e.lower,
          StsField::Upper => e.upper,
        }
      }
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum StsAction {
  Test {
    method: SurvivalTestMethod,
    strata: Option<String>,
  },
  Graph {
    options: StsGraphOptions,
  },
  List {
    curve: StsCurve,
  },
  Generate {
    target: String,
    measure: StsStatistic,
  },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StsCommand {
  pub action: StsAction,
  pub by: Option<String>,
  pub level: String,
}

impl StsCommand {
  pub fn checked_level(&self) -> Result<f64, &'static str> {
    if self.by.as_ref().is_some_and(|v| v.trim().is_empty())
      || matches!(&self.action,StsAction::Generate{target,..} if target.trim().is_empty())
    {
      return Err("use nonempty variable names");
    }
    if let StsAction::Test { strata, .. } = &self.action
      && (self.by.is_none()
        || self.level != "95"
        || strata
          .as_ref()
          .is_some_and(|s| s.trim().is_empty() || Some(s) == self.by.as_ref()))
    {
      return Err("sts test needs one comparison variable, distinct optional strata and no level");
    }
    self
      .level
      .parse::<f64>()
      .ok()
      .filter(|v| *v > 0. && *v < 100. && (100. - *v) / 200. < 0.5)
      .ok_or("confidence level must be between 0 and 100")
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsRow {
  pub time: f64,
  pub at_risk: usize,
  pub failures: usize,
  pub censored: usize,
  pub continued: usize,
  pub hazard_increment: f64,
  #[serde(flatten)]
  pub estimate: CoxBaselineEstimate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsTable {
  pub group: Option<String>,
  pub intervals: usize,
  pub rows: Vec<StsRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsListResult {
  pub declaration: crate::SurvivalDeclaration,
  pub summary: crate::SurvivalSummary,
  pub curve: StsCurve,
  pub level: f64,
  pub by: Option<String>,
  pub tables: Vec<StsTable>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsGenerateResult {
  pub declaration: crate::SurvivalDeclaration,
  pub summary: crate::SurvivalSummary,
  pub target: String,
  pub measure: StsStatistic,
  pub level: f64,
  pub by: Option<String>,
  pub group_count: usize,
  pub nonmissing: usize,
  pub dataset: crate::DatasetInfo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StsGraphOptions {
  pub curve: StsCurve,
  pub confidence: bool,
  pub saving: Option<String>,
  pub title: Option<String>,
  pub xtitle: Option<String>,
  pub ytitle: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsGraphGroup {
  pub label: String,
  pub origin: f64,
  pub at_risk: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsGraphResult {
  pub path: Option<std::path::PathBuf>,
  pub format: String,
  pub width: u32,
  pub height: u32,
  pub title: String,
  pub xtitle: String,
  pub ytitle: String,
  pub confidence: bool,
  pub y_max: f64,
  pub times: Vec<f64>,
  pub groups: Vec<StsGraphGroup>,
  pub estimates: StsListResult,
}

pub use tabdat_stats::SurvivalTestMethod;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StsTestGroup {
  pub label: String,
  pub subjects: usize,
  pub intervals: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StsTestResult {
  pub declaration: crate::SurvivalDeclaration,
  pub summary: crate::SurvivalSummary,
  pub by: String,
  pub strata: Option<String>,
  pub stratum_keys: Vec<String>,
  pub groups: Vec<StsTestGroup>,
  pub statistics: tabdat_stats::SurvivalTest,
}

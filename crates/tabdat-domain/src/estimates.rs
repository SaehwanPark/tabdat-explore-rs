//! Immutable reporting snapshots, not restorable estimator/design caches.

use serde::{Deserialize, Serialize};

pub const TOBIT_LOG_LIKELIHOOD_CONVENTION: &str =
  "gaussian_uncensored_density_and_left_censor_probability";
pub const MAX_STORED_ESTIMATES: usize = 32;
pub const MAX_COMPARISON_MODELS: usize = 8;
pub const MAX_COMPARISON_TERMS: usize = 64;

/// Legacy report type, shared with the selection for retained GEE inference.
pub use tabdat_stats::GeeCovariance as GaussianGeeReportCovariance;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", content = "names", rename_all = "snake_case")]
pub enum EstimatesCommand {
  Store(String),
  StoreGaussianGee {
    name: String,
    covariance: GaussianGeeReportCovariance,
  },
  Table(Vec<String>),
  TableCriteria(Vec<String>),
  /// Also publish the ordered primary coefficient rows as an inactive relation.
  TableInto {
    reports: Vec<String>,
    table_name: String,
  },
  Drop(Vec<String>),
}

impl EstimatesCommand {
  /// Validate typed callers as well as parsed commands, before registry effects.
  pub fn validate(&self) -> Result<(), String> {
    if let Self::TableInto { table_name, .. } = self {
      crate::validate_table_identifier(table_name)?;
    }
    let names: Vec<&str> = match self {
      Self::Store(name) | Self::StoreGaussianGee { name, .. } => vec![name],
      Self::Table(names)
      | Self::TableCriteria(names)
      | Self::TableInto { reports: names, .. }
      | Self::Drop(names) => names.iter().map(String::as_str).collect(),
    };
    let limit = if matches!(
      self,
      Self::Table(_) | Self::TableCriteria(_) | Self::TableInto { .. }
    ) {
      MAX_COMPARISON_MODELS
    } else {
      MAX_STORED_ESTIMATES
    };
    if names.is_empty() || names.len() > limit {
      return Err(format!("requires 1 to {limit} explicit estimate names"));
    }
    for name in &names {
      let bytes = name.as_bytes();
      if bytes.is_empty()
        || bytes.len() > 32
        || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        || !bytes
          .iter()
          .all(|c| c.is_ascii_alphanumeric() || *c == b'_')
      {
        return Err("estimate names must be ASCII identifiers of 1 to 32 bytes".into());
      }
    }
    if names
      .iter()
      .collect::<std::collections::BTreeSet<_>>()
      .len()
      != names.len()
    {
      return Err("estimate names must be unique".into());
    }
    Ok(())
  }
}

/// Unit-level sandwich provenance for linear within and random-effects reports.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LinearPanelCluster {
  pub finite_sample_multiplier: f64,
  /// A normalized FE point estimate with no retained cluster variance.
  /// It stays outside the slope and covariance axes.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub normalized_fe_intercept: Option<f64>,
}

/// Panel keys describe the fitted design, not current-data identity or calendar time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanelEstimateProvenance {
  pub entity_variable: String,
  pub time_variable: Option<String>,
  pub group_count: usize,
  pub intercept_convention: String,
  /// Distinguishes score rows from full-panel moments after the fit changes.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub pooled_pivot: Option<tabdat_stats::PooledPivotDiagnostics>,
  /// Multiplier on a selected, explicitly adjusted Gaussian identity sandwich.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub sandwich_adjustment: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub linear_cluster: Option<LinearPanelCluster>,
}

/// Fit-scale quantities kept outside the coefficient and covariance axes.
/// FE sums of squares refer to deviations from the fitted sample's group means.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum LinearPanelStatistics {
  /// Each distinct retained unit contributes exactly one mean row.
  Between {
    fit_count: usize,
    r_squared: Option<f64>,
    total_sum_of_squares: f64,
    residual_sum_of_squares: f64,
    root_mse: f64,
  },
  Within {
    r_squared: Option<f64>,
    total_sum_of_squares: f64,
    residual_sum_of_squares: f64,
    root_mse: f64,
  },
  GaussianMarginalMl {
    sigma_u: PanelStandardDeviation,
    sigma_e: PanelStandardDeviation,
  },
}

/// SD-scale delta-method uncertainty. The ratio has no zero-variance test law.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PanelStandardDeviation {
  pub estimate: f64,
  pub standard_error: Option<f64>,
  pub estimate_se_ratio: Option<f64>,
}

/// Group-level conventions that change the interpretation of a Poisson report.
/// Zero-total groups are excluded only for conditional fixed effects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum PanelPoissonDetails {
  ConditionalFe {
    joint_finite_observation_count: usize,
    candidate_group_count: usize,
    zero_total_group_count: usize,
    zero_total_observation_count: usize,
    null_conditional_log_likelihood: f64,
  },
  SharedGammaRe {
    zero_total_group_count: usize,
    alpha: f64,
    alpha_standard_error: f64,
  },
  NormalInterceptRe {
    zero_total_group_count: usize,
    sigma: f64,
    sigma_standard_error: f64,
    max_relative_quadrature_difference: f64,
  },
  ExchangeableGee {
    zero_total_group_count: usize,
    group_size: usize,
    rho: f64,
    working_scale: f64,
    pearson_normalizer: f64,
  },
}

/// NB2 retains a joint beta/lnalpha covariance and a dispersion parameter that
/// is not an ordinary mean-model predictor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Nb2EstimateDetails {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub offset_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub exposure_variable: Option<String>,
  /// Applied joint-score covariance multiplier: 1, N/(N-1), or G/(G-1).
  pub covariance_correction: f64,
  pub zero_count: usize,
  pub count_sum: f64,
  pub null_model: String,
  pub null_log_likelihood: f64,
  pub null_alpha: f64,
  pub mcfadden_r_squared: f64,
  pub alpha: f64,
  pub alpha_standard_error: f64,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub alpha_confidence_lower: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub alpha_confidence_upper: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub dispersion_test: Option<tabdat_stats::Nb2DispersionTest>,
}

/// Fit-time source roles that cannot be recovered from coefficient labels.
/// The sample contains the effective weights (reciprocals for diagonal GLS).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinearReportSpecification {
  Wls {
    variable: String,
  },
  Gls {
    variable: String,
  },
  #[serde(rename = "2sls")]
  TwoStageLeastSquares {
    exogenous: Vec<String>,
    endogenous: Vec<String>,
    instruments: Vec<String>,
  },
  /// The optional test stores the minimized objective at the 2SLS pilot weight.
  TwoStepGmm {
    exogenous: Vec<String>,
    endogenous: Vec<String>,
    instruments: Vec<String>,
    hansen_j: Option<crate::HansenJResult>,
  },
}

/// Independent log-link GEE reports retain the fitted working scale and
/// the multiplier used for the selected coefficient covariance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianLogGeeDetails {
  pub working_scale: f64,
  pub covariance_correction: f64,
}

/// Additional fields for Gaussian censoring and selection reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum LimitedOutcomeDetails {
  Tobit {
    lower_limit: f64,
    left_censored_count: usize,
    uncensored_count: usize,
    scale: tabdat_stats::TobitScale,
  },
  HeckmanTwoStep(Box<SelectionStageReport>),
  HeckmanMl(Box<JointSelectionReport>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SelectionStageReport {
  pub selection_outcome: String,
  pub selection_predictors: Vec<String>,
  pub selection_coefficients: Vec<tabdat_stats::LogitEstimate>,
  pub selection_covariance: String,
  pub selection_covariance_parameter_names: Vec<String>,
  pub selection_covariance_matrix: Vec<Vec<f64>>,
  /// Available only for the separate first-stage probit.
  pub selection_log_likelihood: Option<f64>,
  pub excluded_selection_predictors: Vec<String>,
  pub selected_count: usize,
  pub unselected_count: usize,
  pub selected_sample: tabdat_stats::EstimationSample,
  pub sigma: f64,
  pub rho: f64,
}

/// The outer matrix retains the complete joint covariance in prefixed
/// outcome, selection, lnsigma, athrho order. This block also gives the
/// transformed parameters and the same-sample independence comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JointSelectionReport {
  #[serde(flatten)]
  pub stage: SelectionStageReport,
  pub ancillary_coefficients: Vec<tabdat_stats::LogitEstimate>,
  pub sigma_standard_error: f64,
  pub sigma_confidence_interval: [f64; 2],
  pub rho_standard_error: f64,
  pub rho_confidence_interval: [f64; 2],
  pub lambda: f64,
  pub lambda_standard_error: f64,
  pub lambda_confidence_interval: [f64; 2],
  pub independent_log_likelihood: f64,
  pub independence_lr_chi_square: f64,
  pub independence_lr_p_value: f64,
}

/// Descriptive information criteria using the author table's coefficient
/// count convention, including estimated structural ancillary terms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EstimateCriteria {
  pub name: String,
  pub parameter_count: usize,
  pub parameter_count_convention: String,
  pub aic: Option<f64>,
  pub bic: Option<f64>,
}

impl EstimateSnapshot {
  pub fn joint_selection(&self) -> Option<&JointSelectionReport> {
    match &self.limited_outcome {
      Some(LimitedOutcomeDetails::HeckmanMl(s)) => Some(s),
      _ => None,
    }
  }

  pub fn selection_stage(&self) -> Option<&SelectionStageReport> {
    match &self.limited_outcome {
      Some(LimitedOutcomeDetails::HeckmanTwoStep(s)) => Some(s),
      Some(LimitedOutcomeDetails::HeckmanMl(s)) => Some(&s.stage),
      _ => None,
    }
  }

  /// First-seen probit terms, in their own equation even when a name
  /// already occurs in the outcome block.
  pub fn selection_names(models: &[Self]) -> Vec<&str> {
    let mut names = Vec::new();
    for s in models.iter().filter_map(Self::selection_stage) {
      for name in &s.selection_covariance_parameter_names {
        if !names.contains(&name.as_str()) {
          names.push(name.as_str());
        }
      }
    }
    names
  }
}

/// Linear fit sums in the original equation. The model entry may
/// be negative for structural 2SLS. Weighted fits use effective precisions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LinearSumsOfSquares {
  pub total: f64,
  pub residual: f64,
  pub model: f64,
}

/// Reporting uses retained inference, never refits or current-data reconstruction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EstimateSnapshot {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub limited_outcome: Option<LimitedOutcomeDetails>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub linear_specification: Option<LinearReportSpecification>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub linear_sums_of_squares: Option<LinearSumsOfSquares>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub panel: Option<PanelEstimateProvenance>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub linear_panel_statistics: Option<LinearPanelStatistics>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub panel_poisson: Option<PanelPoissonDetails>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub gaussian_log_gee: Option<GaussianLogGeeDetails>,
  pub name: String,
  pub estimator: String,
  pub outcome: String,
  /// The explicit NLS formula and ordered bindings; absent for other estimators.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub nls_model: Option<tabdat_stats::NlsModel>,
  /// Centered response-scale R-squared for NLS, when defined.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub nls_centered_r_squared: Option<f64>,
  /// Applied Gauss–Newton covariance multiplier, including HC1 when selected.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub nls_covariance_correction: Option<f64>,
  /// Fixed coefficient-one log offset for Poisson, when supplied.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_offset_variable: Option<String>,
  /// Fixed offset coefficient, present only when an offset is supplied.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_offset_coefficient: Option<f64>,
  /// Fixed coefficient-one log exposure for Poisson, when supplied.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_exposure_variable: Option<String>,
  /// Fixed exposure coefficient, present only when an exposure is supplied.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_exposure_coefficient: Option<f64>,
  /// Null-model count likelihood and the offset/intercept convention.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_null_log_likelihood: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_null_model: Option<String>,
  /// Applied Poisson covariance correction: 1, N/(N-1), or G/(G-1).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_covariance_correction: Option<f64>,
  /// Poisson count-likelihood McFadden pseudo-R-squared, when finite.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_mcfadden_r_squared: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_zero_count: Option<usize>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub poisson_count_sum: Option<f64>,
  /// NB2-specific joint likelihood and dispersion metadata.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub nb2: Option<Nb2EstimateDetails>,
  /// Ordered linear design terms when the fit retained categorical factors.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub linear_design_terms: Vec<crate::state::LinearDesignTerm>,
  pub predictors: Vec<String>,
  pub include_intercept: bool,
  pub covariance: String,
  pub cluster_variable: Option<String>,
  pub cluster_count: Option<usize>,
  pub covariance_parameter_names: Vec<String>,
  pub covariance_matrix: Vec<Vec<f64>>,
  pub coefficients: Vec<tabdat_stats::CoefficientEstimate>,
  pub observation_count: usize,
  pub event_count: Option<usize>,
  /// Candidate positions at fit time; not current-data identities/fingerprints.
  pub sample: tabdat_stats::EstimationSample,
  pub reference_distribution: String,
  pub inference_degrees_of_freedom: Option<usize>,
  pub log_likelihood: Option<f64>,
  pub log_likelihood_convention: Option<String>,
  pub r_squared: Option<f64>,
  pub mcfadden_r_squared: Option<f64>,
  pub root_mse: Option<f64>,
  /// Linear residual df can differ from clustered coefficient-inference df.
  pub df_residual: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EstimateTableResult {
  /// Column order is exactly the explicit request, not registry sort order.
  pub models: Vec<EstimateSnapshot>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub criteria: Option<Vec<EstimateCriteria>>,
  /// First-seen union; absent model terms are unavailable, never zero.
  pub parameter_names: Vec<String>,
  /// Present only for an explicit successful into() request.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub coefficient_table: Option<crate::DatasetInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstimateStoreResult {
  pub name: String,
  pub estimator: String,
  pub stored_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstimateDropResult {
  pub names: Vec<String>,
  pub stored_count: usize,
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn requests_have_shared_name_duplicate_and_size_bounds() {
    assert!(EstimatesCommand::Store("Model_1".into()).validate().is_ok());
    for name in ["", "1fit", "a b", "a,b", "*", "Δ", "a\n", &"a".repeat(33)] {
      assert!(
        EstimatesCommand::Store(name.into()).validate().is_err(),
        "{name:?}"
      );
    }
    assert!(EstimatesCommand::Table(vec![]).validate().is_err());
    assert!(EstimatesCommand::TableCriteria(vec![]).validate().is_err());
    assert!(
      EstimatesCommand::TableCriteria((0..9).map(|i| format!("m{i}")).collect())
        .validate()
        .is_err()
    );
    assert!(
      EstimatesCommand::Drop(vec!["a".into(), "a".into()])
        .validate()
        .is_err()
    );
    assert!(
      EstimatesCommand::Table((0..9).map(|i| format!("m{i}")).collect())
        .validate()
        .is_err()
    );
    assert!(
      EstimatesCommand::Drop((0..33).map(|i| format!("m{i}")).collect())
        .validate()
        .is_err()
    );
    assert!(
      EstimatesCommand::Table(vec!["A".into(), "a".into()])
        .validate()
        .is_ok()
    );
  }

  #[test]
  fn gaussian_selector_validates_names_and_preserves_legacy_store_wire() {
    assert_eq!(
      serde_json::to_value(EstimatesCommand::Store("one".into())).unwrap(),
      serde_json::json!({"action":"store","names":"one"})
    );
    assert!(
      EstimatesCommand::StoreGaussianGee {
        name: "".into(),
        covariance: GaussianGeeReportCovariance::Working
      }
      .validate()
      .is_err()
    );
  }

  #[test]
  fn requests_roundtrip_without_implicit_actions() {
    for command in [
      EstimatesCommand::Store("one".into()),
      EstimatesCommand::StoreGaussianGee {
        name: "pa".into(),
        covariance: GaussianGeeReportCovariance::Working,
      },
      EstimatesCommand::StoreGaussianGee {
        name: "pa_sandwich".into(),
        covariance: GaussianGeeReportCovariance::Sandwich,
      },
      EstimatesCommand::Table(vec!["two".into(), "one".into()]),
      EstimatesCommand::TableCriteria(vec!["two".into(), "one".into()]),
      EstimatesCommand::Drop(vec!["one".into()]),
    ] {
      let text = serde_json::to_string(&command).unwrap();
      assert_eq!(
        serde_json::from_str::<EstimatesCommand>(&text).unwrap(),
        command
      );
    }
  }
}

//! Owned session snapshots and model state; never native connections or handles.

use crate::{DatasetInfo, ExecutionMode, LabelMetadata, LazyEngine};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PanelKeys")]
pub struct PanelMetadata {
  id_variable: String,
  time_variable: String,
}

#[derive(Deserialize)]
struct PanelKeys {
  id_variable: String,
  time_variable: String,
}

impl TryFrom<PanelKeys> for PanelMetadata {
  type Error = &'static str;
  fn try_from(keys: PanelKeys) -> Result<Self, Self::Error> {
    Self::new(keys.id_variable, keys.time_variable)
  }
}

impl PanelMetadata {
  pub fn new(id: impl Into<String>, time: impl Into<String>) -> Result<Self, &'static str> {
    let id_variable = id.into();
    let time_variable = time.into();
    if id_variable.is_empty() || time_variable.is_empty() || id_variable == time_variable {
      return Err("panel keys must be nonempty and distinct");
    }
    Ok(Self {
      id_variable,
      time_variable,
    })
  }
  pub fn id_variable(&self) -> &str {
    &self.id_variable
  }
  pub fn time_variable(&self) -> &str {
    &self.time_variable
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelStructureSummary {
  pub observation_count: u64,
  pub entity_count: u64,
  pub time_count: u64,
  pub min_observations_per_entity: u64,
  pub max_observations_per_entity: u64,
}

impl PanelStructureSummary {
  pub fn is_balanced(&self) -> bool {
    self.min_observations_per_entity == self.max_observations_per_entity
  }

  /// For unique, complete pairs, every entity spans the same observed
  /// periods exactly when each count matches the global period count.
  pub fn has_common_time_grid(&self) -> bool {
    self.is_balanced() && self.time_count == self.min_observations_per_entity
  }
}

/// General metadata contract, including an uncomputed lazy row count.
/// DatasetInfo is retained as the existing eagerly measured compatibility type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetMetadata {
  pub source: crate::DataSource,
  pub row_count: Option<u64>,
  pub columns: Vec<crate::ColumnInfo>,
  pub execution_mode: ExecutionMode,
  pub lazy_engine: Option<LazyEngine>,
  pub panel_metadata: Option<PanelMetadata>,
  pub label_metadata: Option<LabelMetadata>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterializationReason {
  PolarsFallback,
  EagerOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstimationFamily {
  Linear,
  Lasso,
  Postlasso,
  Ridge,
  Elasticnet,
  Cvlasso,
  Cvridge,
  Cvelasticnet,
  BayesLinear,
  BayesMcmc,
  Spatial,
  Quantile,
  Clad,
  MaximumScore,
  Logit,
  Probit,
  MultinomialLogit,
  OrdinalLogit,
  ConditionalLogit,
  ConditionalPoisson,
  GammaPoisson,
  NormalPoisson,
  GaussianGee,
  PoissonGee,
  NonNormalizedNestedLogit,
  NormalizedCommonNestedLogit,
  Tobit,
  TruncatedGaussian,
  Heckman,
  Nonlinear,
  Poisson,
  NegativeBinomial,
  HurdlePoisson,
  HurdleNegativeBinomial,
  ZeroInflatedPoisson,
  ZeroInflatedNegativeBinomial,
  Survival,
  InstrumentalVariables,
  PanelLinear,
  PanelLogit,
  SurveyRegression,
  Sureg,
  Reg3,
  Did,
  DrDid,
  Dml,
  DynamicPanel,
  Fractional,
  EivLogit,
  IvProbit,
  ControlFunction,
}

/// One retained linear-design term. Continuous and continuous-interaction terms
/// contribute one column each; factor terms contribute one treatment column per
/// non-reference level (or every level when no intercept is fitted).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinearDesignTerm {
  /// A numeric predictor used as one column.
  Continuous { name: String },
  /// Product of two numeric predictors; contributes one column named
  /// `first__interaction__second`.
  ContinuousInteraction { first: String, second: String },
  /// A product of two preceding main-effect columns, at least one categorical.
  /// Indices refer to the expanded predictor matrix (excluding the intercept).
  FactorInteraction {
    first_column: usize,
    second_column: usize,
  },
  /// An explicitly declared categorical predictor.
  Factor {
    variable: String,
    /// Omitted level label, or `None` when no level is omitted (`noconstant`).
    /// `Option` keeps "no reference" distinct from a literal empty-string level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reference: Option<String>,
    levels: Vec<LinearFactorLevel>,
  },
}

impl LinearDesignTerm {
  /// Number of expanded predictor columns, excluding any intercept.
  pub fn width(&self) -> usize {
    match self {
      Self::Factor {
        reference, levels, ..
      } => levels
        .len()
        .saturating_sub(usize::from(reference.is_some())),
      _ => 1,
    }
  }

  /// Stable factor metadata for reports, if this term is categorical.
  pub fn factor(&self) -> Option<(&str, Option<&str>, &[LinearFactorLevel])> {
    match self {
      Self::Continuous { .. }
      | Self::ContinuousInteraction { .. }
      | Self::FactorInteraction { .. } => None,
      Self::Factor {
        variable,
        reference,
        levels,
      } => Some((variable, reference.as_deref(), levels)),
    }
  }
}

/// Retained source values for one binary-fit continuous interaction.
///
/// These values stay aligned with the estimation sample so post-estimation
/// derivatives do not depend on subsequently edited active data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryInteractionSourceValues {
  pub first: String,
  pub second: String,
  pub first_values: Vec<f64>,
  pub second_values: Vec<f64>,
}

/// Retained typed category value used to reconstruct prediction design columns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinearFactorLevel {
  /// A finite numeric category code.
  Number {
    label: String,
    #[serde(with = "crate::wire::float_text")]
    value: f64,
  },
  /// A text category value.
  Text { label: String },
  /// A boolean category value.
  Boolean { label: String, value: bool },
}

impl LinearFactorLevel {
  /// Display label used in coefficient names and reports.
  pub fn label(&self) -> &str {
    match self {
      Self::Number { label, .. } | Self::Text { label } | Self::Boolean { label, .. } => label,
    }
  }
}

/// Owned post-estimation cache for the executable linear OLS/2SLS paths.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearRegressionState {
  /// Commanded estimator provenance; old snapshots must not be guessed as OLS.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub estimator: Option<String>,
  /// Source of the analytic weights or diagonal variance scale before inversion.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub weight_variable: Option<String>,
  pub outcome: String,
  pub predictors: Vec<String>,
  pub predictor_design: Vec<Vec<f64>>,
  pub include_intercept: bool,
  /// Ordered design terms; empty for legacy continuous-only snapshots.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub design_terms: Vec<LinearDesignTerm>,
  pub result: tabdat_stats::LeastSquaresResult,
}

/// Retained complete IV design for diagnostics; independent of subsequent data edits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstrumentalVariablesState {
  pub linear: LinearRegressionState,
  pub problem: tabdat_stats::InstrumentalVariablesProblem,
}

/// Equal-unit regression, whose mean-row design is independent of current data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BetweenEffectsState {
  pub time_variable: String,
  pub entity_data_type: String,
  pub result: tabdat_stats::BetweenEffectsResult,
}

/// Owned within-FE fit and explicit key provenance, independent of current data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedEffectsState {
  pub time_variable: String,
  pub entity_data_type: String,
  pub result: tabdat_stats::FixedEffectsResult,
}

/// Owned balanced/unbalanced one-way RE fit and explicit panel-key provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RandomEffectsState {
  pub time_variable: String,
  pub entity_data_type: String,
  pub result: tabdat_stats::RandomEffectsResult,
  /// Fit-time unit predictions in first retained order. Absent in earlier states.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub unit_predictions: Vec<tabdat_stats::RandomEffectsUnitPrediction>,
  /// Original joint-finite design for the bounded classical comparison.
  /// Older snapshots and unsupported fit variants do not retain this design.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub hausman_problem: Option<tabdat_stats::EstimationProblem>,
}

/// Retained estimation design and response fit, independent of current data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseState<T> {
  pub problem: tabdat_stats::EstimationProblem,
  pub result: T,
  /// Ordered source terms for explicit factor or continuous-interaction designs.
  /// Empty for legacy continuous-only fits.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub design_terms: Vec<LinearDesignTerm>,
  /// Complete-sample source values needed for interaction marginal effects.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub interaction_source_values: Vec<BinaryInteractionSourceValues>,
}

pub type BinaryLogitState = ResponseState<tabdat_stats::BinaryLogitResult>;
pub type FractionalState = ResponseState<tabdat_stats::FractionalResult>;

/// Owned binary probit fit; the shared design/fit record with the family
/// encoded by `EstimationState::Probit` and the fitted `result.model`.
pub type BinaryProbitState = BinaryLogitState;

/// Complete finite design retained for continuous MNL effects after data edits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultinomialLogitState {
  pub problem: tabdat_stats::EstimationProblem,
  pub result: tabdat_stats::MultinomialLogitResult,
}

/// Retained finite predictor rows for ordered probability effects. Older state
/// snapshots carry the same flattened fit and can still supply predictions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinalLogitState {
  #[serde(flatten)]
  pub result: tabdat_stats::OrdinalLogitResult,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub retained_design: Option<Vec<Vec<f64>>>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub retained_outcomes: Option<Vec<i64>>,
}

/// Owned complete choice-set design and model-based conditional likelihood fit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConditionalLogitState {
  pub problem: tabdat_stats::ConditionalLogitProblem,
  pub result: tabdat_stats::ConditionalLogitResult,
}

/// Owned retained design, structural nest map and non-normalized likelihood fit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NonNormalizedNestedLogitState {
  pub problem: tabdat_stats::NonNormalizedNestedLogitProblem,
  pub result: tabdat_stats::NonNormalizedNestedLogitResult,
}

/// Retained raw design and natural-utility common-scale normalized fit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedCommonNestedLogitState {
  pub problem: tabdat_stats::NestedChoiceProblem,
  pub result: tabdat_stats::NormalizedCommonNestedLogitResult,
}

/// Owned Poisson design/fit, independent of subsequent current-data edits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PoissonFitState {
  pub problem: tabdat_stats::EstimationProblem,
  pub result: tabdat_stats::PoissonResult,
}

/// Owned conditional-count slopes, selected sample and group normalizations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConditionalPoissonState {
  pub entity_data_type: String,
  pub result: tabdat_stats::ConditionalPoissonResult,
}

/// Owned NB2 mean design and joint coefficient/log-dispersion fit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NegativeBinomialFitState {
  pub problem: tabdat_stats::EstimationProblem,
  pub result: tabdat_stats::Nb2Result,
}

/// Common normalized non-linear fit state. Backend-specific scoring caches stay
/// behind the adapter, and this record alone does not promise prediction support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelState {
  pub model: tabdat_stats::PostEstimationModel,
  pub sample: tabdat_stats::EstimationSample,
  pub outcome: String,
  pub predictors: Vec<String>,
}

/// Exactly one most-recent family, rather than independently nullable fit slots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "family", content = "state", rename_all = "snake_case")]
pub enum EstimationState {
  Linear(Box<LinearRegressionState>),
  RegularizedFit(Box<tabdat_stats::RegularizedResult>),
  RegularizedCvFit(Box<tabdat_stats::RegularizedCvResult>),
  Lasso(ModelState),
  Postlasso(ModelState),
  Ridge(ModelState),
  Elasticnet(ModelState),
  Cvlasso(ModelState),
  Cvridge(ModelState),
  Cvelasticnet(ModelState),
  BayesLinear(ModelState),
  BayesLinearFit(Box<tabdat_stats::BayesianRidgeResult>),
  BayesMcmc(ModelState),
  BayesMcmcFit(Box<tabdat_stats::BayesMcmcResult>),
  Spatial(ModelState),
  Quantile(ModelState),
  /// Installed certified conditional-quantile fit; legacy Quantile remains readable.
  QuantileFit(Box<tabdat_stats::QuantileResult>),
  /// Conditional quantiles paired across every retained refit.
  JointQuantileFit(Box<tabdat_stats::JointQuantileFit>),
  /// Prediction needs only the predictor, coefficients and censoring limit.
  CladFit {
    predictor: String,
    intercept: f64,
    slope: f64,
    lower_limit: f64,
  },
  /// Owned one-predictor binary maximum-score rule, with no inferential covariance.
  MaximumScoreFit(Box<crate::MaximumScoreFit>),
  Logit(Box<BinaryLogitState>),
  Probit(Box<BinaryProbitState>),
  MultinomialLogit(Box<MultinomialLogitState>),
  OrdinalLogit(Box<OrdinalLogitState>),
  ConditionalLogit(Box<ConditionalLogitState>),
  NonNormalizedNestedLogit(Box<NonNormalizedNestedLogitState>),
  NormalizedCommonNestedLogit(Box<NormalizedCommonNestedLogitState>),
  /// Legacy normalized placeholder, retained for serialized-state compatibility.
  Tobit(ModelState),
  /// Owned Gaussian fit/sample and retained-X effect-gradient summaries.
  TobitFit(Box<tabdat_stats::TobitResult>),
  TruncatedGaussianFit(Box<tabdat_stats::TruncatedGaussianResult>),
  /// Constant-hazard duration fit with time and event roles.
  ExponentialFit(Box<tabdat_stats::ExponentialResult>),
  /// Owned entry-zero Weibull PH fit with full joint shape inference.
  WeibullFit(Box<tabdat_stats::WeibullResult>),
  /// Owned Gompertz PH fit with unrestricted natural gamma and joint inference.
  GompertzFit(Box<tabdat_stats::GompertzResult>),
  /// Owned Cox coefficients and reference-vector Breslow baseline.
  CoxFit(Box<tabdat_stats::CoxResult>),
  Heckman(ModelState),
  HeckmanTwoStepFit(Box<tabdat_stats::HeckmanTwoStepResult>),
  /// Owned joint IID Gaussian Heckman maximum-likelihood fit.
  HeckmanMlFit(Box<tabdat_stats::HeckmanMlResult>),
  /// Legacy nonlinear placeholder, retained for serialized-state compatibility.
  Nonlinear(ModelState),
  /// Owned explicit-formula NLS fit/sample; no automatic intercept or likelihood.
  NonlinearFit(Box<tabdat_stats::NlsResult>),
  /// Legacy normalized placeholder, retained for old serialized state reads.
  Poisson(ModelState),
  PoissonFit(Box<PoissonFitState>),
  ConditionalPoisson(Box<ConditionalPoissonState>),
  GammaPoisson(Box<tabdat_stats::GammaPoissonResult>),
  NormalPoisson(Box<tabdat_stats::NormalPoissonResult>),
  /// Owned population-averaged mean and working/sandwich inference.
  GaussianGee(Box<tabdat_stats::GaussianGeeResult>),
  /// Owned independent Gaussian log-link GEE with both covariance choices.
  GaussianLogGee(Box<tabdat_stats::GaussianLogGeeResult>),
  /// Owned balanced unstructured Gaussian population-averaged fit.
  GaussianGeeUnstructured(Box<tabdat_stats::UnstructuredGaussianGeeResult>),
  GaussianGeeAr1(Box<tabdat_stats::Ar1GaussianGeeResult>),
  PoissonGee(Box<tabdat_stats::PoissonGeeResult>),
  /// Legacy normalized placeholder, not an installed fit.
  NegativeBinomial(ModelState),
  NegativeBinomialFit(Box<NegativeBinomialFitState>),
  /// Joint zero-truncated counts and probability of a positive response.
  HurdleFit(Box<tabdat_stats::TwoPartCountResult>),
  /// Fully estimated joint count and inflation equations.
  ZeroInflatedFit(Box<tabdat_stats::ZeroInflatedResult>),
  ZeroInflatedPoisson(ModelState),
  ZeroInflatedNegativeBinomial(ModelState),
  Survival(ModelState),
  InstrumentalVariables(Box<InstrumentalVariablesState>),
  ClusterGmm(Box<crate::ClusterGmmFit>),
  LinearGmm(Box<crate::LinearGmmFit>),
  PanelLinear(ModelState),
  BetweenEffects(Box<BetweenEffectsState>),
  FixedEffects(Box<FixedEffectsState>),
  RandomEffects(Box<RandomEffectsState>),
  HausmanTaylor(Box<crate::HausmanTaylorReport>),
  PanelLogitFit(Box<tabdat_stats::PanelLogitResult>),
  PanelLogit(ModelState),
  SurveyRegression(Box<crate::SurveyRegressionResult>),
  Sureg(Box<crate::SuregResult>),
  Reg3(Box<crate::Reg3Result>),
  DidFit(Box<tabdat_stats::DidResult>),
  Did(ModelState),
  DrDidFit(Box<tabdat_stats::DrDidResult>),
  DrDid(ModelState),
  DmlFit(Box<tabdat_stats::DmlResult>),
  Dml(ModelState),
  DynamicPanel(ModelState),
  DifferenceGmm(Box<crate::DifferenceGmmReport>),
  Fractional(Box<FractionalState>),
  EivLogitFit(Box<tabdat_stats::EivLogitResult>),
  IvProbitFit(Box<tabdat_stats::IvProbitResult>),
  ControlFunctionFit(Box<tabdat_stats::ControlFunctionResult>),
  ControlFunction(ModelState),
}

impl EstimationState {
  pub fn linear(&self) -> Option<&LinearRegressionState> {
    match self {
      Self::Linear(state) => Some(state),
      Self::InstrumentalVariables(state) => Some(&state.linear),
      _ => None,
    }
  }
}

/// Explicit backend-free snapshot. Reading this does not initialize capabilities.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExecutionState {
  pub active_dataset: Option<DatasetInfo>,
  pub active_table_name: Option<String>,
  pub named_tables: BTreeMap<String, DatasetInfo>,
  pub labels: LabelMetadata,
  pub panel: Option<PanelMetadata>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub named_panels: BTreeMap<String, PanelMetadata>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub survey: Option<crate::SurveySpecification>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub named_surveys: BTreeMap<String, crate::SurveySpecification>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub survival: Option<crate::SurvivalDeclaration>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub named_survival: BTreeMap<String, crate::SurvivalDeclaration>,
  pub last_operation: Option<String>,
  pub last_materialization_reason: Option<MaterializationReason>,
  pub estimation: Option<EstimationState>,
  /// Reporting snapshots only; independent of the active estimator and data.
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub stored_estimates: BTreeMap<String, crate::EstimateSnapshot>,
}

impl EstimationState {
  pub fn family(&self) -> EstimationFamily {
    match self {
      Self::Linear(..) => EstimationFamily::Linear,
      Self::RegularizedCvFit(result) => match result.estimator {
        tabdat_stats::CvEstimator::Cvlasso => EstimationFamily::Cvlasso,
        tabdat_stats::CvEstimator::Cvridge => EstimationFamily::Cvridge,
        tabdat_stats::CvEstimator::Cvelasticnet => EstimationFamily::Cvelasticnet,
      },
      Self::RegularizedFit(fit) => match fit.estimator {
        tabdat_stats::RegularizedEstimator::Lasso => EstimationFamily::Lasso,
        tabdat_stats::RegularizedEstimator::Ridge => EstimationFamily::Ridge,
        tabdat_stats::RegularizedEstimator::Elasticnet => EstimationFamily::Elasticnet,
        tabdat_stats::RegularizedEstimator::Postlasso => EstimationFamily::Postlasso,
      },
      Self::Lasso(..) => EstimationFamily::Lasso,
      Self::Postlasso(..) => EstimationFamily::Postlasso,
      Self::Ridge(..) => EstimationFamily::Ridge,
      Self::Elasticnet(..) => EstimationFamily::Elasticnet,
      Self::Cvlasso(..) => EstimationFamily::Cvlasso,
      Self::Cvridge(..) => EstimationFamily::Cvridge,
      Self::Cvelasticnet(..) => EstimationFamily::Cvelasticnet,
      Self::BayesLinearFit(..) | Self::BayesLinear(..) => EstimationFamily::BayesLinear,
      Self::BayesMcmcFit(..) | Self::BayesMcmc(..) => EstimationFamily::BayesMcmc,
      Self::Spatial(..) => EstimationFamily::Spatial,
      Self::CladFit { .. } => EstimationFamily::Clad,
      Self::Quantile(..) | Self::QuantileFit(..) | Self::JointQuantileFit(..) => {
        EstimationFamily::Quantile
      }
      Self::MaximumScoreFit(..) => EstimationFamily::MaximumScore,
      Self::Logit(..) => EstimationFamily::Logit,
      Self::Probit(..) => EstimationFamily::Probit,
      Self::MultinomialLogit(..) => EstimationFamily::MultinomialLogit,
      Self::OrdinalLogit(..) => EstimationFamily::OrdinalLogit,
      Self::ConditionalLogit(..) => EstimationFamily::ConditionalLogit,
      Self::ConditionalPoisson(..) => EstimationFamily::ConditionalPoisson,
      Self::GammaPoisson(..) => EstimationFamily::GammaPoisson,
      Self::NormalPoisson(..) => EstimationFamily::NormalPoisson,
      Self::GaussianGee(..) | Self::GaussianLogGee(..) => EstimationFamily::GaussianGee,
      Self::GaussianGeeUnstructured(..) | Self::GaussianGeeAr1(..) => EstimationFamily::GaussianGee,
      Self::PoissonGee(..) => EstimationFamily::PoissonGee,
      Self::NonNormalizedNestedLogit(..) => EstimationFamily::NonNormalizedNestedLogit,
      Self::NormalizedCommonNestedLogit(..) => EstimationFamily::NormalizedCommonNestedLogit,
      Self::Tobit(..) | Self::TobitFit(..) => EstimationFamily::Tobit,
      Self::TruncatedGaussianFit(..) => EstimationFamily::TruncatedGaussian,
      Self::Heckman(..) | Self::HeckmanTwoStepFit(..) | Self::HeckmanMlFit(..) => {
        EstimationFamily::Heckman
      }
      Self::Nonlinear(..) | Self::NonlinearFit(..) => EstimationFamily::Nonlinear,
      Self::Poisson(..) | Self::PoissonFit(..) => EstimationFamily::Poisson,
      Self::NegativeBinomial(..) | Self::NegativeBinomialFit(..) => {
        EstimationFamily::NegativeBinomial
      }
      Self::HurdleFit(result) => match result.law {
        tabdat_stats::TwoPartCountLaw::Poisson => EstimationFamily::HurdlePoisson,
        tabdat_stats::TwoPartCountLaw::Nb2 => EstimationFamily::HurdleNegativeBinomial,
      },
      Self::ZeroInflatedFit(result) => match result.law {
        tabdat_stats::ZeroInflatedLaw::Poisson => EstimationFamily::ZeroInflatedPoisson,
        tabdat_stats::ZeroInflatedLaw::Nb2 => EstimationFamily::ZeroInflatedNegativeBinomial,
      },
      Self::ZeroInflatedPoisson(..) => EstimationFamily::ZeroInflatedPoisson,
      Self::ZeroInflatedNegativeBinomial(..) => EstimationFamily::ZeroInflatedNegativeBinomial,
      Self::Survival(..)
      | Self::ExponentialFit(..)
      | Self::WeibullFit(..)
      | Self::GompertzFit(..)
      | Self::CoxFit(..) => EstimationFamily::Survival,
      Self::InstrumentalVariables(..) | Self::ClusterGmm(..) | Self::LinearGmm(..) => {
        EstimationFamily::InstrumentalVariables
      }
      Self::PanelLinear(..)
      | Self::BetweenEffects(..)
      | Self::FixedEffects(..)
      | Self::RandomEffects(..)
      | Self::HausmanTaylor(..) => EstimationFamily::PanelLinear,
      Self::PanelLogitFit(..) | Self::PanelLogit(..) => EstimationFamily::PanelLogit,
      Self::Sureg(..) => EstimationFamily::Sureg,
      Self::Reg3(..) => EstimationFamily::Reg3,
      Self::SurveyRegression(..) => EstimationFamily::SurveyRegression,
      Self::DidFit(..) | Self::Did(..) => EstimationFamily::Did,
      Self::DrDidFit(..) | Self::DrDid(..) => EstimationFamily::DrDid,
      Self::DmlFit(..) | Self::Dml(..) => EstimationFamily::Dml,
      Self::DynamicPanel(..) | Self::DifferenceGmm(..) => EstimationFamily::DynamicPanel,
      Self::Fractional(_) => EstimationFamily::Fractional,
      Self::EivLogitFit(_) => EstimationFamily::EivLogit,
      Self::IvProbitFit(_) => EstimationFamily::IvProbit,
      Self::ControlFunctionFit(..) | Self::ControlFunction(..) => EstimationFamily::ControlFunction,
    }
  }
}

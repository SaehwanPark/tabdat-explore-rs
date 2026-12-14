use crate::state::LinearDesignTerm;
use serde::{Deserialize, Serialize};
pub use tabdat_stats::{
  BinaryCluster, BinaryOmnibusWald, CountProbabilityLaw, CovarianceType, LogitEstimate,
  MAX_COUNT_POINT_CUTOFF, MultinomialEstimate, Nb2Cluster, Nb2Dispersion, Nb2Estimate,
  Nb2MarginalEffects, Nb2Result, NlsExpression, NlsModel, NlsResult, PoissonCluster,
  PoissonEstimate, PoissonMarginalEffects, PoissonOmnibusWald, PoissonOverdispersionScoreTest,
  PoissonResult, TobitEstimate,
};
pub use tabdat_stats::{
  BootstrapOlsResult, ClusterBootstrapOlsResult, QuantileBootstrapResult, QuantileResult,
};
pub use tabdat_stats::{KernelDensityResult, UnitEffectsFTest};

use crate::{ExecutionMode, LabelValue, LazyEngine};
use std::path::PathBuf;

/// A published coefficient table accompanies the ordinary statistical report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BootstrapDrawsResult {
  pub table_name: String,
  pub dataset: DatasetInfo,
  pub report: BootstrapDrawsReport,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", content = "report", rename_all = "snake_case")]
pub enum BootstrapDrawsReport {
  Ols(BootstrapOlsResult),
  Quantile(QuantileBootstrapResult),
  ClusterOls(ClusterBootstrapOlsResult),
  Ar1Gee(tabdat_stats::Ar1GaussianGeeBootstrapResult),
  ExchangeableGee(tabdat_stats::ExchangeableGaussianGeeBootstrapResult),
}

/// A column in the loaded dataset schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnInfo {
  /// The source column name, in schema order.
  pub name: String,
  /// The DuckDB logical type name.
  pub data_type: String,
}

/// Owned metadata for the active dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetInfo {
  /// The local source path used for the load.
  pub source: PathBuf,
  /// The number of rows observed while staging the relation.
  pub row_count: u64,
  /// The ordered schema observed while staging the relation.
  pub columns: Vec<ColumnInfo>,
  /// The execution mode used to load the relation.
  pub execution_mode: ExecutionMode,
  /// The lazy engine, if one was selected. Eager loads have no lazy engine.
  pub lazy_engine: Option<LazyEngine>,
}

/// The owned result returned after an eager local Parquet, CSV or Stata load.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadResult {
  /// Metadata for the newly active dataset.
  pub dataset: DatasetInfo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianImputationResult {
  pub completed: DatasetInfo,
  pub estimates: DatasetInfo,
  pub input_rows: usize,
  pub complete_cases: usize,
  pub missing_first_predictor: usize,
  pub missing_second_predictor: usize,
  pub missing_both_predictors: usize,
  pub imputations: usize,
  pub burnin: usize,
  pub thin: usize,
  pub sweeps: usize,
  pub seed: u64,
  pub rng: String,
  #[serde(default)]
  pub analysis: crate::GaussianImputationAnalysis,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub joint: Option<GaussianImputationJointResult>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub diagnostics: Option<Box<GaussianImputationDiagnosticsResult>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianImputationJointResult {
  pub parameter_names: [String; 3],
  #[serde(flatten)]
  pub moments: tabdat_stats::PooledImputationMoments,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GaussianImputationDiagnosticsResult {
  pub trace: DatasetInfo,
  pub chains: usize,
  pub draws_per_chain: usize,
  pub variables: [String; 3],
  pub parameter_names: [String; 9],
  pub metrics: [tabdat_stats::GaussianDiagnosticMetrics; 9],
}

/// The owned result returned after projecting columns with `keep`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeepResult {
  /// Metadata for the newly active projected dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after projecting out columns with `drop`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropResult {
  /// Metadata for the newly active projected dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after projecting an explicit selection with
/// `select`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectResult {
  /// Metadata for the newly active projected dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned by a read-only `describe` request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DescribeResult {
  /// The unchanged metadata for the active dataset.
  pub dataset: DatasetInfo,
}

/// Small projection of the retained fit, not its design, predictions or inference arrays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinearModelStatus {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub include_intercept: bool,
  pub observation_count: usize,
  pub degrees_of_freedom: usize,
  pub sample_total_observations: Option<usize>,
  pub sample_dropped_observations: Option<usize>,
}

/// Active declaration, with current structure on a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelResult {
  pub action: crate::PanelAction,
  pub metadata: Option<crate::PanelMetadata>,
  pub summary: Option<crate::PanelStructureSummary>,
}

/// Current-order panel transformation retaining the declared keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtDataResult {
  pub dataset: DatasetInfo,
  pub metadata: crate::PanelMetadata,
  pub variables: Vec<String>,
  pub transform: crate::XtDataTransform,
}

/// Metadata-only session inspection; not a model/current-data compatibility check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusResult {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub panel_metadata: Option<crate::PanelMetadata>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub survey_metadata: Option<crate::SurveySpecification>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub survival_metadata: Option<crate::SurvivalDeclaration>,
  pub data_initialized: bool,
  pub dataset: Option<DatasetInfo>,
  pub active_table_name: Option<String>,
  /// Registered names in literal sorted order, without relation data or metadata copies.
  pub named_tables: Vec<String>,
  /// Most recent retained estimator family, including non-linear models.
  pub estimation_family: Option<crate::EstimationFamily>,
  pub linear_model: Option<LinearModelStatus>,
}

/// The owned result after counting current rows, optionally restricted to TRUE predicate rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountResult {
  /// The selected row count, or all active rows when no predicate was supplied.
  pub row_count: u64,
}

/// An owned descriptive-statistics row for one numeric column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryRow {
  /// The requested column name.
  pub variable: String,
  /// The number of finite non-NULL numeric values used by all summary aggregates.
  pub count: u64,
  /// The arithmetic mean, or `None` when the finite sample is empty.
  pub mean: Option<f64>,
  /// The sample standard deviation, or `None` for fewer than two values.
  pub std_dev: Option<f64>,
  /// The minimum finite value, preserving its owned DuckDB scalar type.
  pub minimum: Option<CellValue>,
  /// The maximum finite value, preserving its owned DuckDB scalar type.
  pub maximum: Option<CellValue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionSource {
  Current,
  Retained,
}

/// Sample positions refer to the dataset at the time of the named source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConditionResult {
  pub source: ConditionSource,
  pub estimator: Option<String>,
  pub weight_variable: Option<String>,
  pub parameter_names: Vec<String>,
  pub include_intercept: bool,
  pub total_observations: usize,
  pub eligible_rows: Option<usize>,
  pub retained_indices: Vec<usize>,
  #[serde(flatten)]
  pub diagnostics: tabdat_stats::condition::ConditionDiagnostics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HetTestResult {
  pub outcome: String,
  pub rhs: bool,
  pub directions: Vec<String>,
  pub sample: tabdat_stats::EstimationSample,
  #[serde(flatten)]
  pub test: tabdat_stats::hettest::HetTestStatistics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkTestRow {
  pub variable: String,
  pub excluded_incomplete: u64,
  #[serde(flatten)]
  pub test: tabdat_stats::sktest::SkTestStatistics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkTestResult {
  pub total_rows: u64,
  pub eligible_rows: u64,
  pub adjusted: bool,
  pub degrees_of_freedom: usize,
  pub rows: Vec<SkTestRow>,
}

/// One complete sample for the entire symmetric matrix.
/// A constant variable makes the corresponding correlations undefined.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorrelateResult {
  pub variables: Vec<String>,
  pub covariance: bool,
  pub total_rows: u64,
  pub eligible_rows: u64,
  pub observation_count: u64,
  pub excluded_incomplete: u64,
  pub degrees_of_freedom: u64,
  pub matrix: Vec<Vec<Option<f64>>>,
}

/// The owned result returned by a read-only `summarize` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummarizeResult {
  /// Rows in requested order, including repeated explicit variables.
  pub rows: Vec<SummaryRow>,
}

/// Adaptive block diagnostics. Complete indices are zero-based active row positions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsBalanceResult {
  pub treatment: String,
  pub score: String,
  pub covariates: Vec<String>,
  pub detail: bool,
  pub candidate_rows: usize,
  pub complete_indices: Vec<usize>,
  #[serde(flatten)]
  pub balance: tabdat_stats::propensity::Balance,
}

/// Distribution of matching contrasts under ordered IID row draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsMatchBootstrapResult {
  pub outcome: String,
  pub treatment: String,
  pub predictors: Vec<String>,
  pub candidate_rows: usize,
  pub complete_indices: Vec<usize>,
  #[serde(flatten)]
  pub bootstrap: tabdat_stats::matching::bootstrap::MatchingBootstrap,
}

/// Matched observations and partners use positions in the complete sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsMatchResult {
  pub outcome: String,
  pub treatment: String,
  pub score: String,
  pub detail: bool,
  pub candidate_rows: usize,
  pub complete_indices: Vec<usize>,
  #[serde(flatten)]
  pub matching: tabdat_stats::matching::Matching,
}

/// Overall, between-panel and within-panel statistics for one variable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XtSumRow {
  pub variable: String,
  pub overall_n: u64,
  pub overall_mean: Option<f64>,
  pub overall_sd: Option<f64>,
  pub overall_min: Option<f64>,
  pub overall_max: Option<f64>,
  pub between_n: u64,
  pub between_sd: Option<f64>,
  pub between_min: Option<f64>,
  pub between_max: Option<f64>,
  pub within_n: u64,
  pub within_sd: Option<f64>,
  pub within_min: Option<f64>,
  pub within_max: Option<f64>,
  pub mean_t: Option<f64>,
}

/// The ordered result returned by a read-only panel-summary request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XtSumResult {
  pub id_variable: String,
  pub rows: Vec<XtSumRow>,
}

/// Type-7 distribution of per-panel row or period counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XtDesCountDistribution {
  pub minimum: Option<u64>,
  pub p5: Option<f64>,
  pub p25: Option<f64>,
  pub p50: Option<f64>,
  pub p75: Option<f64>,
  pub p95: Option<f64>,
  pub maximum: Option<u64>,
}

/// One observed panel participation pattern over the global observed time grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XtDesPatternRow {
  /// Row multiplicity at each returned `time_values` element; zero means absent.
  pub counts_by_period: Vec<u64>,
  pub panel_count: u64,
  pub percent: f64,
  pub cumulative_percent: f64,
  pub periods_observed: u64,
  pub observations_per_panel: u64,
}

/// Read-only explicit-key panel structure and common participation patterns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct XtDesResult {
  pub id_variable: String,
  pub time_variable: String,
  pub observation_count: u64,
  pub panel_count: u64,
  pub panel_min: Option<CellValue>,
  pub panel_max: Option<CellValue>,
  pub period_count: u64,
  pub time_min: Option<CellValue>,
  pub time_max: Option<CellValue>,
  pub duplicate_key_pairs: u64,
  pub extra_pair_observations: u64,
  pub missing_panel_periods: u64,
  pub balanced: Option<bool>,
  pub observations_per_panel: XtDesCountDistribution,
  pub periods_per_panel: XtDesCountDistribution,
  pub time_values: Vec<CellValue>,
  pub distinct_pattern_count: u64,
  pub requested_patterns: usize,
  pub omitted_pattern_count: u64,
  pub patterns: Vec<XtDesPatternRow>,
}

/// Fixed percentiles reported by the bounded finite-sample detail workflow.
pub const SUMMARY_PERCENTILES: [u8; 9] = [1, 5, 10, 25, 50, 75, 90, 95, 99];

/// A type-7 linearly interpolated percentile after conversion to DOUBLE.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryPercentile {
  pub percentile: u8,
  /// Undefined for an empty finite sample; not an exact integer/decimal scalar.
  pub value: Option<f64>,
}

/// Ordinary finite statistics and percentiles of the same per-variable sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryDetailRow {
  pub summary: SummaryRow,
  pub percentiles: Vec<SummaryPercentile>,
}

/// Read-only bounded detail rows, retaining request order and duplicates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummarizeDetailResult {
  pub rows: Vec<SummaryDetailRow>,
}

/// An owned codebook profile row for one active column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodebookRow {
  /// The requested column name.
  pub variable: String,
  /// The schema type reported by DuckDB when the relation was loaded.
  pub data_type: String,
  /// The number of non-null values in the column.
  pub nonmissing: u64,
  /// The number of null values in the column.
  pub missing: u64,
  /// The number of distinct non-null values in the column.
  pub distinct: u64,
  /// Up to three non-null values copied into the owned value boundary.
  pub examples: Vec<CellValue>,
}

/// The owned result returned by a read-only `codebook` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CodebookResult {
  /// Rows in schema or requested order, including repeated explicit variables.
  pub rows: Vec<CodebookRow>,
}

/// An owned missingness row for one active column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissingRow {
  /// The requested column name.
  pub variable: String,
  /// The schema type reported by DuckDB when the relation was loaded.
  pub data_type: String,
  /// The total number of rows in the active relation.
  pub total: u64,
  /// The number of SQL NULL values in the column.
  pub missing: u64,
  /// The number of non-NULL values in the column.
  pub nonmissing: u64,
  /// The missing percentage, or zero for an empty relation.
  pub missing_percent: f64,
}

/// The owned result returned by a read-only `missing` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissingResult {
  /// Rows in schema or requested order, including repeated explicit variables.
  pub rows: Vec<MissingRow>,
}

/// The owned duplicate-key aggregate returned by a read-only request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicatesResult {
  /// Key variables in schema or requested order, including repeated requests.
  pub variables: Vec<String>,
  /// The number of rows in the active relation.
  pub total_rows: u64,
  /// The number of distinct key groups, including groups containing NULLs.
  pub unique_groups: u64,
  /// The number of groups containing at least two rows.
  pub duplicate_groups: u64,
  /// The number of rows belonging to duplicate groups.
  pub duplicate_rows: u64,
  /// The surplus rows after retaining one row per duplicate group.
  pub extra_rows: u64,
  /// The largest number of rows in any key group.
  pub max_copies: u64,
}

/// The owned key-uniqueness aggregate returned by a read-only `isid` request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsidResult {
  /// Key variables in the requested order, including repeated requests.
  pub variables: Vec<String>,
  /// The number of rows in the active relation.
  pub total_rows: u64,
  /// The number of distinct key groups, including groups containing NULLs.
  pub unique_groups: u64,
  /// The number of rows containing at least one NULL key component.
  pub missing_key_rows: u64,
  /// Whether missing key components were permitted for this request.
  pub missok: bool,
}

/// The owned reproducibility fingerprint returned by a read-only request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasignatureResult {
  /// The digest algorithm named by the versioned signature protocol.
  pub algorithm: String,
  /// The lowercase hexadecimal digest of the public active relation.
  pub signature: String,
  /// The number of rows consumed by the signature scan.
  pub row_count: u64,
  /// The number of public columns included in the schema prefix.
  pub column_count: u64,
}

/// The owned aggregate returned by a read-only row assertion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssertResult {
  /// The number of active rows checked by the predicate.
  pub checked: u64,
  /// The number of rows whose predicate was false or SQL NULL.
  pub failed: u64,
}

/// The owned result returned after appending a generated numeric column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerateResult {
  /// Metadata for the newly active generated dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after replacing values in an existing column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceResult {
  /// Metadata for the newly active replaced dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after renaming one column in the active dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenameResult {
  /// Metadata for the newly active renamed dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after stably sorting active rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortResult {
  /// Metadata for the newly active sorted dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after stably sorting active rows by directed keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GsortResult {
  /// Metadata for the newly active directed-sort dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after recoding selected columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecodeResult {
  /// Metadata for the newly active recoded dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after encoding one string column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncodeResult {
  /// Metadata for the newly active encoded dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after decoding one encode-produced numeric column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodeResult {
  /// Metadata for the newly active decoded dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after joining the active relation with a named table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinResult {
  /// Metadata for the newly active joined dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after appending rows from a named table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppendResult {
  /// Metadata for the newly active combined dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after reshaping the active dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReshapeResult {
  /// Metadata for the newly active reshaped dataset.
  pub dataset: DatasetInfo,
}

/// A normalized named value-label set owned by the active session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueLabelSet {
  /// The set name.
  pub name: String,
  /// Values and their display labels in deterministic order.
  pub mappings: Vec<(LabelValue, String)>,
}

/// Session-local variable and value-label metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelMetadata {
  /// Variable names and their display labels.
  pub variable_labels: Vec<(String, String)>,
  /// Named value-label sets.
  pub value_sets: Vec<ValueLabelSet>,
  /// Variable names and their attached value-label set names.
  pub attachments: Vec<(String, String)>,
}

impl LabelMetadata {
  pub fn is_empty(&self) -> bool {
    self.variable_labels.is_empty() && self.value_sets.is_empty() && self.attachments.is_empty()
  }
}

/// The metadata mutation represented by a successful `label` result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelResultAction {
  /// A variable display label was set or cleared.
  Variable,
  /// A named value-label set was defined or replaced.
  Define,
  /// A value-label set was attached or cleared.
  Values,
  /// Label metadata was listed.
  List,
  /// Named value-label sets were dropped.
  Drop,
}

/// The owned result returned by a successful session-local `label` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelResult {
  /// The label action that completed.
  pub action: LabelResultAction,
  /// A deterministic human-readable completion message.
  pub message: String,
  /// The resulting metadata, or `None` when the session has no labels.
  pub metadata: Option<LabelMetadata>,
}

/// The owned result returned by a bounded one- or two-way frequency table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabulateResult {
  /// Human-readable table headers in output order.
  pub headers: Vec<String>,
  /// Owned table rows in deterministic category order.
  pub rows: Vec<Vec<CellValue>>,
}

/// The owned result returned by a bounded grouped read-only request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ByResult {
  /// Group and aggregate headers in output order.
  pub headers: Vec<String>,
  /// Owned grouped rows in deterministic group order.
  pub rows: Vec<Vec<CellValue>>,
}

/// The owned result returned after replacing the active relation with a
/// grouped aggregate relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollapseResult {
  /// Metadata for the newly active collapsed dataset.
  pub dataset: DatasetInfo,
}

/// The owned result returned after writing the active dataset to Parquet or Stata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveResult {
  /// The output path requested by the caller.
  pub path: PathBuf,
  /// Output-oriented metadata for the dataset that was written.
  pub dataset: DatasetInfo,
}

/// The owned result returned after writing the active dataset to CSV.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportResult {
  /// The output path requested by the caller.
  pub path: PathBuf,
  /// Output-oriented metadata for the dataset that was written.
  pub dataset: DatasetInfo,
}

/// Candidate-row selection for one scatter or overlaid line series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlotSeriesSummary {
  pub variable: String,
  pub point_count: usize,
  /// Rows without a complete finite x/series pair, not an estimation exclusion.
  pub omitted_rows: usize,
}

/// Metadata returned only after a complete generated SVG is published.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlotArtifactResult {
  pub path: PathBuf,
  pub format: String,
  pub width: u32,
  pub height: u32,
  pub candidate_rows: usize,
  pub x_variable: String,
  pub scatter: PlotSeriesSummary,
  pub lines: Vec<PlotSeriesSummary>,
  pub jitter_y: f64,
  pub jitter_convention: String,
  /// Numeric coordinates are float64, not lossless wide-integer/decimal IDs.
  pub coordinate_precision: String,
}

/// A DuckDB category rendered as VARCHAR after grouping by its native value.
/// Only a SQL NULL category has no value. Labels are unique in display order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarCategory {
  pub value: Option<String>,
  pub label: String,
  pub count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarPlotResult {
  pub path: PathBuf,
  pub format: String,
  pub width: u32,
  pub height: u32,
  pub variable: String,
  pub variable_label: String,
  pub include_missing: bool,
  pub candidate_rows: u64,
  pub plotted_rows: u64,
  pub omitted_rows: u64,
  pub categories: Vec<BarCategory>,
}

/// Published chain diagnostics. Each panel uses one fitted parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BayesPlotResult {
  pub path: PathBuf,
  pub format: String,
  pub kind: crate::BayesPlotKind,
  pub width: u32,
  pub height: u32,
  pub command_name: String,
  pub outcome: String,
  pub parameters: Vec<String>,
  pub chains: usize,
  pub draws: usize,
  pub thin: usize,
  pub seed: u64,
  pub bins: Option<usize>,
  pub max_lag: Option<usize>,
  pub constant_chain_count: usize,
}

/// Published SVG with independently selected lines and no scatter series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinePlotResult {
  pub path: PathBuf,
  pub format: String,
  pub width: u32,
  pub height: u32,
  pub candidate_rows: usize,
  pub x_variable: String,
  pub lines: Vec<PlotSeriesSummary>,
  pub coordinate_precision: String,
}

/// Left-closed bin with an exclusive upper edge except at the final bin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistogramBinResult {
  pub lower: f64,
  pub upper: f64,
  pub count: usize,
  pub density: f64,
}

/// The numeric sample and bins represented by a published histogram SVG.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistogramArtifactResult {
  pub path: PathBuf,
  pub format: String,
  pub width: u32,
  pub height: u32,
  pub variable: String,
  pub candidate_rows: usize,
  pub finite_rows: usize,
  pub omitted_rows: usize,
  /// When true the SVG uses probability density as the vertical scale.
  pub density: bool,
  pub bins: Vec<HistogramBinResult>,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub discrete: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub kernel_density: Option<KernelDensityResult>,
}

/// Joint quantile slope analysis and its atomically published SVG.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantileSlopePlotResult {
  /// Pointwise estimates, uncertainty convention and retained-sample provenance.
  pub analysis: tabdat_stats::QuantileSlopeBandResult,
  /// Destination of the fully published SVG.
  pub path: PathBuf,
  /// Published format; currently `svg`.
  pub format: String,
  /// Width of the rendered artifact in SVG user units.
  pub width: u32,
  /// Height of the rendered artifact in SVG user units.
  pub height: u32,
}

/// An owned scalar value in a bounded dataset preview.
///
/// Values are copied out of DuckDB before the result leaves the runtime so a
/// caller never depends on a backend row or connection lifetime.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum CellValue {
  /// An SQL NULL value.
  Null,
  /// A boolean value.
  Boolean(bool),
  /// A signed integer value, widened without loss of precision.
  SignedInteger(#[serde(with = "crate::wire::signed_decimal")] i128),
  /// An unsigned integer value, widened without loss of precision.
  UnsignedInteger(#[serde(with = "crate::wire::unsigned_decimal")] u128),
  /// A floating-point value.
  Float(#[serde(with = "crate::wire::float_text")] f64),
  /// A decimal value with its declared width, scale, and scaled payload.
  Decimal {
    width: u8,
    scale: u8,
    #[serde(with = "crate::wire::signed_decimal")]
    value: i128,
  },
  /// A UTF-8 text value.
  Text(String),
  /// An owned binary value.
  Bytes(Vec<u8>),
}

/// The owned result returned by a bounded preview request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewResult {
  /// Column names in the active relation's schema order.
  pub columns: Vec<String>,
  /// Rows in relation insertion order, limited to the requested preview.
  pub rows: Vec<Vec<CellValue>>,
}

/// The owned result returned after executing a .td script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunResult {
  /// The resolved path of the executed script.
  pub path: PathBuf,
  /// Total count of successfully executed commands in the script and nested scripts.
  pub executed_commands: usize,
}

/// The owned result returned by a direct `sql <query>` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableResult {
  /// Column headers in query projection order.
  pub headers: Vec<String>,
  /// Owned table rows in deterministic query result order.
  pub rows: Vec<Vec<CellValue>>,
}

/// The owned result returned by `sql <query> into <table>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlCreateResult {
  /// The destination named table name.
  pub table_name: String,
  /// Metadata for the newly created and activated relation.
  pub dataset: DatasetInfo,
}

/// The owned result returned after activating a registered named table with `use <table>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivateResult {
  /// The activated table name.
  pub table_name: String,
  /// Metadata for the activated relation.
  pub dataset: DatasetInfo,
}

/// Original wire name for no-constant, all-endogenous clustered fits.
pub type ClusterGmmFit = LinearGmmFit;

/// Retained linear IV GMM design and complete-sample provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearGmmFit {
  pub outcome: String,
  /// Excluded instruments, in declaration order.
  pub instruments: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub exogenous: Vec<String>,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub include_intercept: bool,
  pub cluster_variable: Option<String>,
  pub sample: tabdat_stats::EstimationSample,
  pub result: tabdat_stats::LinearGmmResult,
}

impl LinearGmmFit {
  pub fn predictors(&self) -> &[String] {
    &self.result.parameter_names[usize::from(self.include_intercept)..]
  }

  pub fn endogenous(&self) -> &[String] {
    &self.predictors()[self.exogenous.len()..]
  }

  pub fn instrument_names(&self) -> Vec<String> {
    self
      .include_intercept
      .then(|| "intercept".to_owned())
      .into_iter()
      .chain(self.exogenous.iter().cloned())
      .chain(self.instruments.iter().cloned())
      .collect()
  }

  /// Report the minimized objective, without recomputing the weight at the
  /// final residuals. There is no test in an exactly identified design.
  pub fn hansen_j(&self) -> Option<HansenJResult> {
    let parameter_count = self.result.parameter_names.len();
    let instrument_count = self.instrument_names().len();
    Some(HansenJResult {
      statistic: self.result.fixed_j?,
      p_value: self.result.fixed_j_p_value?,
      degrees_of_freedom: instrument_count.checked_sub(parameter_count)?,
      observation_count: self.sample.retained_count(),
      parameter_count,
      instrument_count,
      cluster_variable: self.cluster_variable.clone(),
      cluster_count: self
        .cluster_variable
        .as_ref()
        .map(|_| self.result.cluster_count),
    })
  }
}

/// Both covariance conventions evaluate the same two-step coefficient vector.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GmmComparisonTerm {
  pub term: String,
  pub estimate: f64,
  pub fixed_weight_standard_error: f64,
  pub author_updated_standard_error: f64,
}

/// Retained-sample comparison for the Chapter 22 panel specification.
/// Only the fixed-weight objective is minimized by the reported estimate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GmmComparisonResult {
  pub outcome: String,
  pub cluster_variable: String,
  pub cluster_count: usize,
  pub observation_count: usize,
  pub instrument_count: usize,
  pub coefficients: Vec<GmmComparisonTerm>,
  /// Structural RSS divided by N minus the number of parameters, then rooted.
  pub root_mse: f64,
  pub overidentification_df: usize,
  pub fixed_weight_j: Option<f64>,
  pub fixed_weight_j_p_value: Option<f64>,
  pub author_updated_j: Option<f64>,
  pub author_updated_j_p_value: Option<f64>,
  pub coefficient_table: Option<DatasetInfo>,
}

/// Asymptotic chi-square test of excess moment restrictions after linear IV GMM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HansenJResult {
  pub statistic: f64,
  pub p_value: f64,
  pub degrees_of_freedom: usize,
  pub observation_count: usize,
  pub parameter_count: usize,
  pub instrument_count: usize,
  pub cluster_variable: Option<String>,
  pub cluster_count: Option<usize>,
}

/// One retained first-difference equation, in original source-row order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferenceGmmEquation {
  pub source_row: usize,
  pub unit: String,
  pub time: i64,
  pub response_difference: f64,
  pub design: Vec<f64>,
  pub instruments: Vec<f64>,
  pub fitted_difference: f64,
  pub residual: f64,
}

/// Aalen–Johansen estimates and complete-case sample counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompetingIncidenceReport {
  pub time_variable: String,
  pub cause_variable: String,
  pub candidate_rows: usize,
  pub retained_rows: usize,
  #[serde(flatten)]
  pub fit: tabdat_stats::CompetingIncidence,
}

/// Hausman–Taylor fit with the source model and exact panel keys.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HausmanTaylorReport {
  pub outcome: String,
  pub id_variable: String,
  pub time_variable: String,
  #[serde(flatten)]
  pub fit: tabdat_stats::HausmanTaylorResult,
}

/// One retained level equation in a stacked dynamic-panel fit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemGmmLevelEquation {
  pub source_row: usize,
  pub unit: String,
  pub time: i64,
  pub response_level: f64,
  pub design: Vec<f64>,
  pub instruments: Vec<f64>,
  pub fitted_level: f64,
  pub residual: f64,
}

/// Dynamic-panel GMM estimate and its retained equation design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferenceGmmReport {
  pub outcome: String,
  pub id_variable: String,
  pub time_variable: String,
  pub candidate_rows: usize,
  pub retained_units: usize,
  pub lag_depth: i64,
  pub predictors: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub predetermined_predictors: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub endogenous_predictors: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub time_effect_periods: Vec<i64>,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub system: bool,
  pub two_step: bool,
  pub covariance_method: String,
  pub coefficients: Vec<tabdat_stats::CoefficientEstimate>,
  pub covariance: Vec<Vec<f64>>,
  pub one_step_coefficients: Vec<f64>,
  pub instrument_names: Vec<String>,
  pub overidentification: Option<tabdat_stats::DifferenceGmmOverid>,
  #[serde(default)]
  pub serial_correlation: Vec<tabdat_stats::DifferenceGmmSerialTest>,
  pub equations: Vec<DifferenceGmmEquation>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub level_equations: Vec<SystemGmmLevelEquation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferenceGmmOveridReport {
  pub method: String,
  pub test: tabdat_stats::DifferenceGmmOverid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DifferenceGmmSerialReport {
  pub outcome: String,
  pub two_step: bool,
  pub covariance_method: String,
  pub tests: Vec<tabdat_stats::DifferenceGmmSerialTest>,
}

/// The typed result of executing a linear regression command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegressionResult {
  /// Outcome (dependent) variable name.
  pub outcome: String,
  /// Ordered predictor variable names.
  pub predictors: Vec<String>,
  /// Estimator type (for example, "ols", "wls", "gls", or "2sls").
  pub estimator: String,
  /// Covariance description (e.g. "nonrobust", "robust", "cluster(<var>)").
  pub covariance: String,
  /// Number of observations in the estimation sample.
  pub observation_count: usize,
  /// Whether an intercept was included.
  pub include_intercept: bool,
  /// R-squared goodness of fit (if computed).
  pub r_squared: Option<f64>,
  /// Adjusted R-squared (if computed).
  pub adjusted_r_squared: Option<f64>,
  /// Root mean squared error (if computed).
  pub root_mse: Option<f64>,
  /// Estimated coefficients and inference.
  pub coefficients: Vec<tabdat_stats::CoefficientEstimate>,
  /// Ordered design terms; empty for legacy continuous-only results.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub design_terms: Vec<LinearDesignTerm>,
  /// Conventional excluded-instrument first-stage tests for IV fits.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub first_stage: Option<Vec<tabdat_stats::FirstStageDiagnostic>>,
  /// Underlying linear coefficient, covariance, fit-statistics, and sample payload.
  pub least_squares: tabdat_stats::LeastSquaresResult,
}

impl RegressionResult {
  /// Gaussian working-density log likelihood using ML variance RSS/N, not the
  /// residual-df variance used for coefficient covariance. This is descriptive,
  /// not a Bernoulli likelihood or robust/cross-family LR test. Weighted and IV
  /// conventions are deliberately not reported; zero/nonfinite variance is null.
  pub fn gaussian_working_log_likelihood(&self) -> Option<f64> {
    if self.estimator != "ols"
      || self
        .least_squares
        .sample
        .as_ref()
        .is_some_and(|sample| sample.weights.is_some())
    {
      return None;
    }
    self
      .least_squares
      .fit_statistics
      .log_likelihood
      .filter(|value| value.is_finite())
  }
}

/// The owned result of estimating one affine combination of regression coefficients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LincomResult {
  /// Human-readable form of the requested expression.
  pub label: String,
  /// Estimated combination, including any coefficient-independent constant.
  pub estimate: f64,
  /// Covariance-based standard error.
  pub standard_error: f64,
  /// Student-t or standard-normal statistic against a zero combination, or NaN for zero SE.
  pub statistic: f64,
  /// Two-sided fit-appropriate p-value, or NaN for zero standard error.
  pub p_value: f64,
  /// Lower endpoint of the 95% confidence interval.
  pub ci_lower: f64,
  /// Upper endpoint of the 95% confidence interval.
  pub ci_upper: f64,
  /// Confidence level in percent.
  pub ci_level: f64,
  /// Reference degrees of freedom for t inference, absent for normal inference.
  pub df_residual: Option<usize>,
  /// Survey design degrees of freedom (PSUs minus strata) before joint adjustment.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub design_df: Option<usize>,
}

/// The owned result returned after testing linear restrictions on a fitted model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
  /// Formatted restrictions in their requested order.
  pub constraints: Vec<String>,
  /// Wald F statistic or chi-square statistic for the tested restrictions.
  pub statistic: f64,
  /// Upper-tail probability for the selected reference distribution.
  pub p_value: f64,
  /// Numerator degrees of freedom (the number of restrictions).
  pub df: usize,
  /// Denominator degrees of freedom for an F test, if available.
  pub df_residual: Option<usize>,
  /// Survey design degrees of freedom (PSUs minus strata) before joint adjustment.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub design_df: Option<usize>,
  /// Whether `statistic` follows a chi-square rather than F distribution.
  pub is_chi2: bool,
}

/// Descriptive statistics for one sample reported by `ttest`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TtestGroupStats {
  /// Variable name or group label represented by this sample.
  pub name: String,
  /// Group observation count, or the oracle's residual-df count for an independent difference.
  pub observations: usize,
  /// Arithmetic mean.
  pub mean: f64,
  /// Sample standard error.
  pub standard_error: f64,
  /// Unbiased sample standard deviation; NaN for an independent-sample difference.
  pub standard_deviation: f64,
  /// Lower endpoint of the two-sided 95% Student-t confidence interval.
  pub ci_lower: f64,
  /// Upper endpoint of the two-sided 95% Student-t confidence interval.
  pub ci_upper: f64,
}

/// The owned result of a one-sample, paired, pooled, or Welch `ttest` command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TtestResult {
  /// First tested variable.
  pub varname1: String,
  /// Second tested variable for a paired test.
  pub varname2: Option<String>,
  /// Grouping variable for an independent-sample test.
  pub by_variable: Option<String>,
  /// Whether the command tested paired observations.
  pub is_paired: bool,
  /// Whether the independent-sample test used Welch's unequal-variance method.
  pub is_welch: bool,
  /// Null mean for a one-sample test; zero for paired and independent tests.
  pub null_value: f64,
  /// Summary for the first sample or lexically first group.
  pub group1_stats: TtestGroupStats,
  /// Summary for the second sample or lexically second group, when present.
  pub group2_stats: Option<TtestGroupStats>,
  /// Combined summary for independent-sample tests.
  pub combined_stats: Option<TtestGroupStats>,
  /// Summary of the tested sample mean or mean difference.
  pub difference_stats: TtestGroupStats,
  /// Student t statistic, or NaN when the standard error is zero or undefined.
  pub t_statistic: f64,
  /// Reference-distribution degrees of freedom.
  pub degrees_of_freedom: f64,
  /// Lower-tail probability under the reference Student-t distribution.
  pub p_left: f64,
  /// Two-sided probability under the reference Student-t distribution.
  pub p_two: f64,
  /// Upper-tail probability under the reference Student-t distribution.
  pub p_right: f64,
}

/// The owned result returned after adding fitted values or residuals to the active dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictionResult {
  /// Metadata for the newly active dataset with the appended prediction column.
  pub dataset: DatasetInfo,
}

/// Fixed knots and column order for an explicit restricted cubic design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MksplineResult {
  pub dataset: DatasetInfo,
  pub source: String,
  pub generated: Vec<String>,
  pub knots: Vec<f64>,
  pub finite_rows: u64,
  pub missing_rows: u64,
  pub below_first: u64,
  pub above_last: u64,
}

/// Training sample and counts over the independently selected evaluation rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LpolyResult {
  pub dataset: DatasetInfo,
  pub command: crate::LpolyCommand,
  pub bandwidth: f64,
  pub sample: tabdat_stats::EstimationSample,
  pub evaluation_rows: usize,
  pub fitted_rows: usize,
  pub se_rows: usize,
  pub empty_windows: usize,
  pub singular_windows: usize,
  pub min_neighbors: usize,
  pub max_neighbors: usize,
}

/// Current-row smoother provenance; values live in the appended dataset column.
/// No inferential model is installed and any prior estimation state is unchanged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LowessResult {
  /// Optional lower and upper pointwise sensitivity columns in that order.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tie_bounds: Option<[String; 2]>,
  pub dataset: DatasetInfo,
  pub outcome: String,
  pub predictor: String,
  pub target_variable: String,
  pub bandwidth: f64,
  pub sample: tabdat_stats::EstimationSample,
  pub half_window: usize,
  pub local_constant_windows: usize,
}

/// Distributional plug-in frequencies on the original retained count sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountProbabilityResult {
  pub outcome: String,
  pub distribution: tabdat_stats::CountProbabilityLaw,
  pub sample: Option<tabdat_stats::EstimationSample>,
  pub table: tabdat_stats::CountProbabilityTable,
}

/// Score-adjusted grouped NB2 count goodness-of-fit test on a retained sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CountGoodnessOfFitResult {
  pub outcome: String,
  pub sample: Option<tabdat_stats::EstimationSample>,
  pub test: tabdat_stats::CountGoodnessOfFitResult,
}

/// Quantile-grouped binary Hosmer–Lemeshow test on a retained estimation sample.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryGoodnessOfFitResult {
  pub model: tabdat_stats::BinaryModel,
  pub outcome: String,
  pub sample: Option<tabdat_stats::EstimationSample>,
  pub test: tabdat_stats::BinaryHosmerLemeshowResult,
}

/// Descriptive retained-sample classification table after logit or probit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BinaryClassificationReport {
  pub model: tabdat_stats::BinaryModel,
  pub outcome: String,
  pub sample: Option<tabdat_stats::EstimationSample>,
  pub metrics: tabdat_stats::BinaryClassificationMetrics,
}

/// Point-only bounded binary maximum-score fit and retained sample provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaximumScoreFit {
  pub outcome: String,
  pub predictor: String,
  pub sample: tabdat_stats::EstimationSample,
  pub result: tabdat_stats::MaximumScoreResult,
}

/// Results currently exposed by the bounded runtime slice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum ExecutionResult {
  GaussianImputation(GaussianImputationResult),
  EstimateStore(crate::EstimateStoreResult),
  EstimateTable(crate::EstimateTableResult),
  EstimateDrop(crate::EstimateDropResult),
  /// A successfully loaded dataset.
  Load(LoadResult),
  /// The metadata for the currently active dataset.
  Describe(DescribeResult),
  /// The row count for the currently active dataset.
  Count(CountResult),
  /// Metadata-only current data and retained linear-fit inspection.
  Status(StatusResult),
  /// Descriptive statistics for selected numeric columns.
  HetTest(HetTestResult),
  SkTest(SkTestResult),
  Condition(ConditionResult),
  Correlate(CorrelateResult),
  Summarize(SummarizeResult),
  SummarizeDetail(SummarizeDetailResult),
  PsBalance(Box<PsBalanceResult>),
  PsMatch(Box<PsMatchResult>),
  PsMatchBootstrap(Box<PsMatchBootstrapResult>),
  /// Overall, between-panel, and within-panel descriptive statistics.
  XtSum(XtSumResult),
  Panel(PanelResult),
  Svyset(Box<crate::SvysetResult>),
  Stset(Box<crate::StsetResult>),
  StsList(Box<crate::StsListResult>),
  StsGraph(Box<crate::StsGraphResult>),
  StsTest(Box<crate::StsTestResult>),
  Stsum(Box<crate::StsumResult>),
  Stdescribe(Box<crate::StdescribeResult>),
  StsGenerate(Box<crate::StsGenerateResult>),
  Svy(Box<crate::SvyResult>),
  SurveyRegression(Box<crate::SurveyRegressionResult>),
  Sureg(Box<crate::SuregResult>),
  Reg3(Box<crate::Reg3Result>),
  XtData(XtDataResult),
  BayesLinear(Box<tabdat_stats::BayesianRidgeResult>),
  Regularized(Box<tabdat_stats::RegularizedResult>),
  RegularizedCv {
    result: Box<tabdat_stats::RegularizedCvResult>,
    report_path: PathBuf,
  },
  BayesMcmc(Box<tabdat_stats::BayesMcmcResult>),
  BayesLincom(Box<tabdat_stats::BayesContrast>),
  PosteriorDrawsSaved {
    path: PathBuf,
    complete_observations: usize,
    chains: usize,
    draws: usize,
  },
  Dml(Box<tabdat_stats::DmlResult>),
  DrDid(Box<tabdat_stats::DrDidResult>),
  Did(Box<tabdat_stats::DidResult>),
  PanelLogit(Box<tabdat_stats::PanelLogitResult>),
  /// Explicit-key panel structure and participation pattern counts.
  XtDes(XtDesResult),
  /// Profiles selected columns in the active dataset.
  Codebook(CodebookResult),
  /// Reports SQL-NULL missingness for selected columns.
  Missing(MissingResult),
  /// Reports duplicate groups for selected key columns.
  Duplicates(DuplicatesResult),
  /// Asserts key uniqueness for selected variables.
  Isid(IsidResult),
  /// Computes a reproducibility fingerprint for the active relation.
  Datasignature(DatasignatureResult),
  /// Checks a typed boolean expression across every active row.
  Assert(AssertResult),
  /// Appends a generated numeric column to the active dataset.
  Generate(GenerateResult),
  /// Appends a nonrobust centred-rank current-row smoother, not an inference model.
  Lowess(Box<LowessResult>),
  Lpoly(Box<LpolyResult>),
  /// Published columns from a fixed restricted cubic basis.
  Mkspline(Box<MksplineResult>),
  /// Replaces values in an existing column in the active dataset.
  Replace(ReplaceResult),
  /// Renames one column in the active dataset.
  Rename(RenameResult),
  /// Stably sorts active rows by ascending columns.
  Sort(SortResult),
  /// Stably sorts active rows by explicitly directed columns.
  Gsort(GsortResult),
  /// Recodes values or ranges in selected active columns.
  Recode(RecodeResult),
  /// Encodes one string column into a new integer-coded column.
  Encode(EncodeResult),
  /// Decodes one encode-produced numeric column into a new string column.
  Decode(DecodeResult),
  /// Manages session-local variable and value-label metadata.
  Label(LabelResult),
  /// Reports a bounded one- or two-way frequency table.
  Tabulate(TabulateResult),
  /// Reports a bounded grouped read-only table.
  By(ByResult),
  /// Replaces the active relation with a bounded grouped aggregate relation.
  Collapse(CollapseResult),
  /// Writes the active relation to a Parquet or Stata file without changing state.
  Save(SaveResult),
  /// Writes the active relation to a CSV file without changing state.
  Export(ExportResult),
  /// Publishes a generated SVG without changing data, labels or estimation state.
  Plot(PlotArtifactResult),
  LinePlot(LinePlotResult),
  Histogram(HistogramArtifactResult),
  BayesPlot(BayesPlotResult),
  BarPlot(BarPlotResult),
  /// Fits and publishes pointwise quantile-slope bands without changing state.
  QuantileSlopePlot(Box<QuantileSlopePlotResult>),
  /// Projects an explicit ordered set of columns in the active dataset.
  Keep(KeepResult),
  /// Removes an explicit set of columns from the active dataset.
  Drop(DropResult),
  /// Projects an explicit ordered set of columns in the active dataset.
  Select(SelectResult),
  /// The requested prefix of rows from the currently active dataset.
  Head(PreviewResult),
  /// The requested suffix of rows from the currently active dataset.
  Tail(PreviewResult),
  /// The result of executing a script file.
  Run(RunResult),
  /// The result of executing a direct SQL query.
  Table(TableResult),
  /// The result of creating a named table from a SQL query.
  SqlCreate(SqlCreateResult),
  /// The result of activating a registered named table.
  Activate(ActivateResult),
  /// Replaces the active relation with a joined dataset from a named table.
  Join(JoinResult),
  /// Replaces the active relation with an appended dataset from a named table.
  Append(AppendResult),
  /// Replaces the active relation with a reshaped dataset.
  Reshape(ReshapeResult),
  /// The result of executing a linear regression command.
  Regression(Box<RegressionResult>),
  /// Conditional likelihood with known Gaussian error in a uniform predictor.
  Fractional(Box<tabdat_stats::FractionalResult>),
  EivLogit(Box<tabdat_stats::EivLogitResult>),
  /// Linear two-stage control function estimates and joint covariance.
  IvProbit(Box<tabdat_stats::IvProbitResult>),
  ControlFunction(Box<tabdat_stats::ControlFunctionResult>),
  /// Equal-unit between fit with source positions and keyed unit means.
  BetweenEffects(Box<crate::BetweenEffectsState>),
  /// One-way within FE with unit centers and slope-only covariance/inference.
  FixedEffects(Box<crate::FixedEffectsState>),
  RandomEffects(Box<crate::RandomEffectsState>),
  HausmanTaylor(Box<HausmanTaylorReport>),
  /// Converged model-based binary logit maximum likelihood fit.
  Logit(Box<tabdat_stats::BinaryLogitResult>),
  /// Conditional-on-retained-X continuous average partial effects and delta inference.
  LogitMarginalEffects(tabdat_stats::LogitMarginalEffects),
  /// Average fitted probability change for a retained 0/1 predictor.
  BinaryDiscreteChange(Box<tabdat_stats::BinaryDiscreteChange>),
  /// Retained-sample probability contrasts for one fitted categorical term.
  BinaryFactorContrasts(Box<tabdat_stats::BinaryFactorContrasts>),
  /// Converged model-based binary probit maximum likelihood fit.
  Probit(Box<tabdat_stats::BinaryMleResult>),
  /// Bounded one-predictor maximum-score estimate and classification, without inference.
  MaximumScore(Box<MaximumScoreFit>),
  /// Probit conditional-on-retained-X average partial effects and delta inference.
  ProbitMarginalEffects(Box<tabdat_stats::LogitMarginalEffects>),
  MultinomialLogit(Box<tabdat_stats::MultinomialLogitResult>),
  OrdinalLogit(Box<tabdat_stats::OrdinalLogitResult>),
  OrdinalLogitMarginalEffects(Box<tabdat_stats::OrdinalLogitMarginalEffects>),
  ProportionalOddsTest(Box<tabdat_stats::ProportionalOddsTest>),
  CoxPhTest(Box<tabdat_stats::CoxPhTest>),
  ConditionalLogit(Box<tabdat_stats::ConditionalLogitResult>),
  ConditionalLogitMarginalEffects(Box<tabdat_stats::ConditionalLogitMarginalEffects>),
  NonNormalizedNestedLogit(Box<tabdat_stats::NonNormalizedNestedLogitResult>),
  NormalizedCommonNestedLogit(Box<tabdat_stats::NormalizedCommonNestedLogitResult>),
  MultinomialMarginalEffects(Box<tabdat_stats::MultinomialMarginalEffects>),
  MultinomialEffectsAtMeans(Box<tabdat_stats::MultinomialEffectsAtMeans>),
  MultinomialIia(Box<tabdat_stats::MultinomialIiaTest>),
  Exponential(Box<tabdat_stats::ExponentialResult>),
  /// Entry-zero Weibull PH fit with full beta/lnshape joint inference.
  Weibull(Box<tabdat_stats::WeibullResult>),
  /// Entry-zero Gompertz PH fit with full beta/natural-gamma joint inference.
  Gompertz(Box<tabdat_stats::GompertzResult>),
  /// Cox/Breslow fit with retained failure knots for current-time prediction.
  Cox(Box<tabdat_stats::CoxResult>),
  CompetingIncidence(Box<CompetingIncidenceReport>),
  ClusterGmm(Box<ClusterGmmFit>),
  LinearGmm(Box<LinearGmmFit>),
  HansenJ(HansenJResult),
  GmmComparison(GmmComparisonResult),
  DifferenceGmm(Box<DifferenceGmmReport>),
  DifferenceGmmOverid(DifferenceGmmOveridReport),
  DifferenceGmmSerialCorrelation(DifferenceGmmSerialReport),
  /// Explicit-formula NLS with working/HC1 Gauss–Newton covariance and approximate t inference.
  Nl(Box<tabdat_stats::NlsResult>),
  /// Lower-censored IID Gaussian fit with full beta/lnsigma observed covariance.
  Tobit(Box<tabdat_stats::TobitResult>),
  TruncatedGaussian(Box<tabdat_stats::TruncatedGaussianResult>),
  TruncatedGaussianMarginalEffects(Box<tabdat_stats::TruncatedGaussianMarginalEffects>),
  TobitMarginalEffects(Box<tabdat_stats::TobitMarginalEffects>),
  HeckmanTwoStep(Box<tabdat_stats::HeckmanTwoStepResult>),
  /// Joint IID Gaussian sample-selection maximum likelihood and inference.
  HeckmanMl(Box<tabdat_stats::HeckmanMlResult>),
  /// Log-link Poisson ML or independent-row robust QMLE fit and diagnostics.
  Poisson(Box<PoissonResult>),
  /// Retained-Poisson one-sided NB1 or NB2 variance-direction score test.
  PoissonOverdispersionScoreTest(Box<PoissonOverdispersionScoreTest>),
  /// Model-based conditional Poisson FE, including explicit zero-total exclusions.
  ConditionalPoisson(Box<tabdat_stats::ConditionalPoissonResult>),
  GammaPoisson(Box<tabdat_stats::GammaPoissonResult>),
  NormalPoisson(Box<tabdat_stats::NormalPoissonResult>),
  /// Gaussian exchangeable GEE with both working and unit-sandwich inference.
  GaussianGee(Box<tabdat_stats::GaussianGeeResult>),
  /// Owned independent Gaussian log-link GEE with both covariance choices.
  GaussianLogGee(Box<tabdat_stats::GaussianLogGeeResult>),
  /// Balanced Gaussian unstructured GEE with working and unit-sandwich inference.
  GaussianGeeUnstructured(Box<tabdat_stats::UnstructuredGaussianGeeResult>),
  GaussianGeeAr1(Box<tabdat_stats::Ar1GaussianGeeResult>),
  PoissonGee(Box<tabdat_stats::PoissonGeeResult>),
  /// Continuous retained-X derivatives with selected-covariance delta inference.
  PoissonMarginalEffects(Box<PoissonMarginalEffects>),
  /// NB2 ML/independent-row robust fit with joint log-dispersion covariance.
  Nbreg(Box<Nb2Result>),
  /// Joint count, positive participation and optional log dispersion.
  Hurdle(Box<tabdat_stats::TwoPartCountResult>),
  /// ZIP or ZINB2 with joint estimates in count, inflation and dispersion order.
  ZeroInflated(Box<tabdat_stats::ZeroInflatedResult>),
  /// Retained-X continuous effects using the full joint selected covariance.
  NbregMarginalEffects(Box<Nb2MarginalEffects>),
  /// Descriptive observed/fitted count probabilities; no test or uncertainty.
  CountProbabilities(Box<CountProbabilityResult>),
  /// Score-adjusted NB2 grouped frequency goodness-of-fit test.
  CountGoodnessOfFit(Box<CountGoodnessOfFitResult>),
  /// Quantile-grouped binary Hosmer–Lemeshow calibration test.
  BinaryGoodnessOfFit(Box<BinaryGoodnessOfFitResult>),
  /// Descriptive binary classification metrics at a retained-fit probability cutoff.
  BinaryClassification(Box<BinaryClassificationReport>),
  /// The result of appending fitted values, probabilities or residuals.
  Prediction(PredictionResult),
  /// The result of estimating an affine linear combination of regression coefficients.
  Lincom(LincomResult),
  HazardContrast(Box<tabdat_stats::HazardContrast>),
  /// The result of testing linear restrictions on regression coefficients.
  Test(TestResult),
  /// Relevance of the excluded instruments on the retained 2SLS sample.
  FirstStage(Box<tabdat_stats::FirstStageReport>),
  /// Homoskedastic joint weak-IV-robust test on a retained IV design.
  AndersonRubin(tabdat_stats::AndersonRubinResult),
  SubsetAndersonRubin(tabdat_stats::SubsetAndersonRubinResult),
  SubsetAndersonRubinConfidenceSet(tabdat_stats::SubsetAndersonRubinConfidenceSet),
  /// HC1/clustered joint AR Wald test, with asymptotic chi-square inference.
  RobustAndersonRubin(tabdat_stats::RobustAndersonRubinResult),
  /// Homoskedastic Sargan N*R² overidentification test on retained 2SLS residuals.
  Sargan(tabdat_stats::SarganResult),
  /// Independent-row heteroskedasticity-robust residualized-instrument score test.
  RobustOveridScore(tabdat_stats::RobustOveridScoreResult),
  /// Joint homoskedastic residual-inclusion F test of endogenous-regressor exogeneity.
  WuHausman(tabdat_stats::WuHausmanResult),
  /// HC1/CR1 joint innovation-inclusion Wald test with asymptotic chi-square inference.
  RobustEndogeneity(tabdat_stats::RobustEndogeneityResult),
  /// Conventional scalar same-sample FE versus RE covariance-difference test.
  ClassicalPanelHausman(tabdat_stats::ClassicalPanelHausmanResult),
  JointPanelHausman(tabdat_stats::JointPanelHausmanResult),
  Quantile(Box<tabdat_stats::QuantileResult>),
  JointQuantile(Box<tabdat_stats::JointQuantileResult>),
  Clad(Box<tabdat_stats::CladResult>),
  Bootstrap(Box<tabdat_stats::BootstrapOlsResult>),
  BootstrapDraws(Box<BootstrapDrawsResult>),
  QuantileBootstrap(Box<tabdat_stats::QuantileBootstrapResult>),
  ClusterBootstrap(Box<tabdat_stats::ClusterBootstrapOlsResult>),
  ClusterPoissonBootstrap(Box<tabdat_stats::ClusterBootstrapPoissonResult>),
  ConditionalPoissonBootstrap(Box<tabdat_stats::ConditionalPoissonBootstrapResult>),
  GammaPoissonBootstrap(Box<tabdat_stats::GammaPoissonBootstrapResult>),
  NormalPoissonBootstrap(Box<tabdat_stats::NormalPoissonBootstrapResult>),
  Ar1GeeBootstrap(Box<tabdat_stats::Ar1GaussianGeeBootstrapResult>),
  /// Complete attempt ledger, including failed point fits, without bootstrap inference.
  PooledPivotStability(Box<tabdat_stats::PooledPivotStabilityResult>),
  ExchangeableGeeBootstrap(Box<tabdat_stats::ExchangeableGaussianGeeBootstrapResult>),
  /// Scalar homoskedastic AR confidence set, including unbounded or empty sets.
  AndersonRubinConfidenceSet(tabdat_stats::AndersonRubinConfidenceSet),
  /// HC1/CR1 scalar AR confidence set for one endogenous regressor and one instrument.
  RobustAndersonRubinConfidenceSet(tabdat_stats::RobustAndersonRubinConfidenceSet),
  /// HC1/CR1 AR confidence set for one endogenous regressor and two to four instruments.
  RobustMultipleInstrumentAndersonRubinConfidenceSet(
    tabdat_stats::RobustMultipleInstrumentAndersonRubinConfidenceSet,
  ),
  /// At-least-nominal projection of a joint homoskedastic AR region.
  ProjectedAndersonRubinConfidenceSet(tabdat_stats::ProjectedArConfidenceSet),
  /// Closed conservative HC1/CR1 projection of a joint robust AR region for
  /// exactly two endogenous coefficients and two excluded instruments.
  RobustProjectedAndersonRubinConfidenceSet(tabdat_stats::RobustProjectedArConfidenceSet),
  /// The result of a two-sided Student t-test over active dataset columns.
  Ttest(Box<TtestResult>),
}

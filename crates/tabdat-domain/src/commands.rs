use serde::{Deserialize, Serialize};
pub use tabdat_stats::MAX_SPLINE_KNOTS;
pub use tabdat_stats::hettest::HetMethod;
pub use tabdat_stats::matching::NearestTies;

mod endogenous_variables_wire {
  use serde::{Deserialize, Deserializer, Serialize, Serializer};

  pub fn serialize<S>(values: &[String], serializer: S) -> Result<S::Ok, S::Error>
  where
    S: Serializer,
  {
    if values.len() == 1 {
      serializer.serialize_str(&values[0])
    } else {
      values.serialize(serializer)
    }
  }

  pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
  where
    D: Deserializer<'de>,
  {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
      One(String),
      Many(Vec<String>),
    }

    Ok(match OneOrMany::deserialize(deserializer)? {
      OneOrMany::One(value) => vec![value],
      OneOrMany::Many(values) => values,
    })
  }
}

/// The syntax-only command forms currently understood by the language layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum Command {
  /// Show general help or the help topic named by `topic`.
  Help { topic: Option<String> },
  /// Show the current session status.
  Status,
  /// Request termination of the interactive session.
  Exit,
  /// Inspect the active dataset schema (execution is deferred).
  Describe,
  /// Inspect environment and capability health (execution is deferred).
  Doctor,
  /// Test constant variance after unweighted OLS.
  HetTest { rhs: bool, method: HetMethod },
  /// Separate marginal skewness and kurtosis tests.
  SkTest {
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    adjust: bool,
  },
  /// Uncentered condition indices of the column-normalized design.
  Condition {
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    include_intercept: bool,
  },
  /// Listwise Pearson correlation or sample covariance in the requested order.
  Correlate {
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    covariance: bool,
  },
  /// Compute descriptive statistics for selected columns.
  Summarize { variables: Vec<String> },
  /// Conditional/option-bearing summary syntax. Bounded predicates and one bare
  /// `detail` flag execute; other option-bearing forms remain uninstalled.
  SummarizeQuery {
    variables: Vec<String>,
    condition: Option<GenerateExpression>,
    options: Vec<SyntaxOption>,
  },
  /// Conditional row selection, with a bounded boolean/null expression runtime;
  /// distinct from column keep/drop operations and parsed function-call support.
  RowFilter {
    action: RowFilterAction,
    condition: GenerateExpression,
  },
  /// Compute a signature for the active dataset in the bounded eager runtime.
  Datasignature,
  /// Profile selected columns.
  Codebook { variables: Vec<String> },
  /// Report explicit-null missingness for selected columns.
  Missing { variables: Vec<String> },
  /// Report duplicate key groups in the bounded eager runtime.
  Duplicates { variables: Vec<String> },
  /// Assert key uniqueness for selected variables in the bounded eager runtime.
  Isid {
    variables: Vec<String>,
    missok: bool,
  },
  /// Validate a boolean predicate against every row in the bounded eager runtime.
  Assert { expression: AssertExpression },
  /// Parse a generated-column expression without executing it.
  Generate {
    /// The target column name.
    variable: String,
    /// The owned expression assigned to the target column.
    expression: GenerateExpression,
  },
  /// Parse a replacement expression without executing it.
  Replace {
    /// The existing target column name.
    variable: String,
    /// The owned expression assigned to the target.
    expression: GenerateExpression,
    /// An optional row predicate retained for a later runtime slice.
    condition: Option<GenerateExpression>,
  },
  /// Keep an explicit ordered set of columns in the bounded eager runtime.
  Keep { variables: Vec<String> },
  /// Drop an explicit set of columns in the bounded eager runtime.
  Drop { variables: Vec<String> },
  /// Keep only listed columns (relation execution is deferred).
  Select { variables: Vec<String> },
  /// Sort active rows by listed columns in the bounded eager runtime.
  Sort { variables: Vec<String> },
  /// Sort active rows by explicitly directed keys in the bounded eager runtime.
  Gsort { keys: Vec<SortKey> },
  /// Recode values or ranges in the bounded eager runtime.
  Recode {
    /// The source variables in parser order.
    variables: Vec<String>,
    /// The ordered recode rules.
    rules: Vec<RecodeRule>,
    /// Whether to append generated columns or replace the source columns.
    target: RecodeTarget,
  },
  /// Encode one string column into a new integer-coded column.
  Encode {
    /// The existing string source column.
    source: String,
    /// The new integer-coded target column.
    generate: String,
    /// An optional value-label set name retained for the later label slice.
    label: Option<String>,
  },
  /// Decode an encode-produced numeric column into its original strings.
  Decode {
    /// The existing numeric source column.
    source: String,
    /// The new string target column.
    generate: String,
  },
  /// Manage bounded session-local variable and value labels.
  Label { command: LabelCommand },
  /// Produce bounded eager frequency tables for one or two variables.
  Tabulate { command: TabulateCommand },
  /// Bounded conditional frequencies; multidimensional/value aggregation forms parse only.
  TabulateQuery {
    command: TabulateCommand,
    condition: Option<GenerateExpression>,
    aggregation: Option<TabulateAggregation>,
  },
  /// Join the active dataset with a named table (execution is deferred).
  Join { command: JoinCommand },
  /// Append rows from a named table (execution is deferred).
  Append { table_name: String },
  /// Reshape the active dataset between long and wide layouts (execution is deferred).
  Reshape { command: ReshapeCommand },
  /// Report, declare or clear the panel keys for the active dataset.
  Panel { command: PanelCommand },
  /// Declare, inspect or clear the current table's probability-sample design.
  Svyset { command: crate::SvysetCommand },
  /// Read-only Taylor-linearized survey summaries.
  Svy { command: crate::SvyCommand },
  /// Probability-weighted regression with Taylor-linearized inference.
  SvyRegress { command: crate::SvyRegressCommand },
  /// Probability-weighted GLM with a fixed survey design.
  SvyGlm {
    command: crate::SvyRegressCommand,
    model: crate::SurveyGlm,
  },
  /// Feasible GLS for a system of linear equations on a common sample.
  Sureg { command: crate::SuregCommand },
  /// Unweighted three-stage least squares on a common instrument set.
  Reg3 { command: crate::Reg3Spec },
  /// Append within or between variables in current row order.
  XtData { command: XtDataCommand },
  /// Check treatment balance on a supplied score.
  PsBalance { command: PsBalanceCommand },
  /// Compare matched outcomes under one supplied-score method.
  PsMatch { command: PsMatchCommand },
  /// Report overall, between-panel, and within-panel descriptive statistics.
  XtSum { command: XtSumCommand },
  /// Describe explicit-key panel structure and participation patterns.
  XtDes { command: XtDesCommand },
  /// Fit a bounded instrumental-variables model (2SLS is executable).
  IvRegress { command: IvRegressCommand },
  /// Read-only seeded IID or whole-cluster pairs-bootstrap OLS report on current complete cases.
  Bootstrap { command: BootstrapCommand },
  /// Publish ordered pairs-bootstrap coefficient draws to a new named table.
  BootstrapDraws {
    command: BootstrapCommand,
    table_name: String,
  },
  /// Read-only IID comparisons with shared assignment-logit refits.
  PsMatchBootstrap { command: PsMatchBootstrapCommand },
  /// Read-only whole-cluster pairs-bootstrap pooled Poisson report.
  PoissonBootstrap { command: PoissonBootstrapCommand },
  /// Read-only whole-group pairs-bootstrap conditional Poisson FE report.
  ConditionalPoissonBootstrap { command: PoissonBootstrapCommand },
  /// Read-only whole-group pairs-bootstrap shared-gamma Poisson RE report.
  GammaPoissonBootstrap { command: PoissonBootstrapCommand },
  /// Read-only whole-group pairs-bootstrap normal-log-effect Poisson RE report.
  NormalPoissonBootstrap { command: PoissonBootstrapCommand },
  /// Whole-entity pairs-bootstrap Gaussian AR(1) report with optional draw table.
  Ar1GeeBootstrap { command: Ar1GeeBootstrapCommand },
  /// Read-only pooled-pivot resampling. Report every status without inference.
  PooledPivotStability {
    command: PooledPivotStabilityCommand,
  },
  /// Whole-entity pairs-bootstrap Gaussian exchangeable GEE report with optional draw table.
  ExchangeableGeeBootstrap {
    command: ExchangeableGeeBootstrapCommand,
  },
  /// Read-only joint IID pairs-bootstrap quantiles, sharing draws across quantiles.
  QuantileBootstrap { command: QuantileBootstrapCommand },
  /// Fit a fixed- or random-effects panel model (execution is deferred).
  XtReg { command: XtRegCommand },
  /// Fit a dynamic-panel Arellano-Bond model (execution is deferred).
  XtAbond { command: XtAbondCommand },
  /// Fit a fixed-effects panel logit model (execution is deferred).
  XtLogit { command: XtLogitCommand },
  /// Fit a locally weighted regression smoother (execution is deferred).
  Lowess { command: LowessCommand },
  /// Evaluate local polynomials at fixed predictor coordinates.
  Lpoly { command: LpolyCommand },
  /// Append a restricted cubic basis at fixed knots without fitting a model.
  Mkspline { command: MksplineCommand },
  /// Fit a common-adoption two-way fixed-effects difference-in-differences model.
  Did { command: DidCommand },
  /// Fit a paired two-period difference-in-differences model.
  DrDid { command: DrDidCommand },
  /// Fit a partial-linear treatment model with cross-fitted Lasso nuisances.
  Dml { command: DmlCommand },
  /// Fit a logit for one noisy measurement of a uniform latent covariate.
  EivLogit { command: EivLogitCommand },
  /// Unweighted fractional response by Bernoulli quasi-ML.
  FracReg { command: FracRegCommand },
  /// Exactly identified joint Gaussian probit with one continuous endogenous regressor.
  IvProbit { command: IvProbitCommand },
  /// Fit an unweighted two-stage linear control function model.
  CfRegress { command: CfRegressCommand },
  /// Compute a linear combination of fitted model parameters.
  Lincom { command: LincomCommand },
  /// Test linear hypotheses after estimation.
  Test { command: TestCommand },
  /// Compute a histogram of a variable (visualization execution is deferred).
  Histogram { command: HistogramCommand },
  /// Save a bounded SVG scatter with optional numeric line overlays.
  Scatter { command: ScatterCommand },
  /// Publish one to four numeric line series with a common x variable.
  Line { command: LineCommand },
  /// Compute a bar chart of a categorical variable (visualization execution is deferred).
  Bar { command: BarCommand },
  /// Diagnostic plot of retained Bayesian MCMC samples.
  BayesPlot { command: BayesPlotCommand },
  /// Run a bounded post-estimation diagnostic (execution is deferred).
  Estat { command: EstatCommand },
  /// Store, compare or drop immutable named fit reports, without restoring fits.
  Estimates { command: crate::EstimatesCommand },
  /// Run a one-sample, paired, or independent two-sample t-test.
  Ttest { command: TtestCommand },
  /// Run a bounded grouped read-only child command.
  By { command: ByCommand },
  /// Replace the active dataset with a bounded grouped aggregate relation.
  Collapse { command: CollapseCommand },
  /// Rename one column in the bounded eager runtime.
  Rename { old_name: String, new_name: String },
  /// Execute a script file (script execution is deferred).
  Run { path: String },
  /// Change a runtime setting (configuration execution is deferred).
  Set { name: SettingName, value: String },
  /// Persist the active dataset to a path (filesystem execution is deferred).
  Save { path: String, replace: bool },
  /// Export the active dataset to a path (filesystem execution is deferred).
  Export { path: String, replace: bool },
  /// Select a dataset source and loading options (execution is deferred).
  Use {
    source: DataSource,
    execution_mode: ExecutionMode,
    lazy_engine: Option<LazyEngine>,
    delimiter: Option<String>,
    has_header: Option<bool>,
  },
  /// Count rows in the active dataset.
  Count,
  /// Count TRUE predicate rows without changing the active dataset.
  CountQuery { condition: GenerateExpression },
  /// Preview the first `limit` rows of the active dataset.
  Head { limit: RowLimit },
  /// Preview the last `limit` rows of the active dataset.
  Tail { limit: RowLimit },
  /// Execute a SQL query (execution is deferred).
  Sql { command: SqlCommand },
  /// Fit a linear regression model (execution is deferred).
  Regress { command: RegressCommand },
  /// Fit a linear model on TRUE predicate rows, retaining original sample indices.
  RegressQuery {
    command: RegressCommand,
    condition: GenerateExpression,
  },
  /// Fit a logistic regression model (execution is deferred).
  Logit { command: LogitCommand },
  /// Fit a probit regression model (execution is deferred).
  Probit { command: ProbitCommand },
  /// Unweighted model-based multinomial logit with a fixed reference category.
  Mlogit { command: MlogitCommand },
  /// Unweighted proportional-odds model on ordered integer outcomes.
  Ologit {
    outcome: String,
    predictors: Vec<String>,
  },
  /// Single-choice conditional logit on balanced explicit choice sets.
  Clogit { command: ClogitCommand },
  /// Explicit non-normalized two-nest model, not preferred RUM normalization.
  Nlogit { command: NlogitCommand },
  /// Preferred utility normalization with one explicitly selected common scale.
  NlogitNormalizedCommon(NlogitCommand),
  /// Fit unweighted model-based or independent-row robust Poisson regression.
  Poisson { command: PoissonCommand },
  /// Conditional Poisson fixed effects on explicitly grouped counts.
  XtPoisson { command: XtPoissonCommand },
  /// Gaussian identity-link population-averaged GEE.
  XtGee { command: XtGeeCommand },
  /// Gaussian log-link GEE with independent working correlation.
  XtGeeGaussianLog { command: XtGeeCommand },
  /// Balanced Poisson log-link exchangeable population-averaged GEE.
  XtGeePoisson { command: XtGeeCommand },
  /// Fit bounded unweighted NB2 with jointly estimated log dispersion.
  Nbreg { command: NbregCommand },
  /// Fit a logit hurdle and a zero-truncated count model.
  Hurdle { command: HurdleCommand },
  /// Fit a zero-inflated Poisson regression with logit inflation.
  Zip { command: ZipCommand },
  /// Fit a zero-inflated negative binomial regression with logit inflation.
  Zinb { command: ZinbCommand },
  /// Fit a lower-censored median by successive LAD trimming.
  Clad { command: CladCommand },
  /// Fit a quantile regression model.
  Qreg { command: QregCommand },
  /// Joint quantile regression retaining paired coefficient draws.
  Sqreg { command: SqregCommand },
  /// Fit a bounded one-predictor binary maximum-score classifier.
  MaximumScore { command: MaximumScoreCommand },
  /// Fit joint quantile slopes and publish pointwise bootstrap bands as SVG.
  QregPlot { command: QregPlotCommand },
  /// Fit a tobit (censored) regression model (execution is deferred).
  Tobit { command: TobitCommand },
  /// Fit IID Gaussian regression conditional on outcome above a known limit.
  Truncreg { command: TruncregCommand },
  /// Fit sample selection by default joint ML or explicit `twostep`.
  Heckman { command: HeckmanCommand },
  /// Fit a nonlinear regression model (execution is deferred).
  Nl { command: NlCommand },
  /// Fit bounded entry-zero Weibull/Gompertz PH; other parsed variants remain unsupported.
  Streg { command: StregCommand },
  /// Fit Cox proportional hazards with Breslow ties and no intercept.
  Stcox { command: StcoxCommand },
  /// Cox predictors evaluated against the active survival declaration.
  DeclaredStcox {
    command: crate::DeclaredStcoxCommand,
  },
  /// Parametric single-spell fit using the active survival declaration.
  DeclaredStreg {
    command: crate::DeclaredStregCommand,
  },
  /// Declare or inspect the risk histories on one table.
  Stset { command: crate::StsetCommand },
  /// List or generate nonparametric estimates at observed exits.
  Sts { command: crate::StsCommand },
  /// Person-time rates and first-crossing survival quantiles.
  Stsum { by: Option<String> },
  /// Summarize records, risk time, gaps and failures by subject.
  Stdescribe,
  /// Report entry-zero Aalen–Johansen competing incidence.
  Stcif {
    time_variable: String,
    cause_variable: String,
  },
  /// Fit a spatial autoregressive regression model (execution is deferred).
  Spregress { command: SpregressCommand },
  /// Fit a lasso regularized regression model.
  Lasso { command: LassoCommand },
  /// Fit a post-lasso OLS regression model.
  Postlasso { command: PostlassoCommand },
  /// Fit a ridge regularized regression model.
  Ridge { command: RidgeCommand },
  /// Fit an elastic net regularized regression model.
  Elasticnet { command: ElasticnetCommand },
  /// Fit a cross-validated lasso model and write the tuning report.
  Cvlasso { command: CvlassoCommand },
  /// Fit a cross-validated ridge model and write the tuning report.
  Cvridge { command: CvridgeCommand },
  /// Fit a cross-validated elastic net model and write the tuning report.
  Cvelasticnet { command: CvelasticnetCommand },
  /// Fit a Gaussian empirical Bayes ridge regression.
  Bayes { command: BayesCommand },
  /// Run posterior simulation for a supported Bayesian regression command.
  BayesPrefix { command: BayesPrefixCommand },
  /// Generate joint-normal multiple imputations and marginal fit summaries.
  GaussianImputation { command: GaussianImputationCommand },
  /// Predict post-estimation values (execution is deferred).
  Predict { command: PredictCommand },
  /// Prediction for one named equation of a fitted system.
  PredictEquation {
    command: PredictCommand,
    equation: String,
  },
}

/// The bounded Bayesian estimation prefix command form.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BayesPrefixCommand {
  /// The inner estimation command (restricted to regress or logit).
  pub command: Box<Command>,
  /// The number of MCMC draws.
  pub draws: Option<i64>,
  /// The number of warmup/burn-in draws.
  pub burnin: Option<i64>,
  /// The number of MCMC chains.
  pub chains: Option<i64>,
  /// The thinning interval.
  pub thin: Option<i64>,
  /// The random seed for the sampler.
  pub seed: Option<i64>,
  /// The custom prior distribution specifications as `(variable, distribution)`.
  pub priors: Vec<(String, String)>,
}

/// Native joint-normal multiple-imputation command for the Chapter 27 workflow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GaussianImputationCommand {
  pub outcome: String,
  pub predictors: [String; 2],
  pub id: String,
  pub seed: u64,
  pub imputations: usize,
  pub burnin: usize,
  pub thin: usize,
  pub completed_table: String,
  pub estimates_table: String,
  #[serde(default)]
  pub analysis: GaussianImputationAnalysis,
  #[serde(default)]
  pub joint: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub diagnostics: Option<GaussianImputationDiagnosticsRequest>,
}

/// Optional posterior-chain diagnostics requested by `mi gaussian`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GaussianImputationDiagnosticsRequest {
  /// Number of consecutive post-burn-in draws per diagnostic chain.
  pub draws: usize,
  /// Named table receiving the ordered posterior trace.
  pub trace_table: String,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GaussianImputationAnalysis {
  #[default]
  Ols,
  Logit,
}

impl GaussianImputationAnalysis {
  pub fn name(self) -> &'static str {
    match self {
      Self::Ols => "OLS",
      Self::Logit => "logit",
    }
  }
}

/// The bounded SQL command AST representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqlCommand {
  /// The opaque SQL query text.
  pub query: String,
  /// The optional named-table target.
  pub into: Option<String>,
}

/// A value accepted by a bounded `label define` command.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum LabelValue {
  /// An integer label value.
  Integer(i64),
  /// A non-integer numeric spelling retained without floating-point loss.
  Number(String),
  /// A text label value.
  Text(String),
}

/// The non-I/O session-local forms of the `label` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum LabelCommand {
  /// Set or clear the display label for one variable. `None` clears it.
  Variable {
    /// The target variable.
    variable: String,
    /// The new display label, or `None` for `, clear`.
    text: Option<String>,
  },
  /// Define or replace a named value-label set.
  Define {
    /// The value-label set name.
    name: String,
    /// The value-to-display-text mappings in source order.
    mappings: Vec<(LabelValue, String)>,
    /// Whether an existing set may be replaced.
    replace: bool,
  },
  /// Attach or clear a value-label set for one variable. `None` clears it.
  Values {
    /// The target variable.
    variable: String,
    /// The attached set name, or `None` for `, clear`.
    set_name: Option<String>,
  },
  /// Inspect all or selected value-label sets.
  List {
    /// Optional set names to filter.
    names: Vec<String>,
  },
  /// Drop one or more named value-label sets.
  Drop {
    /// The set names to remove.
    names: Vec<String>,
  },
}

/// The bounded frequency-table forms of `tabulate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabulateCommand {
  /// The one row variable supported by this slice.
  pub row_variables: Vec<String>,
  /// The optional one column variable supported by this slice.
  pub column_variables: Vec<String>,
  /// Include row percentages in a two-way table.
  pub row_percent: bool,
  /// Include column percentages in a two-way table.
  pub column_percent: bool,
  /// Include SQL NULL as an observed category.
  pub include_missing: bool,
  /// Suppress attached value-label display.
  pub nolabel: bool,
}

/// A tabulate value variable and statistic are present together or not at all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabulateAggregation {
  pub variable: String,
  pub statistic: CollapseStatistic,
}

/// The finite aggregate functions accepted by bounded `collapse`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollapseStatistic {
  /// Count non-NULL values in each aggregate variable.
  Count,
  /// Compute the arithmetic mean of each aggregate variable.
  Mean,
  /// Compute the sum of each aggregate variable.
  Sum,
  /// Compute the minimum of each aggregate variable.
  Min,
  /// Compute the maximum of each aggregate variable.
  Max,
}

/// The bounded grouped aggregate form of `collapse`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollapseCommand {
  /// The aggregate function applied to every requested variable.
  pub statistic: CollapseStatistic,
  /// Aggregate variables in source order.
  pub variables: Vec<String>,
  /// Grouping variables in source order.
  pub groups: Vec<String>,
}

/// The grouped read-only form of `by`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByCommand {
  /// Grouping variables in source order.
  pub groups: Vec<String>,
  /// The child command retained for bounded runtime dispatch.
  pub command: Box<Command>,
}

/// The bounded join modes accepted by the syntax boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JoinHow {
  /// Keep only active rows with a matching named-table row.
  Inner,
  /// Keep every active row and fill unmatched right-side values with NULL.
  Left,
}

/// The bounded named-table join form used by the execution boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinCommand {
  /// The user-visible named table to join.
  pub table_name: String,
  /// Ordered join keys shared by the active and named-table relations.
  pub keys: Vec<String>,
  /// Whether unmatched active rows are retained.
  pub how: JoinHow,
  /// Suffix used for colliding right-side columns before native name validation.
  pub suffix: String,
}

/// The two layout directions accepted by the bounded `reshape` syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReshapeDirection {
  /// Convert repeated wide columns into rows.
  Long,
  /// Convert repeated rows into suffixed wide columns.
  Wide,
}

/// The parser-only reshape form retained for a later relation runtime slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReshapeCommand {
  /// Whether the eventual runtime should produce long or wide output.
  pub direction: ReshapeDirection,
  /// Ordered source variables participating in the reshape.
  pub variables: Vec<String>,
  /// Ordered identifier variables retained across reshaped rows or columns.
  pub identifiers: Vec<String>,
  /// The output variable carrying the long-form j values.
  pub j_variable: String,
}

/// The actions accepted by the `panel` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum PanelAction {
  /// Report the current panel declaration.
  Report,
  /// Clear the current panel declaration.
  Clear,
  /// Declare the entity and time variables for the active relation.
  Set {
    /// The entity identifier variable.
    id_variable: String,
    /// The time variable.
    time_variable: String,
  },
}

/// Manage panel metadata owned by one active relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelCommand {
  /// The requested panel action.
  pub action: PanelAction,
}

/// The panel-index transform forms accepted by the `xtdata`
/// command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XtDataTransform {
  /// Demean each requested variable within its panel entity.
  Within,
  /// Append each variable's entity-level mean on all rows of the entity.
  Between,
  /// Value at the same unit's time minus k.
  Lag(u32),
  /// Value at the same unit's time plus k.
  Lead(u32),
  /// Current value minus the value at time minus k.
  #[serde(rename = "diff")]
  Difference(u32),
}

impl XtDataTransform {
  pub fn suffix(self) -> &'static str {
    match self {
      Self::Within => "within",
      Self::Between => "between",
      Self::Lag(_) => "lag",
      Self::Lead(_) => "lead",
      Self::Difference(_) => "diff",
    }
  }

  pub fn periods(self) -> Option<u32> {
    match self {
      Self::Lag(k) | Self::Lead(k) | Self::Difference(k) => Some(k),
      Self::Within | Self::Between => None,
    }
  }

  pub fn column_suffix(self) -> String {
    match self.periods() {
      Some(k) => format!("{}{k}", self.suffix()),
      None => self.suffix().into(),
    }
  }
}

impl std::fmt::Display for XtDataTransform {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.write_str(self.suffix())?;
    if let Some(k) = self.periods() {
      write!(f, "({k})")?;
    }
    Ok(())
  }
}

/// Append entity transforms or exact-period shifts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtDataCommand {
  /// Ordered variables selected for transformation.
  pub variables: Vec<String>,
  /// The requested entity or exact-period transform.
  pub transform: XtDataTransform,
}

/// Propensity-score stratification with joint complete cases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PsBalanceCommand {
  pub treatment: String,
  pub score: String,
  pub covariates: Vec<String>,
  pub blocks: usize,
  pub alpha: String,
  pub common_support: bool,
  pub detail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PsMatchBootstrapCommand {
  pub outcome: String,
  pub treatment: String,
  pub predictors: Vec<String>,
  pub methods: Vec<PsMatchMethod>,
  pub common_support: bool,
  pub replications: usize,
  pub seed: u64,
}

/// A descriptive comparison on a supplied score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PsMatchCommand {
  pub outcome: String,
  pub treatment: String,
  pub score: String,
  pub method: PsMatchMethod,
  pub common_support: bool,
  pub detail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PsMatchMethod {
  Nearest,
  NearestFirst,
  Radius {
    radius: String,
  },
  RadiusWithNearestFallback {
    radius: String,
    ties: NearestTies,
  },
  Kernel {
    bandwidth: String,
  },
  Strata {
    initial_blocks: usize,
    alpha: String,
  },
}

/// A bounded explicit-ID panel-summary request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtSumCommand {
  /// Ordered numeric variables to summarize; empty selects numeric schema columns.
  pub variables: Vec<String>,
  /// The numeric or string panel identifier.
  pub id_variable: String,
}

/// A bounded explicit panel/time structure request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtDesCommand {
  /// Numeric or string panel identifier.
  pub id_variable: String,
  /// Numeric ordered time key.
  pub time_variable: String,
  /// Maximum number of common patterns returned.
  pub patterns: usize,
}

/// The estimator forms accepted by the parser-only `regress` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegressEstimator {
  /// Ordinary least squares.
  Ols,
  /// Weighted least squares.
  Wls,
  /// Generalized least squares.
  Gls,
}

/// Supported linear estimator, covariance, weight and intercept conventions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegressCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// The requested estimator.
  pub estimator: RegressEstimator,
  /// Optional weight variable for WLS or GLS.
  pub weight_variable: Option<String>,
  /// Request robust covariance in the eventual runtime.
  pub robust: bool,
  /// Optional cluster variable for the eventual runtime.
  pub cluster_variable: Option<String>,
  /// Whether the eventual runtime should include an intercept.
  pub include_intercept: bool,
}

/// Shared GEE variable payload; the command variant fixes family/link semantics.
fn is_false(value: &bool) -> bool {
  !*value
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtGeeCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub entity_variable: String,
  /// Requests the independent working structure; false preserves the legacy
  /// exchangeable (or time-keyed unstructured) command wire.
  #[serde(default, skip_serializing_if = "is_false")]
  pub independent: bool,
  /// Distinguishes AR(1) from the legacy time-keyed unstructured form.
  #[serde(default, skip_serializing_if = "is_false")]
  pub ar1: bool,
  /// Explicit pooled-denominator sensitivity fit on positive pivots only.
  #[serde(default, skip_serializing_if = "is_false")]
  pub pooled_pivot: bool,
  /// Gaussian identity-link only. The default keeps the raw unit sandwich.
  #[serde(default, skip_serializing_if = "is_false")]
  pub adjusted_sandwich: bool,
  /// Select the retained covariance for contrasts, tests and prediction.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub covariance: Option<crate::GaussianGeeReportCovariance>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub time_variable: Option<String>,
}

/// Binary logit syntax; runtime supports unweighted model-based covariance.
/// Robust and cluster forms remain parsed but are explicitly rejected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogitCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Request robust covariance in the eventual runtime.
  pub robust: bool,
  /// Optional cluster variable for the eventual runtime.
  pub cluster_variable: Option<String>,
  /// Whether the eventual runtime should include an intercept.
  pub include_intercept: bool,
}

/// The parser-only `probit` form retained for a later statistical runtime
/// slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbitCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Request robust covariance in the eventual runtime.
  pub robust: bool,
  /// Optional cluster variable for the eventual runtime.
  pub cluster_variable: Option<String>,
  /// Whether the eventual runtime should include an intercept.
  pub include_intercept: bool,
}

/// Shared person-level design across unordered numeric categories.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MlogitCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub base_outcome: Option<i64>,
  pub include_intercept: bool,
}

/// Shared utility slopes on alternative-specific numeric columns; no common intercept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClogitCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub group_variable: String,
  pub alternative_variable: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NlogitCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub upper_predictors: Vec<String>,
  pub group_variable: String,
  pub alternative_variable: String,
  pub nest_variable: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum XtPoissonEstimator {
  #[default]
  ConditionalFe,
  SharedGammaRe,
  NormalRe,
}

/// Explicit-key grouped counts, without persistent panel declarations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtPoissonCommand {
  #[serde(default)]
  pub estimator: XtPoissonEstimator,
  pub outcome: String,
  pub predictors: Vec<String>,
  pub entity_variable: String,
}

/// Bounded unweighted log-link Poisson with model-based, independent-row
/// robust or one-way clustered score covariance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoissonCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub offset_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub exposure_variable: Option<String>,
  /// Independent-row score sandwich, corrected by N/(N-1).
  pub robust: bool,
  pub cluster_variable: Option<String>,
  pub include_intercept: bool,
}

/// Bounded log-link NB2, variance mu+alpha*mu^2, with full joint observed
/// information and model-based, row-robust or one-way group-score covariance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NbregCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub offset_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub exposure_variable: Option<String>,
  /// Full joint observed-information score sandwich with N/(N-1).
  pub robust: bool,
  pub cluster_variable: Option<String>,
  pub include_intercept: bool,
}

/// Count equation and logit for the probability of positive participation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HurdleCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub positive_predictors: Vec<String>,
  pub nb2: bool,
  pub robust: bool,
  pub cluster_variable: Option<String>,
  pub include_intercept: bool,
}

/// Zero-inflated Poisson with a separate logit equation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZipCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Ordered zero-inflation predictor variables.
  pub inflate_predictors: Vec<String>,
  /// Request the full joint independent-row score sandwich.
  pub robust: bool,
  /// Optional key for full joint cluster-score inference.
  pub cluster_variable: Option<String>,
  /// Whether both equations include an intercept.
  pub include_intercept: bool,
}

/// Zero-inflated NB2 with a separate logit equation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZinbCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Ordered zero-inflation predictor variables.
  pub inflate_predictors: Vec<String>,
  /// Request the full joint independent-row score sandwich.
  pub robust: bool,
  /// Optional key for full joint cluster-score inference.
  pub cluster_variable: Option<String>,
  /// Whether both equations include an intercept.
  pub include_intercept: bool,
}

/// A local one-slope CLAD fit with full-sample IID pairs uncertainty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CladCommand {
  pub outcome: String,
  pub predictor: String,
  pub lower_limit: String,
  pub seed: u64,
  pub replications: usize,
  pub drop_boundary: bool,
}

/// Unweighted conditional quantile regression; inference options are runtime-validated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QregCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// The requested quantile value, retained as string spelling.
  pub quantile: String,
  /// Request a heteroskedasticity-robust sandwich.
  pub robust: bool,
  /// Alternative covariance based on independent clusters.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_variable: Option<String>,
  /// Whether to include an intercept.
  pub include_intercept: bool,
}

/// Bounded binary maximum-score syntax: one outcome and one continuous predictor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaximumScoreCommand {
  /// Exact 0/1 outcome variable.
  pub outcome: String,
  /// Single continuous predictor; an intercept is always included.
  pub predictor: String,
}

/// Lower-censored IID Gaussian Tobit. Upper/robust/cluster syntax remains
/// accepted but is explicitly rejected by the bounded model-based runtime.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TobitCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// The lower censoring limit, retained as string spelling.
  pub lower_limit: String,
  /// The optional upper censoring limit, retained as string spelling.
  pub upper_limit: Option<String>,
  /// Request robust covariance (currently rejected, never silently ignored).
  pub robust: bool,
  /// Optional cluster variable (currently rejected).
  pub cluster_variable: Option<String>,
  /// Whether the fitted latent mean includes an intercept.
  pub include_intercept: bool,
}

/// Known fixed lower truncation, not censoring; unsupported covariance variants
/// are not accepted or silently reinterpreted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruncregCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub lower_limit: String,
  pub include_intercept: bool,
}

/// Sample-selection request. The bare form uses joint maximum likelihood;
/// `twostep` explicitly requests the separate generated-regressor estimator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeckmanCommand {
  /// Select the explicit two-step method; false or an absent legacy field selects default ML.
  #[serde(default)]
  pub twostep: bool,
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Selection equation dependent variable.
  pub selection_dependent: String,
  /// Selection equation predictor variables.
  pub selection_predictors: Vec<String>,
  /// Request robust covariance; unsupported by the bounded runtime.
  pub robust: bool,
  /// Optional cluster variable; unsupported by the bounded runtime.
  pub cluster_variable: Option<String>,
  /// Whether both equations include an intercept.
  pub include_intercept: bool,
}

/// Explicit-formula NLS syntax. The runtime supports bounded numeric arithmetic
/// and exp, explicit parameters/starts, and GN or Gaussian joint inference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NlCommand {
  /// The dependent variable.
  pub outcome: String,
  /// The nonlinear mathematical expression.
  pub expression: GenerateExpression,
  /// Ordered parameter names; no implicit intercept is added.
  pub parameter_names: Vec<String>,
  /// Starting values for the parameters.
  pub start_values: Vec<String>,
  /// Use the profiled Gaussian working likelihood and joint observed information.
  #[serde(default, skip_serializing_if = "is_false")]
  pub gaussian: bool,
  /// Gaussian scores use N/(N-1). Ordinary NLS uses HC1 Gauss–Newton covariance.
  pub robust: bool,
  /// Legacy syntax flag only: neither default nor noconstant changes the formula.
  pub include_intercept: bool,
}

/// Cox PH with optional delayed entry. The default tie rule is Breslow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StcoxCommand {
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub efron: bool,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub exactp: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub strata_variable: Option<String>,
  /// Display one-unit hazard ratios while retaining PH coefficients.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub hazard_ratios: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub entry_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_variable: Option<String>,
  pub time_variable: String,
  pub failure_variable: String,
  pub predictors: Vec<String>,
  pub robust: bool,
  #[serde(default, skip_serializing_if = "is_false")]
  pub kp: bool,
}

/// Entry-zero parametric proportional hazards families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StregDistribution {
  /// Weibull proportional hazards / accelerated failure time model.
  Weibull,
  /// Gompertz PH with unrestricted natural gamma.
  Gompertz,
  /// Exponential survival model.
  Exponential,
}

/// Optional unshared frailty distribution for exponential and Weibull PH models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StregFrailty {
  InverseGaussian,
  Gamma,
}

/// Entry-zero exponential, Weibull or Gompertz PH. One-way clustering
/// is available for exponential fits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StregCommand {
  /// Display one-unit hazard ratios while retaining PH coefficients.
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub hazard_ratios: bool,
  /// The survival time variable.
  pub time_variable: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Event / failure indicator variable.
  pub failure_variable: String,
  /// The parametric baseline hazard distribution.
  pub distribution: StregDistribution,
  /// Optional unshared inverse-Gaussian frailty, supported for Weibull only.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub frailty: Option<StregFrailty>,
  /// Request independent-spell robust covariance.
  pub robust: bool,
  /// Optional one-way cluster variable.
  pub cluster_variable: Option<String>,
  /// Include an intercept in the PH index.
  pub include_intercept: bool,
}

/// The spatial model types accepted by the parser-only `spregress` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpregressModelType {
  /// Spatial autoregressive model (lag of y).
  Lag,
  /// Spatial error model.
  Error,
  /// Spatial autoregressive combined with spatial error (SARAR).
  Sarar,
}

/// The spatial contiguity types accepted by the parser-only `spregress` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpregressContiguity {
  /// Queen contiguity (common edge or vertex).
  Queen,
  /// Rook contiguity (common edge only).
  Rook,
}

/// The parser-only `spregress` form retained for a later statistical runtime
/// slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpregressCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// The spatial model specification (`lag`, `error`, or `sarar`).
  pub model_type: SpregressModelType,
  /// Optional latitude/longitude coordinate variable pair for distance-based weights.
  pub coord_variables: Option<(String, String)>,
  /// Number of nearest neighbors when `coord_variables` is used (default: 5).
  pub knn: Option<i64>,
  /// Optional path to external weights file (.gal, .gwt, or shapefile).
  pub weights_file: Option<String>,
  /// Entity ID variable name required when `weights_file` is specified.
  pub id_variable: Option<String>,
  /// Contiguity criterion when `weights_file` is specified (`queen` or `rook`, default: `queen`).
  pub contiguity: Option<SpregressContiguity>,
  /// Request robust covariance in the eventual runtime.
  pub robust: bool,
}

/// Options for Lasso linear regression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LassoCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Regularization penalty parameter, retained as string spelling.
  pub alpha: String,
  /// Whether to include an unpenalized intercept.
  pub include_intercept: bool,
}

/// Options for Lasso selection and a least-squares refit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PostlassoCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Regularization penalty parameter, retained as string spelling.
  pub alpha: String,
  /// Request HC1 covariance for the selected OLS refit.
  pub robust: bool,
  /// Whether to include an unpenalized intercept.
  pub include_intercept: bool,
}

/// Options for ridge linear regression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RidgeCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Regularization penalty parameter, retained as string spelling.
  pub alpha: String,
  /// Whether to include an unpenalized intercept.
  pub include_intercept: bool,
}

/// Options for elastic net linear regression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElasticnetCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Regularization penalty parameter, retained as string spelling.
  pub alpha: String,
  /// Elastic net mixing parameter between 0 and 1 inclusive, retained as string spelling.
  pub l1_ratio: String,
  /// Whether to include an unpenalized intercept.
  pub include_intercept: bool,
}

/// Cross-validation settings for `cvlasso`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CvlassoCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Cross-validation folds (must be at least 2, default: 5).
  pub cv: i64,
  /// Whether each fold and the full refit should include an intercept.
  pub include_intercept: bool,
}

/// Cross-validation settings for `cvridge`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CvridgeCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Cross-validation folds (must be at least 2, default: 5).
  pub cv: i64,
  /// Whether each fold and the full refit should include an intercept.
  pub include_intercept: bool,
}

/// The elastic net mixing parameter forms accepted by `cvelasticnet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum CvelasticnetL1Ratio {
  /// Single mixing parameter value retained as string spelling.
  Single(String),
  /// Multiple candidate mixing parameter values retained as string spellings.
  Multiple(Vec<String>),
}

/// Cross-validation settings for `cvelasticnet`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CvelasticnetCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Cross-validation folds (must be at least 2, default: 5).
  pub cv: i64,
  /// Elastic net mixing parameter or candidate list, retained as string spellings.
  pub l1_ratio: CvelasticnetL1Ratio,
  /// Whether each fold and the full refit should include an intercept.
  pub include_intercept: bool,
}

/// Direct `bayes linear` evidence updates, separate from prefix sampling.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BayesCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Maximum number of iterations for evidence maximization (default: 300).
  pub n_iter: i64,
  /// Convergence tolerance for evidence maximization, retained as string spelling (default: "0.001").
  pub tol: String,
  /// Include an unpenalized plug-in intercept.
  pub include_intercept: bool,
}

/// Bounded pairs-bootstrap report; does not install or replace a retained fit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootstrapCommand {
  pub regression: RegressCommand,
  pub replications: usize,
  pub seed: u64,
}

/// Poisson cluster bootstrap is a report, not a retained estimator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoissonBootstrapCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub cluster_variable: String,
  pub replications: usize,
  pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PooledPivotStabilityCommand {
  pub outcome: String,
  pub predictors: Vec<String>,
  pub entity_variable: String,
  pub time_variable: String,
  pub replications: usize,
  pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ar1GeeBootstrapCommand {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub draw_table: Option<String>,
  pub outcome: String,
  pub predictors: Vec<String>,
  pub entity_variable: String,
  pub time_variable: String,
  pub replications: usize,
  pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeableGeeBootstrapCommand {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub draw_table: Option<String>,
  pub outcome: String,
  pub predictors: Vec<String>,
  pub entity_variable: String,
  pub replications: usize,
  pub seed: u64,
}

/// All equations share a common pairs draw for each replication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SqregCommand {
  pub bootstrap: BootstrapCommand,
  pub quantiles: Vec<String>,
}

/// The quantile bootstrap is a report, not a retained estimator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantileBootstrapCommand {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub draw_table: Option<String>,
  pub bootstrap: BootstrapCommand,
  pub quantiles: Vec<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub contrast: Option<String>,
}

/// Joint IID pairs-bootstrap quantile slope plot; this reports a new analysis
/// and SVG without replacing the retained fit or changing the active dataset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QregPlotCommand {
  /// OLS design, common bootstrap replication count and explicit seed.
  pub bootstrap: BootstrapCommand,
  /// Requested quantiles in strictly increasing order.
  pub quantiles: Vec<String>,
  /// Listed predictor whose coefficient is plotted.
  pub coefficient: String,
  /// Calibrate one sup-t critical value on the requested quantiles.
  #[serde(default, skip_serializing_if = "is_false")]
  pub simultaneous: bool,
  /// Required SVG output path; publication never replaces an existing file.
  pub saving: Option<String>,
  /// Optional plot title; the renderer rejects invalid XML text or labels.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  /// The installed command requires this to be false; opening is unsupported.
  pub open_artifact: bool,
}

/// The requested prediction mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PredictKind {
  /// Linear prediction (fitted values $X\hat{\beta}$).
  Xb,
  /// Standard error of the linear predictor after least squares or 2SLS.
  LinearIndexStandardError,
  /// Residuals ($y - X\hat{\beta}$), including unit intercepts after within FE.
  Residuals,
  /// Unscaled Pearson residuals for fitted Poisson/NB2 count models.
  PearsonResiduals,
  /// Deviance residuals for fitted Poisson/NB2 count models.
  DevianceResiduals,
  /// Conditional FE or RE response (`xbu`). Keeps the original FE wire name.
  FixedEffectsResponse,
  /// Retained FE deviation or RE random intercept (`u`). Keeps the FE wire name.
  FixedEffect,
  /// Current outcome minus the fitted conditional response after FE or RE (`e`).
  IdiosyncraticResidual,
  /// Fitted RE quasi-demeaning coefficient for the retained unit (`theta`).
  RandomEffectsTheta,
  /// Family-defined probabilities: binary/choice, Tobit uncensoring or selection.
  Pr,
  /// Delta-method standard error of a current-row logit/probit probability.
  PrStandardError,
  /// Conditional probability given observed x and the reduced-form residual.
  IvConditionalPr,
  IvConditionalPrStandardError,
  /// IV-probit reduced-form conditional mean of the endogenous variable.
  IvFirstStage,
  /// Family-defined response mean (`mean`): censored/truncated Gaussian means
  /// or the explicit NLS or Gaussian log-link GEE fitted mean. Retains its legacy wire tag.
  TobitMean,
  /// Fitted observed median max(lower limit, xb) after CLAD.
  CensoredMedian,
  /// Selection inverse Mills ratio phi(Z gamma)/Phi(Z gamma).
  SelectionMills,
  /// E[Y*|D=1,X,Z] after either Heckman fit.
  SelectionConditionalMean,
  /// E[D Y*|X,Z], with zero contribution when not selected.
  SelectionObservedContribution,
  /// E[exp(Y*)|D=1,X,Z] under Gaussian selection.
  SelectionExpConditional,
  /// E[D exp(Y*)|X,Z] under Gaussian selection.
  SelectionExpAll,
  /// Latent outcome disturbance scale, constant across current rows.
  SelectionSigma,
  /// Multinomial scalar probability for an explicitly selected retained category.
  MultinomialPr(i64),
  /// Multinomial reference-relative index (zero for the base category).
  MultinomialXb(i64),
  /// Delta SE of a selected multinomial probability.
  MultinomialPrStandardError(i64),
  /// Standard error of a multinomial index relative to the fitted base.
  MultinomialXbStandardError(i64),
  /// Conditional mean exp(xb), requested by `n` after Poisson or NB2.
  MeanCount,
  /// Fitted log-link count mean. Its interval quantifies parameter uncertainty.
  FittedCountMean,
  FittedCountMeanStandardError,
  /// Conditional mean given a positive response after hurdle.
  HurdlePositiveMean,
  /// Distributional P(Y=k) after Poisson/NB2, k=0..100000.
  CountPmf(usize),
  /// Pointwise delta-method SE for distributional P(Y=k), k=0..100000.
  CountPmfStandardError(usize),
  /// Distributional P(Y<=k) after Poisson/NB2, k=0..100000.
  CountCdf(usize),
  /// Pointwise delta-method SE for distributional P(Y<=k), k=0..100000.
  CountCdfStandardError(usize),
  /// Distributional P(Y=k) after Poisson/NB2 using a current-row cutoff variable.
  CountPmfVariable,
  /// Pointwise delta-method SE for P(Y=k) using a current-row cutoff variable.
  CountPmfVariableStandardError,
  /// Distributional P(Y<=k) after Poisson/NB2 using a current-row cutoff variable.
  CountCdfVariable,
  /// Pointwise delta-method SE for P(Y<=k) using a current-row cutoff variable.
  CountCdfVariableStandardError,
  /// Current-time cause-specific Weibull/Gompertz hazard (not a probability).
  Hazard,
  /// Current-time integrated cause-specific Weibull/Gompertz or Cox/Breslow hazard.
  CumulativeHazard,
  /// Weibull/Gompertz or Cox net survival exp(-H), not competing-risk incidence.
  Survival,
  /// Kalbfleisch–Prentice product-limit survival from a requested Cox baseline.
  KpSurvival,
  /// Cox/Breslow cumulative-hazard jump at the current time.
  CoxHazardJump,
  /// Current event less the Cox compensator over the observed risk interval.
  CoxMartingale,
  /// Independent-spell inference on the predictor-free Cox baseline.
  CoxCumulativeHazardStandardError,
  CoxSurvivalStandardError,
  CoxKpSurvivalStandardError,
  /// Predicted spatial lag for spatial models.
  SpatialLag,
  /// Posterior predictive draws for Bayesian models.
  PosteriorPredictive,
  /// Sign classification under the retained bounded maximum-score rule.
  MaximumScoreClass,
}

/// The parser-only `predict` form retained for a later post-estimation
/// runtime slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PredictCommand {
  /// Target variable name to store predictions.
  pub target_variable: String,
  /// Prediction kind.
  pub kind: PredictKind,
  /// Current-row cutoff variable for PMF/CDF probabilities and their standard errors.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub count_cutoff_variable: Option<String>,
  /// Whether interval bounds are requested.
  pub interval: bool,
  /// Confidence/credible interval level, retained as string spelling.
  pub level: String,
  /// Whether standard deviation of posterior predictive draws is requested.
  pub std: bool,
  /// Optional file path to save posterior draws.
  pub saving: Option<String>,
}

/// The bounded estimator forms accepted by `ivregress`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IvEstimator {
  /// Two-stage least squares.
  TwoStageLeastSquares,
  /// Generalized method of moments.
  GeneralizedMethodOfMoments,
}

/// Bounded `ivregress` syntax for 2SLS and clustered, no-intercept GMM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IvRegressCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered exogenous regressors.
  pub exogenous: Vec<String>,
  /// Ordered endogenous regressors. The internal wire keeps a single variable
  /// as the pre-list string form and uses an array for multiple variables.
  #[serde(with = "endogenous_variables_wire")]
  pub endogenous: Vec<String>,
  /// Ordered instrumental variables.
  pub instruments: Vec<String>,
  /// Request HC1 covariance; it cannot be combined with clustering.
  pub robust: bool,
  /// Optional variable defining one-way cluster-robust covariance.
  pub cluster_variable: Option<String>,
  /// Whether the fitted model includes an intercept.
  pub include_intercept: bool,
  /// The requested IV estimator; GMM has stricter option and sample limits.
  pub estimator: IvEstimator,
}

/// Bounded one-way panel estimators accepted by `xtreg`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XtRegEstimator {
  /// Equally weighted regression on jointly retained unit means.
  BetweenEffects,
  /// Fixed-effects panel estimator.
  FixedEffects,
  /// Random-effects panel estimator.
  RandomEffects,
  /// Gaussian marginal maximum likelihood, optionally with interior unit clustering.
  RandomEffectsMl,
  /// Model-based GLS with equal-group between MSE and mean-inverse-size correction.
  RandomEffectsEqualGroupBetween,
  /// Hausman–Taylor instrumental-variable error-components estimator.
  HausmanTaylor,
}

/// Keys may be explicit or inherited from the active panel declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtRegCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// The requested fixed- or random-effects estimator.
  pub estimator: XtRegEstimator,
  /// Request unit clustering (not independent-row HC1).
  pub robust: bool,
  /// Panel estimators permit only clustering on the declared entity variable.
  pub cluster_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub id_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub time_variable: Option<String>,
  /// Predictors allowed to be correlated with the unit effect in Hausman–Taylor.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub correlated_predictors: Vec<String>,
}

/// The `xtabond` dynamic-panel estimator command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtAbondCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Request robust covariance.
  pub robust: bool,
  /// Maximum outcome lag depth used by the estimator.
  pub lag_depth: i64,
  /// First lag used for the outcome instrument set.
  pub instrument_lag_start: i64,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub id_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub time_variable: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub instrument_lag_end: Option<i64>,
  #[serde(default, skip_serializing_if = "is_false")]
  pub collapse: bool,
  #[serde(default, skip_serializing_if = "is_false")]
  pub two_step: bool,
  #[serde(default, skip_serializing_if = "is_false")]
  pub time_effects: bool,
  /// Include level equations and their instruments in the GMM system.
  #[serde(default, skip_serializing_if = "is_false")]
  pub system: bool,
  /// RHS predictors whose lag-one levels are valid instruments.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub predetermined_predictors: Vec<String>,
  /// RHS predictors whose lag-two levels are valid instruments.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub endogenous_predictors: Vec<String>,
}

/// The parser-only `xtlogit` fixed-effects panel logit estimator form retained for a later
/// statistical runtime slice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XtLogitCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Ordered predictor variables.
  pub predictors: Vec<String>,
  /// Request robust covariance in the eventual runtime.
  pub robust: bool,
}

/// Retain the user's numeric spellings. Generated columns are stub1, stub2, ...
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MksplineCommand {
  pub stub: String,
  pub source: String,
  pub knots: Vec<String>,
}

impl MksplineCommand {
  /// Check parsed and deserialized commands against the same numeric contract.
  pub fn basis(&self) -> Result<tabdat_stats::RestrictedCubicSpline, String> {
    let knots = self
      .knots
      .iter()
      .map(|s| s.parse::<f64>())
      .collect::<Result<Vec<_>, _>>()
      .map_err(|_| "knots must be numeric".to_string())?;
    tabdat_stats::RestrictedCubicSpline::new(knots).map_err(|error| error.to_string())
  }

  pub fn valid_stub(stub: &str) -> bool {
    let mut chars = stub.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
      && chars.all(|c| c.is_alphanumeric() || c == '_')
  }
}

/// Local constant or linear regression with the conventional Epanechnikov kernel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LpolyCommand {
  pub outcome: String,
  pub predictor: String,
  pub at: Option<String>,
  pub bandwidth: String,
  pub degree: u8,
  pub target: String,
  pub se: Option<String>,
  pub slope: Option<String>,
  pub slope_se: Option<String>,
  pub neighbors: Option<String>,
}

impl LpolyCommand {
  pub fn targets(&self) -> Vec<&str> {
    [
      Some(self.target.as_str()),
      self.se.as_deref(),
      self.slope.as_deref(),
      self.slope_se.as_deref(),
      self.neighbors.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect()
  }

  /// Parsed and serialized commands obey the same option and target rules.
  pub fn checked_bandwidth(&self) -> Result<f64, &'static str> {
    if self.degree > 1
      || (self.slope.is_some() && self.degree != 1)
      || (self.slope_se.is_some() && self.slope.is_none())
    {
      return Err("degree must be 0 or 1, slope requires degree(1) and slopese requires slope");
    }
    let targets = self.targets();
    if targets.iter().enumerate().any(|(i, name)| {
      name.is_empty()
        || targets[..i]
          .iter()
          .any(|prior| prior.eq_ignore_ascii_case(name))
    }) {
      return Err("each output must have a distinct, nonempty name");
    }
    self
      .bandwidth
      .parse::<f64>()
      .ok()
      .filter(|h| h.is_finite() && *h > 0.)
      .ok_or("bwidth must be positive and finite")
  }
}

/// Nonrobust centred-rank tricube row smoothing with explicit generated-column target.
/// Stable tied-X row order matters; no inferential or out-of-sample model is installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LowessCommand {
  /// Optional lower and upper pointwise sensitivity columns in that order.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tie_bounds: Option<[String; 2]>,
  /// The dependent variable.
  pub outcome: String,
  /// The predictor variable.
  pub predictor: String,
  /// The target smoothed variable name.
  pub target_variable: String,
  /// The bandwidth smoothing parameter, retained as string spelling.
  pub bandwidth: String,
}

/// Common-adoption two-way fixed-effects difference in differences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DidCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Optional control variables.
  pub controls: Vec<String>,
  /// Treatment indicator variable.
  pub treatment_variable: String,
  /// Post-treatment time period indicator variable.
  pub post_variable: String,
  /// Observation-level HC1 with both effects counted.
  pub robust: bool,
  /// One-way CR1 by the declared unit.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub cluster_variable: Option<String>,
}

/// The doubly robust difference-in-differences estimator methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrDidMethod {
  /// Outcome regression.
  Or,
  /// Inverse probability weighting.
  Ipw,
  /// Augmented inverse probability weighting (doubly robust).
  Aipw,
}

/// Two-period panel ATT with optional paired bootstrap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrDidCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Optional covariate control variables.
  pub covariates: Vec<String>,
  /// Treatment indicator variable.
  pub treatment_variable: String,
  /// Post-treatment time period indicator variable.
  pub post_variable: String,
  /// Estimation method.
  pub method: DrDidMethod,
  /// Preserve the requested covariance label with unit influence inference.
  pub robust: bool,
  /// Number of bootstrap replications.
  pub bootstrap: Option<i64>,
  /// Random seed for bootstrap.
  pub seed: Option<i64>,
}

/// Cross-fitted partial-linear treatment effect specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmlCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Control variables.
  pub controls: Vec<String>,
  /// Treatment indicator variable.
  pub treatment_variable: String,
  /// Number of cross-fitting folds (default: 5).
  pub folds: i64,
  /// Regularization penalty parameter, retained as string spelling (default: "1.0").
  pub alpha: String,
  /// Request HC1 for the pooled residual regression.
  pub robust: bool,
  /// Random seed for cross-fitting splits.
  pub seed: Option<i64>,
  /// Include unpenalized intercepts in the nuisance regressions.
  pub include_intercept: bool,
}

/// The required uniform01 option is part of this command's fixed model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EivLogitCommand {
  pub outcome: String,
  pub proxy: String,
  pub ratio: String,
  pub robust: bool,
}

impl EivLogitCommand {
  /// Only a literal zero may select the error-free likelihood. A positive
  /// decimal with an extreme exponent can round to floating-point zero.
  pub fn parse_ratio(raw: &str) -> Option<f64> {
    let value = raw.parse::<f64>().ok()?;
    if value == 0. {
      let mantissa = raw.split(['e', 'E']).next()?;
      return (!mantissa.bytes().any(|b| matches!(b, b'1'..=b'9'))).then_some(0.);
    }
    (1e-6..=100.).contains(&value).then_some(value)
  }
}

pub use tabdat_stats::BinaryModel as FractionalLink;

/// Row-robust inference is the default. A cluster variable selects grouped scores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FracRegCommand {
  pub link: FractionalLink,
  pub outcome: String,
  pub predictors: Vec<String>,
  pub cluster_variable: Option<String>,
  pub include_intercept: bool,
}

/// Both commands share variable roles. IV probit requires exactly one exclusion.
pub type IvProbitCommand = CfRegressCommand;

/// Linear residual inclusion with one endogenous regressor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CfRegressCommand {
  /// The dependent variable.
  pub outcome: String,
  /// Exogenous covariate variables.
  pub exogenous: Vec<String>,
  /// Endogenous variable.
  pub endogenous: String,
  /// Instrumental variables.
  pub instruments: Vec<String>,
  /// Request robust covariance.
  pub robust: bool,
  /// Cluster identifier variable.
  pub cluster_variable: Option<String>,
  /// Include an intercept in both equations.
  pub include_intercept: bool,
}

/// Parsed `lincom` linear combination specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LincomCommand {
  /// Request the ratio and delta SE for two PH covariate profiles.
  #[serde(default, skip_serializing_if = "is_false")]
  pub hazard_ratio: bool,
  /// The linear combination expression to estimate.
  pub expression: GenerateExpression,
}

/// Parsed `test` linear hypothesis testing specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestCommand {
  /// The linear constraints to test.
  pub constraints: Vec<GenerateExpression>,
}

/// Parsed `histogram` visualization specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistogramCommand {
  /// The single variable to plot.
  pub variable: String,
  /// Optional bin count.
  pub bins: Option<i64>,
  /// Optional file path to save the generated plot.
  pub saving: Option<String>,
  /// Whether to open the generated artifact in the browser/viewer (default true).
  pub open_artifact: bool,
  /// Whether to scale the histogram as a density instead of a count.
  #[serde(default, skip_serializing_if = "is_false")]
  pub density: bool,
  /// Use a unit-width bin for each integer in the observed range.
  #[serde(default, skip_serializing_if = "is_false")]
  pub discrete: bool,
  /// Overlay an Epanechnikov density and use the density scale.
  #[serde(default, skip_serializing_if = "is_false")]
  pub kdensity: bool,
}

/// A bounded line graph. The command always uses explicit, non-opening publication.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineCommand {
  pub x_variable: String,
  pub line_variables: Vec<String>,
  pub saving: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
}

/// Parsed `scatter` visualization specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScatterCommand {
  /// The y-axis variable to plot.
  pub y_variable: String,
  /// The x-axis variable to plot.
  pub x_variable: String,
  /// Up to three columns to connect in stable x/row order, without changing data.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub line_variables: Vec<String>,
  /// Optional finite nonnegative y-display amplitude, retained as a numeric literal.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub jitter_y: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  /// Optional file path to save the generated plot.
  pub saving: Option<String>,
  /// Whether to open the generated artifact in the browser/viewer (default true).
  pub open_artifact: bool,
}

/// Parsed `bar` visualization specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BarCommand {
  /// The variable to plot frequency categories for.
  pub variable: String,
  /// Optional file path to save the generated plot.
  pub saving: Option<String>,
  /// Whether to include missing values as a category in the bar chart.
  pub include_missing: bool,
  /// Whether to open the generated artifact in the browser/viewer (default true).
  pub open_artifact: bool,
}

/// The diagnostic plot kinds supported by `bayesplot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BayesPlotKind {
  /// Trace plot of MCMC iterations.
  Trace,
  /// Density plot of posterior draws.
  Density,
  /// Autocorrelation plot across MCMC lags.
  Autocorrelation,
}

impl BayesPlotKind {
  pub fn as_str(self) -> &'static str {
    match self {
      Self::Trace => "trace",
      Self::Density => "density",
      Self::Autocorrelation => "autocorrelation",
    }
  }
}

/// Parsed `bayesplot` visualization specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BayesPlotCommand {
  /// The MCMC diagnostic plot kind (trace, density, or autocorrelation).
  pub kind: BayesPlotKind,
  /// Optional file path to save the generated plot.
  pub saving: Option<String>,
  /// Whether to open the generated artifact in the browser/viewer (default true).
  pub open_artifact: bool,
}

/// The direct comparison forms accepted by `ttest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtestCommand {
  /// The first variable in the comparison.
  pub varname1: String,
  /// The optional second variable for a paired comparison.
  pub varname2: Option<String>,
  /// The optional numeric value, retained as source spelling.
  pub value: Option<String>,
  /// The optional grouping variable for a two-sample comparison.
  pub by_variable: Option<String>,
  /// Whether unequal-variance inference was requested.
  pub welch: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowFilterAction {
  Keep,
  Drop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyntaxOption {
  pub name: String,
  pub value: SyntaxOptionValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum SyntaxOptionValue {
  Flag,
  Number(String),
  String(String),
  Boolean(bool),
  Identifiers(Vec<String>),
  Numbers(Vec<String>),
  Prior(String, String),
}

/// Recognize the single bare detail flag shared by execution and JSON admission.
/// This does not admit grouped summaries or validate a row predicate.
pub fn summarize_detail_requested(options: &[SyntaxOption]) -> bool {
  matches!(options, [SyntaxOption { name, value: SyntaxOptionValue::Flag }] if name == "detail")
}

/// Post-estimation diagnostic syntax; options exist only on applicable variants.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EstatSubcommand {
  Residuals,
  Ovtest,
  HetTest {
    rhs: bool,
    method: HetMethod,
  },
  Margins,
  MarginsAtMeans,
  MultinomialIia {
    excluded_category: i64,
  },
  /// Joint score test for equal slopes across ordered-logit cutpoints.
  ProportionalOdds,
  PhTest {
    scale: crate::CoxTimeScale,
    detail: bool,
  },
  /// One-sided Poisson score test of excess variation in the NB2 direction.
  Overdispersion,
  /// One-sided Poisson score test of excess variation in the NB1 direction.
  OverdispersionNb1,
  /// Average binary response probability change for a retained 0/1 predictor.
  DiscreteMargins {
    variable: String,
  },
  /// Retained-sample probability contrasts for every level of one binary-fit factor.
  FactorMargins {
    variable: String,
  },
  /// Descriptive observed/fitted retained-count bins, ending in >= tail_from.
  CountProbabilities {
    tail_from: usize,
  },
  /// Score-adjusted grouped frequency test after an unclustered NB2 ML fit.
  CountGoodnessOfFit {
    tail_from: usize,
  },
  /// Quantile-grouped Hosmer–Lemeshow test after a binary logit or probit fit.
  BinaryGoodnessOfFit {
    group_count: usize,
  },
  /// Retained-sample binary classification at an inclusive probability cutoff.
  BinaryClassification {
    cutoff: String,
  },
  Gof,
  Did,
  Drdid,
  Dml,
  Bayes,
  Report {
    saving: Option<String>,
    open_artifact: bool,
  },
  SpatialCoordinates {
    latitude: String,
    longitude: String,
    knn: i64,
  },
  SpatialWeights {
    path: String,
    id_variable: String,
    contiguity: SpregressContiguity,
  },
  /// Report variance inflation factors for a linear regression model.
  Vif,
  Condition,
  /// Scalar AR confidence set using the covariance on the retained IV fit; level is a percentage.
  AndersonRubinConfidenceSet {
    level: String,
  },
  /// Project a multi-endogenous joint homoskedastic AR region onto one coefficient.
  AndersonRubinProjectedConfidenceSet {
    coefficient: String,
    level: String,
  },
  /// Homoskedastic subset AR test, matching values in user-supplied name order.
  SubsetAndersonRubin {
    coefficients: Vec<String>,
    null_values: Vec<String>,
  },
  /// Scalar inversion with reduced chi-square degrees of freedom.
  SubsetAndersonRubinConfidenceSet {
    coefficient: String,
    level: String,
  },
  /// Joint homoskedastic Anderson-Rubin null, in endogenous fit order.
  AndersonRubin {
    null_values: Vec<String>,
  },
  /// Report the first-stage diagnostic for an IV model.
  FirstStage,
  /// Compare fixed and updated weights in a clustered panel IV GMM fit.
  GmmCompare {
    table_name: Option<String>,
  },
  /// Report the overidentification diagnostic for an IV model.
  Overid,
  /// Test residual serial correlation after difference GMM.
  DynamicPanelSerialCorrelation,
  /// Report the endogeneity diagnostic for an IV model.
  Endogenous,
  /// Compare fixed- and random-effects panel models.
  Hausman,
}

/// An `estat` form accepted by the language layer; runtime support is
/// subcommand-specific.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstatCommand {
  /// The requested diagnostic subcommand.
  pub subcommand: EstatSubcommand,
}

/// An expression accepted by the bounded eager `assert` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum AssertExpression {
  /// A dataset column reference.
  Identifier(String),
  /// A validated numeric literal preserved as SQL-safe source text.
  Number(String),
  /// A quoted string literal.
  String(String),
  /// An explicit SQL NULL literal.
  Null,
  /// Unary numeric negation.
  UnaryMinus(Box<Self>),
  /// A binary arithmetic or comparison expression.
  Binary {
    /// Left operand.
    left: Box<Self>,
    /// Operator between operands.
    operator: AssertBinaryOperator,
    /// Right operand.
    right: Box<Self>,
  },
}

/// An expression AST shared by data and statistical command forms.
///
/// The parser preserves a broader syntax than each runtime executes. This remains
/// separate from [`AssertExpression`], which models only the bounded predicate forms
/// accepted by `assert` and does not represent function calls.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum GenerateExpression {
  /// A dataset column reference.
  Identifier(String),
  /// A validated numeric literal preserved as source text.
  Number(String),
  /// A quoted string literal.
  String(String),
  /// An explicit SQL NULL literal.
  Null,
  /// Unary numeric negation.
  UnaryMinus(Box<Self>),
  /// A binary arithmetic or comparison expression.
  Binary {
    /// Left operand.
    left: Box<Self>,
    /// Operator between operands.
    operator: GenerateBinaryOperator,
    /// Right operand.
    right: Box<Self>,
  },
  /// A function call with arguments in source order.
  FunctionCall {
    /// Function name as written by the caller.
    name: String,
    /// Arguments in source order.
    arguments: Vec<Self>,
  },
}

/// Operators accepted by [`GenerateExpression::Binary`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenerateBinaryOperator {
  /// Addition.
  Add,
  /// Subtraction.
  Subtract,
  /// Multiplication.
  Multiply,
  /// Division.
  Divide,
  /// Equality.
  Equal,
  /// Inequality.
  NotEqual,
  /// Less-than comparison.
  Less,
  /// Less-than-or-equal comparison.
  LessOrEqual,
  /// Greater-than comparison.
  Greater,
  /// Greater-than-or-equal comparison.
  GreaterOrEqual,
}

/// Operators accepted by [`AssertExpression::Binary`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssertBinaryOperator {
  /// Addition.
  Add,
  /// Subtraction.
  Subtract,
  /// Multiplication.
  Multiply,
  /// Division.
  Divide,
  /// Equality.
  Equal,
  /// Inequality.
  NotEqual,
  /// Less-than comparison.
  Less,
  /// Less-than-or-equal comparison.
  LessOrEqual,
  /// Greater-than comparison.
  Greater,
  /// Greater-than-or-equal comparison.
  GreaterOrEqual,
}

/// A local path or an unvalidated remote URI supplied to `use`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum DataSource {
  LocalPath(String),
  Uri(String),
}

/// Whether a `use` request should load eagerly or build a lazy plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
  Eager,
  Lazy,
}

/// The lazy engine named by a `use` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LazyEngine {
  DuckDb,
  Polars,
}

/// The finite setting names accepted by the syntax-only `set` command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingName {
  /// Select the artifact image format (value validation is deferred).
  GraphFormat,
  /// Select the directory used for generated artifacts (validation is deferred).
  ArtifactDir,
  /// Select whether generated graphs open automatically (validation is deferred).
  GraphOpen,
}

/// One owned `gsort` key and its requested direction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortKey {
  /// The variable spelling after an optional unquoted direction prefix.
  pub variable: String,
  /// Whether the key requests descending order.
  pub descending: bool,
}

/// A value accepted on either side of a bounded `recode` rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum RecodeValue {
  /// A numeric literal preserved as source text.
  Number(String),
  /// A text value, including a parsed unquoted keyword outside its structural
  /// role.
  Text(String),
}

/// One endpoint of an inclusive numeric `recode` range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum RecodeRangeEndpoint {
  /// The lower unbounded endpoint.
  Min,
  /// The upper unbounded endpoint.
  Max,
  /// A numeric endpoint preserved as source text.
  Number(String),
}

/// One input accepted by a bounded `recode` rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum RecodeInput {
  /// A single scalar value.
  Value(RecodeValue),
  /// An inclusive numeric range.
  Range {
    /// The lower endpoint.
    start: RecodeRangeEndpoint,
    /// The upper endpoint.
    end: RecodeRangeEndpoint,
  },
  /// SQL NULL values.
  Missing,
  /// Non-NULL values.
  NonMissing,
  /// The unmatched fallback value.
  Else,
}

/// One ordered bounded `recode` rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecodeRule {
  /// The input values or ranges matched by this rule.
  pub inputs: Vec<RecodeInput>,
  /// The value emitted for a matching row.
  pub output: RecodeValue,
}

/// The mutually exclusive write target for a bounded `recode` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum RecodeTarget {
  /// Append one new output column per source variable.
  Generate { variables: Vec<String> },
  /// Replace the selected source variables in place.
  Replace,
}

impl AssertBinaryOperator {
  /// Return whether this operator produces a boolean comparison.
  pub fn is_comparison(self) -> bool {
    matches!(
      self,
      Self::Equal
        | Self::NotEqual
        | Self::Less
        | Self::LessOrEqual
        | Self::Greater
        | Self::GreaterOrEqual
    )
  }
}

/// A validated, canonical non-negative decimal row limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RowLimit(Box<str>);

impl RowLimit {
  /// Validate an ASCII non-negative integer and remove redundant leading zeros.
  /// No machine-integer conversion is required, so arbitrarily large limits survive.
  pub fn new(value: &str) -> Result<Self, &'static str> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
      return Err("row limit must be a non-negative ASCII decimal integer");
    }
    let canonical = value.trim_start_matches('0');
    Ok(Self(
      if canonical.is_empty() { "0" } else { canonical }.into(),
    ))
  }

  /// Return the canonical ASCII decimal representation without parsing it into
  /// a bounded machine integer.
  pub fn as_decimal(&self) -> &str {
    &self.0
  }
}

impl Default for RowLimit {
  fn default() -> Self {
    Self("5".into())
  }
}

impl TryFrom<String> for RowLimit {
  type Error = &'static str;
  fn try_from(value: String) -> Result<Self, Self::Error> {
    Self::new(&value)
  }
}
impl From<RowLimit> for String {
  fn from(value: RowLimit) -> Self {
    value.0.into()
  }
}

/// Shared check for a user-named session relation, including typed commands.
pub fn validate_table_identifier(table_name: &str) -> Result<(), String> {
  let mut characters = table_name.chars();
  let valid = characters
    .next()
    .is_some_and(|character| character.is_alphabetic() || character == '_')
    && characters.all(|character| character.is_alphanumeric() || character == '_');
  if !valid {
    return Err("sql into table name must be an identifier".into());
  }
  let normalized = table_name.to_ascii_lowercase();
  if normalized == "active" || normalized.starts_with("__tabdat_") {
    return Err(format!(
      "sql into cannot use reserved table name: {table_name}"
    ));
  }
  Ok(())
}

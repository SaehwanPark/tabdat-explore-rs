#![forbid(unsafe_code)]
//! Session coordination over owned domain contracts and narrow effect adapters.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use tabdat_data::*;
pub use tabdat_domain::*;
use tabdat_io::{
  LocalInputFormat, local_input_format, resolve_script_path, validate_local_input_path,
};
use tabdat_language::script::{
  ControlFlowDirective, ScriptBlockState, ScriptContext, ScriptDirective, expand_script_macros,
  parse_control_flow_directive, parse_script_directive, read_script,
};
mod bar;
mod bayes_mcmc;
mod bayes_plot;
mod bayesian_linear;
mod binary;
mod bootstrap;
mod clad;
mod conditional_logit;
mod did;
mod difference_gmm;
mod dml;
mod drdid;
mod estimates;
mod fixed_effects;
mod gaussian_gee;
mod grouped_poisson;
mod imputation;
mod maximum_score;
mod multinomial;
mod nested_logit;
mod poisson_gee;
mod random_effects;
mod regularized;
mod regularized_cv;
mod row_conversion;
use row_conversion::*;
mod condition;
mod control_function;
mod correlate;
mod count;
mod distribution_tests;
mod eiv_logit;
mod heckman;
mod histogram;
mod inspection;
mod iv_probit;
mod labels;
mod linear_prediction;
mod lowess;
mod lpoly;
mod nb2;
mod nls;
mod panel;
mod panel_logit;
mod plotting;
mod poisson;
mod propensity;
mod quantile;
mod regress_design;
mod scripts;
mod spline;
mod statistics;
mod stcif;
mod stcox;
mod streg;
mod sts;
mod stset;
mod sureg;
mod survey;
mod survival_graph;
mod survival_summary;
mod tobit;
mod transforms;
mod truncreg;
mod xtdes;
mod zero_inflated;

struct AffineCombination {
  offset: f64,
  weights: Vec<f64>,
}

/// A session holding optional active metadata and a private DuckDB adapter.
pub struct Session {
  backend: Option<DuckDbBackend>,
  active_dataset: Option<DatasetInfo>,
  active_table_name: Option<String>,
  named_tables: HashMap<String, DatasetInfo>,
  label_metadata: LabelMetadata,
  panels: BTreeMap<Option<String>, PanelMetadata>,
  surveys: BTreeMap<Option<String>, SurveySpecification>,
  survival: BTreeMap<Option<String>, SurvivalDeclaration>,
  estimation: Option<EstimationState>,
  stored_estimates: BTreeMap<String, EstimateSnapshot>,
}

impl Session {
  /// Construct a session without initializing DuckDB.
  pub fn new() -> Self {
    Self {
      backend: None,
      active_dataset: None,
      active_table_name: None,
      named_tables: HashMap::new(),
      label_metadata: LabelMetadata::default(),
      panels: BTreeMap::new(),
      surveys: BTreeMap::new(),
      survival: BTreeMap::new(),
      estimation: None,
      stored_estimates: BTreeMap::new(),
    }
  }
  /// Execute one command supported by this bounded runtime slice.
  pub fn execute(&mut self, command: Command) -> Result<ExecutionResult, RuntimeError> {
    let command_name = command_name(&command);
    match command {
      Command::Use {
        source,
        execution_mode,
        lazy_engine,
        delimiter,
        has_header,
      } => self.execute_use(source, execution_mode, lazy_engine, delimiter, has_header),
      Command::Status => Ok(self.execute_status()),
      Command::Estimates { command } => self.execute_estimates(&command),
      Command::Describe => self.execute_describe(),
      Command::Count => self.execute_count(),
      Command::CountQuery { condition } => self.execute_count_query(condition),
      Command::HetTest { rhs, method } => self.execute_hettest(rhs, method),
      Command::SkTest {
        variables,
        condition,
        adjust,
      } => self.execute_sktest(variables, condition, adjust),
      Command::Condition {
        variables,
        condition,
        include_intercept,
      } => self.execute_condition(variables, condition, include_intercept),
      Command::Correlate {
        variables,
        condition,
        covariance,
      } => self.execute_correlate(variables, condition, covariance),
      Command::Summarize { variables } => self.execute_summarize(variables),
      Command::SummarizeQuery {
        variables,
        condition,
        options,
      } if options.is_empty() || summarize_detail_requested(&options) => {
        self.execute_summary_query(variables, condition, summarize_detail_requested(&options))
      }
      Command::Codebook { variables } => self.execute_codebook(variables),
      Command::Missing { variables } => self.execute_missing(variables),
      Command::Duplicates { variables } => self.execute_duplicates(variables),
      Command::Isid { variables, missok } => self.execute_isid(variables, missok),
      Command::Datasignature => self.execute_datasignature(),
      Command::Assert { expression } => self.execute_assert(expression),
      Command::Generate {
        variable,
        expression,
      } => self.execute_generate(variable, expression),
      Command::Replace {
        variable,
        expression,
        condition,
      } => self.execute_replace(variable, expression, condition),
      Command::Rename { old_name, new_name } => self.execute_rename(old_name, new_name),
      Command::Sort { variables } => self.execute_sort(variables),
      Command::Gsort { keys } => self.execute_gsort(keys),
      Command::Recode {
        variables,
        rules,
        target,
      } => self.execute_recode(variables, rules, target),
      Command::Encode {
        source,
        generate,
        label,
      } => self.execute_encode(source, generate, label),
      Command::Decode { source, generate } => self.execute_decode(source, generate),
      Command::Label { command } => self.execute_label(command),
      Command::Tabulate { command } => self.execute_tabulate(command),
      Command::TabulateQuery {
        command,
        condition,
        aggregation: None,
      } => self.execute_frequency_query(command, condition),
      Command::By { command } => self.execute_by(command),
      Command::Collapse { command } => self.execute_collapse(command),
      Command::RowFilter { action, condition } => self.execute_row_filter(action, condition),
      Command::Keep { variables } => self.execute_keep(variables),
      Command::Drop { variables } => self.execute_drop(variables),
      Command::Select { variables } => self.execute_select(variables),
      Command::Save { path, replace } => self.execute_save(path, replace),
      Command::Export { path, replace } => self.execute_export(path, replace),
      Command::Line { command } => self.execute_line(&command),
      Command::Bar { command } => self.execute_bar(&command),
      Command::BayesPlot { command } => self.execute_bayesplot(&command),
      Command::Scatter { command } => self.execute_scatter(&command),
      Command::Histogram { command } => self.execute_histogram(&command),
      Command::QregPlot { command } => self.execute_qreg_plot(&command),
      Command::Head { limit } => self.execute_head(limit),
      Command::Tail { limit } => self.execute_tail(limit),
      Command::Run { path } => self.execute_run(path),
      Command::Sql { command } => self.execute_sql(&command.query, command.into.as_deref()),
      Command::Join { command } => self.execute_join(&command),
      Command::Append { table_name } => self.execute_append(&table_name),
      Command::Reshape { command } => self.execute_reshape(&command),
      Command::Regress { command } => self.execute_regress(&command),
      Command::RegressQuery { command, condition } => {
        self.execute_regress_query(&command, &condition)
      }
      Command::FracReg { command } => self.execute_fractional(&command),
      Command::EivLogit { command } => self.execute_eiv_logit(&command),
      Command::IvProbit { command } => self.execute_iv_probit(&command),
      Command::CfRegress { command } => self.execute_cfregress(&command),
      Command::IvRegress { command } => self.execute_ivregress(&command),
      Command::Panel { command } => self.execute_panel(command),
      Command::Svyset { command } => self.execute_svyset(command),
      Command::Svy { command } => self.execute_svy(command),
      Command::Sureg { command } => self.execute_sureg(command),
      Command::Reg3 { command } => self.execute_reg3(command),
      Command::SvyRegress { command } => self.execute_svyregress(command, None),
      Command::SvyGlm { command, model } => self.execute_svyregress(command, Some(model)),
      Command::BayesPrefix { command } => self.execute_bayes_mcmc(&command),
      Command::Bayes { command } => self.execute_bayesian_linear(&command),
      Command::Cvlasso { .. } | Command::Cvridge { .. } | Command::Cvelasticnet { .. } => {
        self.execute_regularized_cv(&command)
      }
      Command::Lasso { .. }
      | Command::Ridge { .. }
      | Command::Elasticnet { .. }
      | Command::Postlasso { .. } => self.execute_regularized(&command),
      Command::Dml { command } => self.execute_dml(&command),
      Command::DrDid { command } => self.execute_drdid(&command),
      Command::Did { command } => self.execute_did(&command),
      Command::XtLogit { command } => self.execute_xtlogit(&command),
      Command::XtData { command } => self.execute_xtdata(command),
      Command::XtAbond { mut command } => {
        self.resolve_panel(&mut command.id_variable, &mut command.time_variable);
        self.execute_difference_gmm(&command)
      }
      Command::XtReg { mut command } => {
        self.resolve_panel(&mut command.id_variable, &mut command.time_variable);
        match command.estimator {
          XtRegEstimator::FixedEffects => self.execute_fixed_effects(&command),
          XtRegEstimator::BetweenEffects => self.execute_between_effects(&command),
          XtRegEstimator::HausmanTaylor => self.execute_hausman_taylor(&command),
          XtRegEstimator::RandomEffects
          | XtRegEstimator::RandomEffectsMl
          | XtRegEstimator::RandomEffectsEqualGroupBetween => self.execute_random_effects(&command),
        }
      }
      Command::PsMatch { command } => self.execute_psmatch(command),
      Command::PsBalance { command } => self.execute_psbalance(command),
      Command::XtSum { command } => self.execute_xtsum(command),
      Command::XtDes { command } => self.execute_xtdes(command),
      Command::Bootstrap { command } => self.execute_bootstrap(&command),
      Command::BootstrapDraws {
        command,
        table_name,
      } => self.execute_bootstrap_draws(&command, &table_name),
      Command::GaussianImputation { command } => self.execute_gaussian_imputation(&command),
      Command::PoissonBootstrap { command } => self.execute_poisson_bootstrap(&command),
      Command::ConditionalPoissonBootstrap { command } => {
        self.execute_conditional_poisson_bootstrap(&command)
      }
      Command::GammaPoissonBootstrap { command } => self.execute_gamma_poisson_bootstrap(&command),
      Command::NormalPoissonBootstrap { command } => {
        self.execute_normal_poisson_bootstrap(&command)
      }
      Command::PsMatchBootstrap { command } => self.execute_psmatch_bootstrap(command),
      Command::Ar1GeeBootstrap { command } => self.execute_ar1_gee_bootstrap(&command),
      Command::PooledPivotStability { command } => self.execute_pooled_pivot_stability(&command),
      Command::ExchangeableGeeBootstrap { command } => {
        self.execute_exchangeable_gee_bootstrap(&command)
      }
      Command::QuantileBootstrap { command } => self.execute_quantile_bootstrap(&command),
      Command::Logit { command } => self.execute_logit(&command),
      Command::Probit { command } => self.execute_probit(&command),
      Command::Mlogit { command } => self.execute_mlogit(&command),
      Command::Ologit {
        outcome,
        predictors,
      } => self.execute_ologit(&outcome, &predictors),
      Command::Clogit { command } => self.execute_clogit(&command),
      Command::Nlogit { command } => self.execute_nlogit(&command),
      Command::NlogitNormalizedCommon(command) => self.execute_nlogit_normalized_common(&command),
      Command::Stset { command } => self.execute_stset(command),
      Command::Sts { command } => self.execute_sts(command),
      Command::Stsum { by } => self.execute_stsum(by),
      Command::Stdescribe => self.execute_stdescribe(),
      Command::DeclaredStcox { command } => self.execute_declared_stcox(command),
      Command::DeclaredStreg { command } => self.execute_declared_streg(command),
      Command::Streg { command } => self.execute_streg(&command, false),
      Command::Stcox { command } => self.execute_stcox(&command, false),
      Command::Stcif {
        time_variable,
        cause_variable,
      } => self.execute_stcif(&time_variable, &cause_variable),
      Command::Tobit { command } => self.execute_tobit(&command),
      Command::Truncreg { command } => self.execute_truncreg(&command),
      Command::Heckman { command } => self.execute_heckman(&command),
      Command::Poisson { command } => self.execute_poisson(&command),
      Command::XtPoisson { command } => self.execute_xtpoisson(&command),
      Command::XtGee { command } => self.execute_xtgee(&command),
      Command::XtGeeGaussianLog { command } => self.execute_xtgee_gaussian_log(&command),
      Command::XtGeePoisson { command } => self.execute_xtgee_poisson(&command),
      Command::Nbreg { command } => self.execute_nbreg(&command),
      Command::Hurdle { command } => self.execute_two_part_count(
        count::CountFamily::Hurdle(if command.nb2 {
          tabdat_stats::TwoPartCountLaw::Nb2
        } else {
          tabdat_stats::TwoPartCountLaw::Poisson
        }),
        &command.outcome,
        (&command.predictors, &command.positive_predictors),
        command.include_intercept,
        command.robust,
        command.cluster_variable.as_deref(),
      ),
      Command::Zip { command } => self.execute_two_part_count(
        count::CountFamily::ZeroInflated(tabdat_stats::TwoPartCountLaw::Poisson),
        &command.outcome,
        (&command.predictors, &command.inflate_predictors),
        command.include_intercept,
        command.robust,
        command.cluster_variable.as_deref(),
      ),
      Command::Zinb { command } => self.execute_two_part_count(
        count::CountFamily::ZeroInflated(tabdat_stats::TwoPartCountLaw::Nb2),
        &command.outcome,
        (&command.predictors, &command.inflate_predictors),
        command.include_intercept,
        command.robust,
        command.cluster_variable.as_deref(),
      ),
      Command::Clad { command } => self.execute_clad(&command),
      Command::Qreg { command } => self.execute_qreg(&command),
      Command::Sqreg { command } => self.execute_sqreg(&command),
      Command::MaximumScore { command } => self.execute_maximum_score(&command),
      Command::Nl { command } => self.execute_nls(&command),
      Command::Lowess { command } => self.execute_lowess(&command),
      Command::Lpoly { command } => self.execute_lpoly(&command),
      Command::Mkspline { command } => self.execute_mkspline(&command),
      Command::PredictEquation { command, equation } => {
        if matches!(self.estimation, Some(EstimationState::BayesMcmcFit(_))) {
          self.execute_bayes_mcmc_prediction(&command, Some(&equation))
        } else {
          self.execute_sur_prediction(&command, Some(&equation))
        }
      }
      Command::Predict { command } => self.execute_predict(&command),
      Command::Lincom { command } => self.execute_lincom(&command),
      Command::Test { command } => self.execute_test(&command),
      Command::Ttest { command } => self.execute_ttest(&command),
      Command::Estat { command } => self.execute_estat(&command),
      _ => Err(RuntimeError::UnsupportedCommand { name: command_name }),
    }
  }
  fn linear_state(&self) -> Option<&LinearRegressionState> {
    self.estimation.as_ref().and_then(EstimationState::linear)
  }
  fn linear_inference_result(&self) -> Option<&tabdat_stats::LeastSquaresResult> {
    if let Some(EstimationState::FixedEffects(state)) = &self.estimation {
      Some(&state.result.within)
    } else if let Some(EstimationState::BetweenEffects(state)) = &self.estimation {
      Some(&state.result.regression)
    } else {
      self.linear_state().map(|state| &state.result)
    }
  }
  fn linear_inference_model(&self) -> Option<tabdat_stats::PostEstimationModel> {
    if let Some(EstimationState::DidFit(fit)) = &self.estimation {
      return Some(fit.inference_model());
    }
    if let Some(EstimationState::FixedEffects(state)) = &self.estimation
      && let Some(model) = &state.result.normalized_level
    {
      return Some(model.clone());
    }
    self
      .linear_inference_result()
      .map(tabdat_stats::PostEstimationModel::from_least_squares)
  }
  /// Read an owned domain snapshot without initializing a backend.
  pub fn state(&self) -> ExecutionState {
    ExecutionState {
      active_dataset: self.active_dataset.clone(),
      active_table_name: self.active_table_name.clone(),
      named_tables: self
        .named_tables
        .iter()
        .map(|(name, dataset)| (name.clone(), dataset.clone()))
        .collect(),
      labels: self.label_metadata.clone(),
      panel: self.active_panel().cloned(),
      survey: self.active_survey().cloned(),
      survival: self.active_survival().cloned(),
      named_survival: self
        .survival
        .iter()
        .filter_map(|(k, v)| k.as_ref().map(|key| (key.clone(), v.clone())))
        .collect(),
      named_surveys: self
        .surveys
        .iter()
        .filter_map(|(k, v)| k.as_ref().map(|key| (key.clone(), v.clone())))
        .collect(),
      named_panels: self
        .panels
        .iter()
        .filter_map(|(k, v)| k.as_ref().map(|key| (key.clone(), v.clone())))
        .collect(),
      estimation: self.estimation.clone(),
      stored_estimates: self.stored_estimates.clone(),
      ..ExecutionState::default()
    }
  }
  /// Report initialized heavyweight capabilities without initializing them.
  pub fn initialized_capabilities(&self) -> &[Capability] {
    if self.backend.is_some() {
      &[Capability::Data]
    } else {
      &[]
    }
  }

  /// Return the currently published dataset metadata, if any.
  pub fn active_dataset(&self) -> Option<&DatasetInfo> {
    self.active_dataset.as_ref()
  }
  /// Return the result from the current regression attempt, if any.
  /// A new attempt clears the prior result before validation begins.
  pub fn last_regression(&self) -> Option<&tabdat_stats::LeastSquaresResult> {
    self.linear_state().map(|state| &state.result)
  }
  /// Return the currently published named table registry.
  pub fn named_tables(&self) -> &HashMap<String, DatasetInfo> {
    &self.named_tables
  }
  /// Return the name of the currently active named table, if active dataset was loaded from one.
  pub fn active_table_name(&self) -> Option<&str> {
    self.active_table_name.as_deref()
  }
  /// Return the currently published session-local label metadata, if any.
  pub fn active_label_metadata(&self) -> Option<&LabelMetadata> {
    (!self.label_metadata.is_empty()).then_some(&self.label_metadata)
  }
}

impl Default for Session {
  fn default() -> Self {
    Self::new()
  }
}

fn command_name(command: &Command) -> &'static str {
  command.name()
}

#[cfg(test)]
mod tests;

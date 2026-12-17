//! JSON result envelopes for the bounded CLI execution surface.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde_json::{Number, Value, json};
use tabdat_domain::{
  CellValue, CodebookResult, CollapseStatistic, DatasetInfo, ExecutionResult, LoadResult,
  MissingResult, PreviewResult, RegressionResult, SummarizeResult, SummaryRow, TtestGroupStats,
  TtestResult, summarize_detail_requested,
};
use tabdat_language::{Command, EstatCommand, EstatSubcommand, ExecutionMode, LazyEngine};

use tabdat_stats::CoxTies;

use crate::catalog::ResultEnvelope;

pub const BATCH_UNSUPPORTED_MESSAGE: &str = "--json has no supported result contract for this command in batch mode; use --json --help-topic COMMAND for syntax, then see docs/reference/command-results.md for supported options";
pub const SCRIPT_UNSUPPORTED_MESSAGE: &str = "--json has no supported result contract for this command in script mode; use --json --help-topic COMMAND for syntax, then see docs/reference/command-results.md for supported options";

fn binary_wald_json(test: Option<&tabdat_domain::BinaryOmnibusWald>) -> Value {
  test.map_or(Value::Null, |test| {
    json!({
      "null_hypothesis": "all_non_intercept_coefficients_zero",
      "statistic": test.statistic,
      "degrees_of_freedom": test.degrees_of_freedom,
      "p_value": test.p_value,
      "reference_distribution": test.statistic.map(|_| "asymptotic_chi_square"),
      "unavailable_reason": test.unavailable_reason,
    })
  })
}

fn add_frailty_predictions(data: &mut Value, kind: tabdat_stats::FrailtyDistribution) {
  data["frailty"] = json!(match kind {
    tabdat_stats::FrailtyDistribution::InverseGaussian => "inverse_gaussian_unshared_mean_one",
    tabdat_stats::FrailtyDistribution::Gamma => "gamma_unshared_mean_one",
  });
  data["prediction_scope"] = json!("population_marginal_not_posterior_frailty_effects");
  data["prediction_labels"] = json!({
    "xb": "conditional_ph_index",
    "hazard": "marginal_population_hazard",
    "cumhaz": "marginal_population_cumulative_hazard",
    "survival": "marginal_population_survival"
  });
}

fn add_count_cluster_metadata(
  data: &mut Value,
  cluster: Option<&tabdat_domain::BinaryCluster>,
  covariance: &str,
) {
  if let Some(c) = cluster {
    data["covariance"] = json!(covariance);
    data["cluster"] = json!({"variable": c.variable, "group_count": c.group_count,
      "finite_sample_multiplier": c.group_count as f64/(c.group_count-1) as f64,
      "independence_assumption": "across_clusters"});
  }
}

/// Whether this command can execute in the JSON batch CLI. `run` streams
/// supported script leaves without a container envelope; `exit` has no result.
/// ByResult retains native grouped AVG semantics; it is not a finite-sample
/// SummarizeResult. Conditional/option-bearing grouped summaries stay unsupported.
pub fn supports_batch_command(command: &Command) -> bool {
  match command {
    Command::HetTest { .. }
    | Command::SkTest { .. }
    | Command::Condition { .. }
    | Command::Correlate { .. }
    | Command::PsMatch { .. }
    | Command::PsBalance { .. }
    | Command::Panel { .. }
    | Command::Svyset { .. }
    | Command::Svy { .. }
    | Command::SvyRegress { .. }
    | Command::SvyGlm { .. }
    | Command::Sureg { .. }
    | Command::Reg3 { .. }
    | Command::BayesPrefix { .. }
    | Command::Lasso { .. }
    | Command::Ridge { .. }
    | Command::Elasticnet { .. }
    | Command::Postlasso { .. }
    | Command::Cvlasso { .. }
    | Command::Cvridge { .. }
    | Command::Cvelasticnet { .. }
    | Command::Bayes { .. }
    | Command::Dml { .. }
    | Command::DrDid { .. }
    | Command::Did { .. }
    | Command::XtLogit { .. }
    | Command::XtData { .. }
    | Command::XtSum { .. }
    | Command::XtDes { .. } => true,
    Command::Heckman { .. } => true,
    Command::TabulateQuery {
      command,
      aggregation: None,
      ..
    } => command.row_variables.len() == 1 && command.column_variables.len() <= 1,
    Command::Collapse { command } => matches!(
      command.statistic,
      CollapseStatistic::Count | CollapseStatistic::Mean
    ),
    Command::SummarizeQuery { options, .. } => {
      options.is_empty() || summarize_detail_requested(options)
    }
    Command::By { command } => matches!(
      command.command.as_ref(),
      Command::Count | Command::Summarize { .. }
    ),
    Command::IvRegress { command } => {
      command.estimator == tabdat_domain::IvEstimator::TwoStageLeastSquares
        || (command.estimator == tabdat_domain::IvEstimator::GeneralizedMethodOfMoments
          && (command.cluster_variable.is_some() != command.robust))
    }
    Command::XtReg { .. } => true,
    Command::XtAbond { .. } => true,
    Command::Status
    | Command::GaussianImputation { .. }
    | Command::RegressQuery { .. }
    | Command::CountQuery { .. }
    | Command::Assert { .. }
    | Command::Datasignature
    | Command::Duplicates { .. }
    | Command::Isid { .. }
    | Command::RowFilter { .. }
    | Command::Reshape { .. }
    | Command::Append { .. }
    | Command::Join { .. }
    | Command::Sql { .. }
    | Command::Encode { .. }
    | Command::Decode { .. }
    | Command::Label { .. }
    | Command::Recode { .. }
    | Command::Rename { .. }
    | Command::Sort { .. }
    | Command::Gsort { .. }
    | Command::Use { .. }
    | Command::Generate { .. }
    | Command::Replace { .. }
    | Command::Keep { .. }
    | Command::Drop { .. }
    | Command::Select { .. }
    | Command::Save { .. }
    | Command::Export { .. }
    | Command::Line { .. }
    | Command::Bar { .. }
    | Command::BayesPlot { .. }
    | Command::Scatter { .. }
    | Command::Histogram { .. }
    | Command::QregPlot { .. }
    | Command::MaximumScore { .. }
    | Command::Estimates { .. }
    | Command::Describe
    | Command::Count
    | Command::Codebook { .. }
    | Command::Summarize { .. }
    | Command::Missing { .. }
    | Command::Tabulate { .. }
    | Command::Head { .. }
    | Command::Tail { .. }
    | Command::Regress { .. }
    | Command::Bootstrap { .. }
    | Command::BootstrapDraws { .. }
    | Command::PoissonBootstrap { .. }
    | Command::ConditionalPoissonBootstrap { .. }
    | Command::GammaPoissonBootstrap { .. }
    | Command::NormalPoissonBootstrap { .. }
    | Command::Ar1GeeBootstrap { .. }
    | Command::PooledPivotStability { .. }
    | Command::ExchangeableGeeBootstrap { .. }
    | Command::PsMatchBootstrap { .. }
    | Command::QuantileBootstrap { .. }
    | Command::Logit { .. }
    | Command::Probit { .. }
    | Command::Mlogit { .. }
    | Command::Ologit { .. }
    | Command::Clogit { .. }
    | Command::XtPoisson { .. }
    | Command::XtGee { .. }
    | Command::XtGeeGaussianLog { .. }
    | Command::XtGeePoisson { .. }
    | Command::Nlogit { .. }
    | Command::NlogitNormalizedCommon(..)
    | Command::Tobit { .. }
    | Command::Stdescribe
    | Command::Stsum { .. }
    | Command::Sts { .. }
    | Command::Stset { .. }
    | Command::DeclaredStreg { .. }
    | Command::DeclaredStcox { .. }
    | Command::Streg { .. }
    | Command::Stcox { .. }
    | Command::Stcif { .. }
    | Command::Truncreg { .. }
    | Command::Poisson { .. }
    | Command::Nbreg { .. }
    | Command::Hurdle { .. }
    | Command::Zip { .. }
    | Command::Zinb { .. }
    | Command::IvProbit { .. }
    | Command::FracReg { .. }
    | Command::EivLogit { .. }
    | Command::CfRegress { .. }
    | Command::Clad { .. }
    | Command::Qreg { .. }
    | Command::Sqreg { .. }
    | Command::Nl { .. }
    | Command::Lowess { .. }
    | Command::Lpoly { .. }
    | Command::Mkspline { .. }
    | Command::Predict { .. }
    | Command::PredictEquation { .. }
    | Command::Lincom { .. }
    | Command::Test { .. }
    | Command::Ttest { .. }
    | Command::Estat {
      command:
        EstatCommand {
          subcommand:
            EstatSubcommand::HetTest { .. }
            | EstatSubcommand::Bayes
            | EstatSubcommand::Dml
            | EstatSubcommand::Drdid
            | EstatSubcommand::Did
            | EstatSubcommand::Condition
            | EstatSubcommand::Vif
            | EstatSubcommand::AndersonRubin { .. }
            | EstatSubcommand::AndersonRubinConfidenceSet { .. }
            | EstatSubcommand::AndersonRubinProjectedConfidenceSet { .. }
            | EstatSubcommand::SubsetAndersonRubin { .. }
            | EstatSubcommand::SubsetAndersonRubinConfidenceSet { .. }
            | EstatSubcommand::FirstStage
            | EstatSubcommand::GmmCompare { .. }
            | EstatSubcommand::Overid
            | EstatSubcommand::DynamicPanelSerialCorrelation
            | EstatSubcommand::Hausman
            | EstatSubcommand::Endogenous
            | EstatSubcommand::Margins
            | EstatSubcommand::MarginsAtMeans
            | EstatSubcommand::MultinomialIia { .. }
            | EstatSubcommand::PhTest { .. }
            | EstatSubcommand::ProportionalOdds
            | EstatSubcommand::Overdispersion
            | EstatSubcommand::OverdispersionNb1
            | EstatSubcommand::DiscreteMargins { .. }
            | EstatSubcommand::FactorMargins { .. }
            | EstatSubcommand::CountProbabilities { .. }
            | EstatSubcommand::CountGoodnessOfFit { .. }
            | EstatSubcommand::Gof
            | EstatSubcommand::BinaryGoodnessOfFit { .. }
            | EstatSubcommand::BinaryClassification { .. },
          ..
        },
    }
    | Command::Exit
    | Command::Run { .. } => true,
    _ => false,
  }
}

/// Whether a script command can execute without producing an unsupported JSON
/// success result. Scripts share the batch admission policy, including `run`
/// containers (whose leaves are checked individually) and result-free `exit`.
pub fn supports_script_command(command: &Command) -> bool {
  supports_batch_command(command)
}

fn subset_ar_json(mut data: Value) -> Value {
  data["test"] = json!("anderson_rubin_subset");
  data["covariance"] = json!("homoskedastic");
  data["reference_distribution"] = json!("asymptotic_chi_square_upper_bound");
  data["weak_iv_robust"] = json!(true);
  data["endogenous_nuisance_policy"] = json!("minimize_joint_ratio_under_null");
  data["assumptions"] = json!(
    "iid_valid_instruments_correct_linear_model_joint_conditional_homoskedasticity_of_structural_and_nuisance_reduced_form_errors"
  );
  data
}

fn regularized_json(r: &tabdat_stats::RegularizedResult) -> Value {
  use tabdat_stats::RegularizedEstimator::Postlasso;
  let mut data = serde_json::to_value(r).expect("finite regularized result");
  if let Some(sample) = &r.sample {
    data["sample"] = json!({"total_observations":sample.total_observations,"dropped_observations":sample.dropped_observations});
  }
  data["solver"] = json!(if r.sweeps.is_some() {
    "cyclic_coordinate_descent"
  } else {
    "jacobi_svd"
  });
  data["inference"] = json!((r.estimator == Postlasso).then_some("fixed_selected_design_only"));

  data
}

fn quantile_bootstrap_json(
  result: &tabdat_stats::QuantileBootstrapResult,
) -> (Value, &'static str) {
  let mut data = serde_json::to_value(result).expect("finite quantile bootstrap");
  data["estimator"] = if result.cluster_count.is_some() {
    json!("whole_cluster_pairs_bootstrap_joint_quantiles")
  } else {
    json!("iid_pairs_bootstrap_joint_quantiles")
  };
  data["seed"] = json!(result.seed.to_string());
  data["sample"] = match &result.sample {
    Some(s) => {
      json!({"total_observations":s.total_observations,"dropped_observations":s.dropped_observations})
    }
    None => Value::Null,
  };
  data["covariance_convention"] = if result.cluster_count.is_some() {
    json!("common_whole_cluster_pairs_b_minus_1")
  } else {
    json!("common_iid_pairs_b_minus_1")
  };
  data["simultaneous_coverage"] = json!(false);
  (data, "QuantileBootstrapResult")
}

fn ar1_gee_bootstrap_json(
  result: &tabdat_stats::Ar1GaussianGeeBootstrapResult,
) -> (Value, &'static str) {
  let mut data = serde_json::to_value(result).expect("finite AR(1) GEE bootstrap result");
  data["estimator"] = json!("cluster_pairs_bootstrap_gaussian_ar1_gee");
  data["seed"] = json!(result.seed.to_string());
  data["sample"] = json!({"total_observations":result.sample.total_observations,"dropped_observations":result.sample.dropped_observations});
  data["cluster_count"] = json!(result.cluster_labels.len());
  data["cluster_order"] = json!("first_seen_complete_case");
  data["cluster_index_base"] = json!(0);
  data["covariance_convention"] = json!("whole_cluster_pairs_b_minus_1");
  (data, "Ar1GaussianGeeBootstrapResult")
}

fn exchangeable_gee_bootstrap_json(
  result: &tabdat_stats::ExchangeableGaussianGeeBootstrapResult,
) -> (Value, &'static str) {
  let mut data =
    serde_json::to_value(result).expect("finite exchangeable Gaussian GEE bootstrap result");
  data["estimator"] = json!("cluster_pairs_bootstrap_gaussian_exchangeable_gee");
  data["seed"] = json!(result.seed.to_string());
  data["sample"] = json!({"total_observations":result.sample.total_observations,"dropped_observations":result.sample.dropped_observations});
  data["cluster_count"] = json!(result.cluster_labels.len());
  data["cluster_order"] = json!("first_seen_complete_case");
  data["cluster_index_base"] = json!(0);
  data["covariance_convention"] = json!("whole_cluster_pairs_b_minus_1");
  (data, "ExchangeableGaussianGeeBootstrapResult")
}

fn cluster_bootstrap_json(result: &tabdat_domain::ClusterBootstrapOlsResult) -> Value {
  let mut data = bootstrap_json(&result.bootstrap);
  data["estimator"] = json!("cluster_pairs_bootstrap_ols");
  data["cluster_count"] = json!(result.cluster_count);
  data["cluster_sizes"] = json!(result.cluster_sizes);
  data["cluster_order"] = json!("first_seen_complete_case");
  data["replicate_observation_counts"] = json!(result.replicate_observation_counts);
  data
}

fn bootstrap_json(result: &tabdat_domain::BootstrapOlsResult) -> Value {
  let mut data = serde_json::to_value(result).expect("finite bootstrap result");
  data["estimator"] = json!("iid_pairs_bootstrap_ols");
  data["estimate_se_ratios"] =
    crate::bootstrap_ratios::json_ratios(&result.coefficients, result.predictors.len());
  // Decimal text preserves every u64 seed in JavaScript/IEEE754 consumers.
  data["seed"] = json!(result.seed.to_string());
  data["sample"] = match &result.sample {
    Some(s) => {
      json!({"total_observations":s.total_observations,"dropped_observations":s.dropped_observations})
    }
    None => Value::Null,
  };
  data
}

/// Serialize owned execution results using the stable versioned CLI envelope.
/// CLI callers must apply command admission first: shared DTOs (such as ByResult)
/// do not imply that every command producing them is supported in JSON execution.
///
/// `None` means there is no leaf envelope: control containers such as `run`
/// are handled by the caller; other unsupported commands must be rejected before
/// execution by [`supports_batch_command`].
pub fn serialize_execution_result(result: &ExecutionResult) -> Option<String> {
  let (data, result_type) = match result {
    ExecutionResult::Clad(result) => {
      let mut data = serde_json::to_value(result).expect("finite CLAD result");
      data["estimator"] = json!("local_iteratively_trimmed_lower_censored_lad");
      data["rng"] = json!(tabdat_stats::BOOTSTRAP_RNG);
      data["seed"] = json!(result.seed.to_string());
      data["confidence_level"] = json!(95);
      data["include_intercept"] = json!(true);
      data["covariance"] = json!("iid_pairs_b_minus_1");
      data["interval_method"] = json!("symmetric_t_b_minus_1_percentile_and_bc_type_2");
      data["index_base"] = json!(0);
      data["index_population"] = json!("ordered_complete_cases");
      (data, "CladResult")
    }
    ExecutionResult::Quantile(result) => {
      let mut data = serde_json::to_value(result).expect("finite quantile result");
      data["estimator"] = json!("linear_conditional_quantile");
      data["covariance"] = json!(match &result.sandwich {
        None => "iid_location_hall_sheather_residual_spacing",
        Some(s) if s.cluster_variable.is_some() => "cluster_cr0_hall_sheather_uniform_kernel",
        Some(_) => "robust_hc0_hall_sheather_uniform_kernel",
      });
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95);
      data["solver"] = json!("clarabel_0.11.1_rust_qdldl_dual_lp_qr_polish");
      data["sample"] = result.sample.as_ref().map_or(Value::Null,|s|json!({"total_observations":s.total_observations,"dropped_observations":s.dropped_observations}));
      (data, "QuantileRegressionResult")
    }
    ExecutionResult::MaximumScore(fit) => {
      let mut data = serde_json::to_value(fit).expect("finite maximum-score result");
      data["estimator"] = json!("binary_maximum_score_exhaustive_one_predictor");
      data["coefficient_normalization"] = json!("euclidean_unit_norm");
      data["inference"] = json!("not_provided");
      data["probability_predictions"] = json!(false);
      data["sample"] = json!({
        "retained_observations": fit.sample.retained_count(),
        "total_observations": fit.sample.total_observations,
        "dropped_observations": fit.sample.dropped_observations,
      });
      (data, "MaximumScoreResult")
    }
    ExecutionResult::JointQuantile(result) => {
      let (mut data, _) = quantile_bootstrap_json(&result.bootstrap);
      data["equations"] = json!(result.equations);
      data["inference_df"] = json!(result.inference_df);
      data["restriction_reference"] = json!("student_t_and_wald_f");
      data["approximate_inference"] = json!(true);
      data["inference_df_rule"] = if result.bootstrap.cluster_count.is_some() {
        json!("clusters_minus_one")
      } else {
        json!("observations_minus_parameters_per_equation")
      };
      (data, "JointQuantileResult")
    }
    ExecutionResult::QuantileBootstrap(result) => quantile_bootstrap_json(result),
    ExecutionResult::Ar1GeeBootstrap(result) => ar1_gee_bootstrap_json(result),
    ExecutionResult::PooledPivotStability(result) => {
      let mut data = json!(result);
      data["estimator"] = json!("pooled_pivot_gee_resampling_diagnostic");
      data["seed"] = json!(result.seed.to_string());
      data["cluster_count"] = json!(result.cluster_labels.len());
      data["cluster_order"] = json!("first_seen_complete_case");
      data["cluster_index_base"] = json!(0);
      data["bootstrap_inference"] = json!(false);
      (data, "PooledPivotStabilityResult")
    }
    ExecutionResult::ExchangeableGeeBootstrap(result) => exchangeable_gee_bootstrap_json(result),
    ExecutionResult::NormalPoissonBootstrap(result) => {
      let mut data = serde_json::to_value(result).expect("finite normal Poisson bootstrap result");
      data["estimator"] = json!("cluster_pairs_bootstrap_normal_poisson_re");
      data["random_effect_distribution"] = json!("mean_zero_normal_log_effect");
      data["estimate_se_ratios"] =
        crate::bootstrap_ratios::json_ratios(&result.coefficients, result.predictors.len());
      data["seed"] = json!(result.seed.to_string());
      data["sample"] = json!({"total_observations":result.sample.total_observations,"dropped_observations":result.sample.dropped_observations});
      data["cluster_count"] = json!(result.cluster_labels.len());
      data["cluster_order"] = json!("first_seen_complete_case");
      data["cluster_index_base"] = json!(0);
      data["covariance_convention"] = json!("whole_cluster_pairs_b_minus_1");
      (data, "NormalPoissonBootstrapResult")
    }
    ExecutionResult::GammaPoissonBootstrap(result) => {
      let mut data = serde_json::to_value(result).expect("finite shared-gamma bootstrap result");
      data["estimator"] = json!("cluster_pairs_bootstrap_shared_gamma_poisson_re");
      data["estimate_se_ratios"] =
        crate::bootstrap_ratios::json_ratios(&result.coefficients, result.predictors.len());
      data["seed"] = json!(result.seed.to_string());
      data["sample"] = json!({"total_observations":result.sample.total_observations,"dropped_observations":result.sample.dropped_observations});
      data["cluster_count"] = json!(result.cluster_labels.len());
      data["cluster_order"] = json!("first_seen_complete_case");
      data["cluster_index_base"] = json!(0);
      data["covariance_convention"] = json!("whole_cluster_pairs_b_minus_1");
      (data, "GammaPoissonBootstrapResult")
    }
    ExecutionResult::ConditionalPoissonBootstrap(result) => {
      let mut data =
        serde_json::to_value(result).expect("finite conditional Poisson bootstrap result");
      data["estimator"] = json!("cluster_pairs_bootstrap_conditional_poisson_fe");
      data["estimate_se_ratios"] =
        crate::bootstrap_ratios::json_ratios(&result.coefficients, result.predictors.len());
      data["seed"] = json!(result.seed.to_string());
      data["sample"] = json!({"total_observations":result.sample.total_observations,"dropped_observations":result.sample.dropped_observations});
      data["cluster_count"] = json!(result.cluster_labels.len());
      data["cluster_order"] = json!("first_seen_positive_total_complete_case");
      data["cluster_index_base"] = json!(0);
      data["covariance_convention"] = json!("whole_cluster_pairs_b_minus_1");
      (data, "ConditionalPoissonBootstrapResult")
    }
    ExecutionResult::ClusterPoissonBootstrap(result) => {
      let mut data = serde_json::to_value(result).expect("finite Poisson bootstrap result");
      data["estimator"] = json!("cluster_pairs_bootstrap_poisson");
      data["estimate_se_ratios"] =
        crate::bootstrap_ratios::json_ratios(&result.coefficients, result.predictors.len());
      data["seed"] = json!(result.seed.to_string());
      data["sample"] = result.sample.as_ref().map_or(Value::Null, |s| json!({"total_observations":s.total_observations,"dropped_observations":s.dropped_observations}));
      data["cluster_count"] = json!(result.cluster_labels.len());
      data["cluster_order"] = json!("first_seen_complete_case");
      data["cluster_index_base"] = json!(0);
      data["covariance_convention"] = json!("whole_cluster_pairs_b_minus_1");
      (data, "ClusterBootstrapPoissonResult")
    }
    ExecutionResult::ClusterBootstrap(result) => {
      (cluster_bootstrap_json(result), "ClusterBootstrapOlsResult")
    }
    ExecutionResult::BootstrapDraws(result) => {
      let (mut data, kind) = match &result.report {
        tabdat_domain::BootstrapDrawsReport::Quantile(r) => quantile_bootstrap_json(r),
        tabdat_domain::BootstrapDrawsReport::Ar1Gee(r) => ar1_gee_bootstrap_json(r),
        tabdat_domain::BootstrapDrawsReport::ExchangeableGee(r) => {
          exchangeable_gee_bootstrap_json(r)
        }
        tabdat_domain::BootstrapDrawsReport::Ols(r) => (bootstrap_json(r), "BootstrapOlsResult"),
        tabdat_domain::BootstrapDrawsReport::ClusterOls(r) => {
          (cluster_bootstrap_json(r), "ClusterBootstrapOlsResult")
        }
      };
      data["coefficient_draws"] = json!({
        "table_name": result.table_name, "dataset": dataset_info_data(&result.dataset),
        "replicate_base": 1, "coefficient_index_base": 0,
      });
      (data, kind)
    }
    ExecutionResult::Bootstrap(result) => {
      let data = bootstrap_json(result);
      (data, "BootstrapOlsResult")
    }
    ExecutionResult::RobustEndogeneity(result) => {
      let mut data = serde_json::to_value(result).expect("finite robust endogeneity result");
      data["test"] = json!("endogeneity_augmented_regression_robust_wald");
      data.as_object_mut().unwrap().remove("covariance_type");
      data["covariance"] = json!(match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "robust_hc1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "homoskedastic".to_owned(),
      });
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["null_scope"] = json!("all_endogenous_joint");
      data["null_hypothesis"] = json!("all_declared_endogenous_regressors_exogenous");
      data["weak_iv_robust"] = json!(false);
      data["assumptions"] = json!(
        "valid_instruments_maintained_linear_model_strong_identification_independent_rows_or_independent_clusters_many_clusters_required_no_few_cluster_guarantee"
      );
      (data, "RobustEndogeneityResult")
    }
    ExecutionResult::ClassicalPanelHausman(result) => {
      let mut data = serde_json::to_value(result).expect("finite classical panel Hausman result");
      data["test"] = json!("classical_panel_fe_re_covariance_difference");
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["covariance"] = json!("model_based_nonrobust");
      data["assumptions"] =
        json!("re_efficiency_under_null_and_independent_units; not_cluster_robust");
      (data, "ClassicalPanelHausmanResult")
    }
    ExecutionResult::JointPanelHausman(result) => {
      let mut data = serde_json::to_value(result).expect("finite joint panel Hausman result");
      data["test"] = json!("joint_panel_fe_re_covariance_difference");
      data["covariance"] = json!("model_based_nonrobust");
      (data, "JointPanelHausmanResult")
    }
    ExecutionResult::FirstStage(report) => {
      let mut data = json!(report);
      data["test"] = json!(match report.covariance.as_str() {
        "nonrobust" => "classical_excluded_instrument_partial_f",
        "robust" => "hc1_excluded_instrument_wald_f",
        _ => "cr1_excluded_instrument_wald_f",
      });
      data["reference_distribution"] = json!("f");
      data["minimum_eigenvalue_method"] = json!("cragg_donald_f");
      data["weak_iv_robust"] = json!(false);
      (data, "FirstStageResult")
    }
    ExecutionResult::WuHausman(result) => {
      let mut data = serde_json::to_value(result).expect("finite Wu-Hausman result");
      data["test"] = json!("wu_hausman_augmented_regression_f");
      data["covariance"] = json!("homoskedastic");
      data["null_scope"] = json!("all_endogenous_joint");
      data["null_hypothesis"] = json!("all_declared_endogenous_regressors_exogenous");
      data["weak_iv_robust"] = json!(false);
      data["assumptions"] = json!(
        "valid_instruments_homoskedastic_errors_maintained_model_strong_identification_exact_F_requires_conditional_normality"
      );
      (data, "WuHausmanResult")
    }
    ExecutionResult::RobustOveridScore(result) => {
      let mut data = serde_json::to_value(result).expect("finite robust overidentification score");
      data["test"] = json!("wooldridge_residualized_instrument_overid_score");
      let clustered = result.cluster_variable.is_some();
      data["covariance"] = json!(if clustered {
        "one_way_cluster_uncentered_group_score_opg_cr0"
      } else {
        "independent_row_uncentered_score_opg"
      });
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["weak_iv_robust"] = json!(false);
      data["null_hypothesis"] = json!("overidentifying_restrictions_hold_given_maintained_model");
      data["assumptions"] = json!(if clustered {
        "independent_clusters_many_groups_correctly_specified_maintained_model_valid_instruments_under_null_strong_identification_no_few_cluster_guarantee"
      } else {
        "independent_rows_correctly_specified_maintained_model_valid_instruments_under_null_strong_identification"
      });
      (data, "RobustOveridScoreResult")
    }
    ExecutionResult::Sargan(result) => {
      let mut data = serde_json::to_value(result).expect("finite Sargan result");
      data["test"] = json!("sargan_n_r_squared");
      data["covariance"] = json!("homoskedastic");
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["weak_iv_robust"] = json!(false);
      data["null_hypothesis"] = json!("overidentifying_restrictions_hold_given_maintained_model");
      data["assumptions"] =
        json!("homoskedastic_errors_correctly_specified_maintained_model_strong_identification");
      (data, "SarganResult")
    }
    ExecutionResult::AndersonRubinConfidenceSet(result) => {
      let mut data = serde_json::to_value(result).expect("serializable AR confidence set");
      data["test"] = json!("anderson_rubin_scalar_confidence_set");
      data["covariance"] = json!("homoskedastic");
      data["weak_iv_robust"] = json!(true);
      data["endogenous_nuisance_policy"] = json!("none_single_endogenous_only");
      data["assumptions"] =
        json!("valid_instruments_homoskedastic_errors_exact_F_requires_conditional_normality");
      (data, "AndersonRubinConfidenceSet")
    }
    ExecutionResult::RobustAndersonRubinConfidenceSet(result) => {
      let mut data = serde_json::to_value(result).expect("serializable robust AR confidence set");
      data["test"] = json!("anderson_rubin_scalar_robust_confidence_set");
      data.as_object_mut().unwrap().remove("covariance_type");
      data["covariance"] = json!(match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "robust_hc1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "homoskedastic".to_owned(),
      });
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["weak_iv_robust"] = json!(true);
      data["endogenous_nuisance_policy"] = json!("none_single_endogenous_only");
      data["assumptions"] = json!(
        "valid_instruments_correct_linear_model_independent_rows_or_independent_clusters_many_clusters_required_no_few_cluster_guarantee"
      );
      (data, "RobustAndersonRubinConfidenceSet")
    }
    ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(result) => {
      let mut data = serde_json::to_value(result)
        .expect("serializable robust multiple-instrument AR confidence set");
      data["test"] = json!("anderson_rubin_multiple_instrument_robust_confidence_set");
      data.as_object_mut().unwrap().remove("covariance_type");
      data["covariance"] = json!(match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "robust_hc1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "homoskedastic".to_owned(),
      });
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["weak_iv_robust"] = json!(true);
      data["endogenous_nuisance_policy"] = json!("none_single_endogenous_only");
      data["assumptions"] = json!(
        "valid_instruments_correct_linear_model_independent_rows_or_independent_clusters_many_clusters_required_no_few_cluster_guarantee"
      );
      (data, "RobustMultipleInstrumentAndersonRubinConfidenceSet")
    }
    ExecutionResult::SubsetAndersonRubin(result) => {
      (subset_ar_json(json!(result)), "SubsetAndersonRubinResult")
    }
    ExecutionResult::SubsetAndersonRubinConfidenceSet(result) => (
      subset_ar_json(json!(result)),
      "SubsetAndersonRubinConfidenceSet",
    ),
    ExecutionResult::ProjectedAndersonRubinConfidenceSet(result) => {
      let mut data = serde_json::to_value(result).expect("serializable projected AR set");
      data["test"] = json!("anderson_rubin_projected_scalar_confidence_set");
      data["covariance"] = json!("homoskedastic");
      data["weak_iv_robust"] = json!(true);
      data["coverage"] = json!("at_least_confidence_level_by_projection");
      data["endogenous_nuisance_policy"] = json!("project_over_all_other_endogenous_coefficients");
      data["assumptions"] =
        json!("valid_instruments_homoskedastic_errors_exact_F_requires_conditional_normality");
      (data, "ProjectedAndersonRubinConfidenceSet")
    }
    ExecutionResult::RobustProjectedAndersonRubinConfidenceSet(result) => {
      let mut data =
        serde_json::to_value(result).expect("serializable robust projected AR confidence set");
      data["test"] = json!("anderson_rubin_projected_scalar_robust_confidence_set");
      data.as_object_mut().unwrap().remove("covariance_type");
      data["covariance"] = json!(match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "robust_hc1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "homoskedastic".to_owned(),
      });
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["weak_iv_robust"] = json!(true);
      data["coverage"] = json!("at_least_confidence_level_by_closed_projection");
      data["projection"] = json!("closed_conservative_envelope");
      data["endogenous_nuisance_policy"] = json!("project_over_all_other_endogenous_coefficients");
      data["assumptions"] = json!(
        "valid_instruments_correct_linear_model_independent_rows_or_independent_clusters_many_clusters_required_no_few_cluster_guarantee"
      );
      (data, "RobustProjectedAndersonRubinConfidenceSet")
    }
    ExecutionResult::RobustAndersonRubin(result) => {
      let mut data = serde_json::to_value(result).expect("finite robust AR result");
      data["test"] = json!("anderson_rubin_joint_robust_wald");
      data.as_object_mut().unwrap().remove("covariance_type");
      data["covariance"] = json!(match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "robust_hc1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "homoskedastic".to_owned(),
      });
      data["reference_distribution"] = json!("asymptotic_chi_square");
      data["null_scope"] = json!("all_endogenous_joint");
      data["weak_iv_robust"] = json!(true);
      data["assumptions"] = json!(
        "valid_instruments_correct_linear_model_independent_rows_or_independent_clusters_many_clusters_required_no_few_cluster_guarantee"
      );
      (data, "RobustAndersonRubinResult")
    }
    ExecutionResult::AndersonRubin(result) => {
      let mut data = serde_json::to_value(result).expect("finite AR result");
      data["test"] = json!("anderson_rubin_joint");
      data["covariance"] = json!("homoskedastic");
      data["null_scope"] = json!("all_endogenous_joint");
      data["weak_iv_robust"] = json!(true);
      data["assumptions"] =
        json!("valid_instruments_homoskedastic_errors_exact_F_requires_conditional_normality");
      (data, "AndersonRubinResult")
    }
    ExecutionResult::Stdescribe(result) => (json!(result), "StdescribeResult"),
    ExecutionResult::Stsum(result) => (json!(result), "StsumResult"),
    ExecutionResult::StsTest(result) => (json!(result), "StsTestResult"),
    ExecutionResult::StsGraph(result) => (json!(result), "StsGraphResult"),
    ExecutionResult::StsList(result) => (json!(result), "StsListResult"),
    ExecutionResult::StsGenerate(result) => {
      let mut data = json!(result);
      data["dataset"] = dataset_info_data(&result.dataset);
      (data, "StsGenerateResult")
    }
    ExecutionResult::Stset(result) => (json!(result), "StsetResult"),
    ExecutionResult::Svyset(result) => (json!(result), "SvysetResult"),
    ExecutionResult::Reg3(result) => {
      let fit = &result.fit;
      let mut data = json!(fit);
      data["sample"] = json!(result.sample);
      data["parameter_names"] = json!(fit.model.parameter_names());
      data["estimator"] = json!(if fit.iteration.is_some() {
        "iterated_three_stage_least_squares"
      } else {
        "three_stage_least_squares"
      });
      data["covariance_divisor"] = json!(fit.model.observation_count);
      data["residual_source"] = json!(if fit.iteration.is_some() {
        "iterated_structural"
      } else {
        "two_stage_structural"
      });
      data["ci_distribution"] = json!("standard_normal");
      data["ci_level"] = json!(95.);
      data["weak_iv_robust"] = json!(false);
      (data, "Reg3Result")
    }
    ExecutionResult::Sureg(result) => {
      let mut data = json!(result.fit);
      data["sample"] = json!(result.sample);
      data["parameter_names"] = json!(result.fit.parameter_names());
      data["estimator"] = json!(if result.fit.iteration.is_some() {
        "iterated_feasible_gls"
      } else {
        "one_step_feasible_gls"
      });
      data["covariance_divisor"] = json!(result.fit.observation_count);
      data["residual_source"] = json!("initial_ols");
      data["ci_distribution"] = json!("standard_normal");
      data["ci_level"] = json!(95.);
      data["corr"] = json!(result.corr);
      (data, "SuregResult")
    }
    ExecutionResult::SurveyRegression(result) => {
      let mut data = json!(result.fit);
      data["design"] = json!(result.design);
      data["outcome"] = json!(result.outcome);
      data["predictors"] = json!(result.predictors);
      data["subpopulation"] = json!(result.subpopulation);
      data["domain_indices"] = json!(result.domain_indices);
      data["sample"] = json!(result.sample);
      data["parameter_names"] = json!(result.fit.parameter_names());
      data["variance"] = json!("taylor_linearized_with_replacement");
      data["ci_level"] = json!(95.0);
      data["ci_distribution"] = json!("student_t");
      data["test_distribution"] = json!("adjusted_wald_f");
      if let Some(glm) = &result.fit.glm {
        data["estimator"] = json!(glm.model);
        data["parameter_scale"] = json!("linear_index");
        data["reported_scale"] = json!(if glm.odds_ratios.is_some() {
          "odds_ratio"
        } else {
          "linear_index"
        });
        data["information"] = json!("expected_fisher");
        if glm.model == tabdat_domain::SurveyGlm::Poisson {
          (data, "SurveyCountResult")
        } else {
          (data, "SurveyBinaryResult")
        }
      } else {
        (data, "SurveyRegressionResult")
      }
    }
    ExecutionResult::Svy(result) => {
      let mut data = json!(result.estimates);
      data["design"] = json!(result.design);
      data["variables"] = json!(result.variables);
      data["subpopulation"] = json!(result.subpopulation);
      data["domain_indices"] = json!(result.domain_indices);
      data["sample"] = json!(result.sample);
      data["variance"] = json!("taylor_linearized_with_replacement");
      data["ci_level"] = json!(95.0);
      data["ci_distribution"] = json!("student_t");
      data["estimation_state"] = json!("unchanged");
      (data, "SvyResult")
    }
    ExecutionResult::Panel(result) => {
      let action = match result.action {
        tabdat_domain::PanelAction::Clear => "clear",
        tabdat_domain::PanelAction::Report => "report",
        tabdat_domain::PanelAction::Set { .. } => "set",
      };
      let summary = result.summary.as_ref().map(|s| {
        let mut data = json!(s);
        data["is_balanced"] = json!(s.is_balanced());
        data["common_time_grid"] = json!(s.has_common_time_grid());
        data
      });
      (
        json!({"action":action,"metadata":result.metadata,"summary":summary}),
        "PanelResult",
      )
    }
    ExecutionResult::XtData(result) => {
      let mut dataset = dataset_info_data(&result.dataset);
      dataset["panel_metadata"] = json!(result.metadata);
      let mut data = json!({"message":format!("Applied xtdata {} transform",result.transform),
        "dataset":dataset,"variables":result.variables,"transform":result.transform.suffix()});
      if let Some(k) = result.transform.periods() {
        data["periods"] = json!(k);
        data["targets"] = json!(
          result
            .variables
            .iter()
            .map(|v| format!("{v}_{}", result.transform.column_suffix()))
            .collect::<Vec<_>>()
        );
      }
      (data, "TransformResult")
    }
    ExecutionResult::Status(result) => (
      json!({
        "data_initialized": result.data_initialized,
        "dataset": result.dataset.as_ref().map(|dataset| {
          let mut data=dataset_info_data(dataset);
          data["panel_metadata"]=json!(result.panel_metadata);
          if let Some(d)=&result.survival_metadata{data["survival_metadata"]=json!(d);}
          if let Some(design) = &result.survey_metadata {
            data["survey_metadata"] = json!(design);
          }
          data
        }),
        "active_table_name": result.active_table_name,
        "named_tables": result.named_tables,
        "estimation_family": result.estimation_family,
        "linear_model": result.linear_model,
      }),
      "StatusResult",
    ),
    ExecutionResult::Load(load) => (load_result_data(load), "LoadResult"),
    ExecutionResult::GaussianImputation(result) => {
      let mut data = json!(result);
      data["completed"] = dataset_info_data(&result.completed);
      data["estimates"] = dataset_info_data(&result.estimates);
      data["seed"] = json!(result.seed.to_string());
      if let Some(diagnostics) = &result.diagnostics {
        data["diagnostics"] = json!({
          "trace": dataset_info_data(&diagnostics.trace),
          "chains": diagnostics.chains,
          "draws_per_chain": diagnostics.draws_per_chain,
          "variables": diagnostics.variables,
          "parameter_names": diagnostics.parameter_names,
          "metrics": diagnostics.metrics,
        });
      }
      (data, "GaussianImputationResult")
    }
    ExecutionResult::SqlCreate(result) => (
      json!({"table_name": result.table_name, "dataset": dataset_info_data(&result.dataset)}),
      "SqlCreateResult",
    ),
    ExecutionResult::Activate(result) => (
      json!({"table_name": result.table_name, "dataset": dataset_info_data(&result.dataset)}),
      "ActivateResult",
    ),
    ExecutionResult::Save(result) => (
      persistence_result_data(&result.path, &result.dataset),
      "SaveResult",
    ),
    ExecutionResult::Export(result) => (
      persistence_result_data(&result.path, &result.dataset),
      "ExportResult",
    ),
    ExecutionResult::LinePlot(result) => (json!(result), "LinePlotResult"),
    ExecutionResult::Plot(result) => (json!(result), "PlotArtifactResult"),
    ExecutionResult::BarPlot(result) => (json!(result), "BarPlotResult"),
    ExecutionResult::BayesPlot(result) => (json!(result), "BayesPlotResult"),
    ExecutionResult::Histogram(result) => (json!(result), "HistogramArtifactResult"),
    ExecutionResult::QuantileSlopePlot(result) => {
      let mut data = serde_json::to_value(result).expect("finite quantile slope plot result");
      data["analysis"]["estimator"] = if result.analysis.cluster_count.is_some() {
        json!("whole_cluster_pairs_bootstrap_quantile_slope_bands")
      } else {
        json!("iid_pairs_bootstrap_quantile_slope_bands")
      };
      if result.analysis.simultaneous_coverage {
        let b = result.analysis.replications;
        data["analysis"]["coverage_scope"] = json!("one_slope_on_requested_grid");
        data["analysis"]["critical_value_rank"] = json!(b - b / 20);
        data["analysis"]["approximate_inference"] = json!(true);
      }
      data["analysis"]["seed"] = json!(result.analysis.seed.to_string());
      data["analysis"]["sample"] = result.analysis.sample.as_ref().map_or(Value::Null, |sample| {
        json!({"total_observations":sample.total_observations,"dropped_observations":sample.dropped_observations})
      });
      (data, "QuantileSlopePlotResult")
    }
    ExecutionResult::EstimateStore(result) => (json!(result), "EstimateStoreResult"),
    ExecutionResult::EstimateTable(result) => (json!(result), "EstimateTableResult"),
    ExecutionResult::EstimateDrop(result) => (json!(result), "EstimateDropResult"),
    ExecutionResult::Generate(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "GenerateResult",
    ),
    ExecutionResult::Mkspline(result) => (
      json!({
        "dataset": dataset_info_data(&result.dataset),
        "source": result.source,
        "generated": result.generated,
        "knots": result.knots,
        "finite_rows": result.finite_rows,
        "missing_rows": result.missing_rows,
        "below_first": result.below_first,
        "above_last": result.above_last,
        "basis": "restricted_cubic",
        "first_column": "source",
        "normalization": "squared_outer_knot_span",
        "tails": "linear",
        "estimation_state": "unchanged",
      }),
      "MksplineResult",
    ),
    ExecutionResult::Lpoly(result) => (
      json!({
        "dataset": dataset_info_data(&result.dataset),
        "outcome": result.command.outcome, "predictor": result.command.predictor,
        "at": result.command.at.as_ref().unwrap_or(&result.command.predictor),
        "generated": result.command.targets(),
        "target_variable": result.command.target,
        "se": result.command.se, "slope": result.command.slope,
        "slopese": result.command.slope_se, "neighbors": result.command.neighbors,
        "degree": result.command.degree, "bandwidth": result.bandwidth,
        "kernel": "epan2", "support": "abs(x-at) < bandwidth",
        "sample": result.sample, "observation_count": result.sample.retained_indices.len(),
        "evaluation_rows": result.evaluation_rows, "fitted_rows": result.fitted_rows,
        "se_rows": result.se_rows, "empty_windows": result.empty_windows,
        "singular_windows": result.singular_windows,
        "min_neighbors": result.min_neighbors, "max_neighbors": result.max_neighbors,
        "covariance": "local_hc1", "bias_correction": false, "estimation_state": "unchanged",
      }),
      "LpolyResult",
    ),
    ExecutionResult::Lowess(result) => {
      let mut data = json!({
        "dataset": dataset_info_data(&result.dataset),
        "outcome": result.outcome, "predictor": result.predictor,
        "target_variable": result.target_variable, "bandwidth": result.bandwidth,
        "observation_count": result.sample.retained_indices.len(), "sample": result.sample,
        "half_window": result.half_window, "local_constant_windows": result.local_constant_windows,
        "algorithm": "centered_rank_local_linear_tricube",
        "kernel_endpoint_inflation": 1.0001, "robust_iterations": 0, "interpolation": "none",
        "neighborhood": "rank_centered_shrinking_at_endpoints",
        "ties": "stable_numeric_predictor_then_eligible_input_order_sensitive",
        "fallback": "exact_zero_radius_window_local_mean",
        "inference": "none_training_row_smoother", "out_of_sample_prediction": false,
        "estimation_state": "unchanged",
      });
      if let Some([lower, upper]) = &result.tie_bounds {
        data["tie_bounds"] = json!({
          "lower":lower,"upper":upper,
          "scope":"pointwise_at_each_predictor_over_all_tied_orders_and_ranks",
          "confidence_interval":false
        });
      }
      (data, "LowessResult")
    }
    ExecutionResult::Replace(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "ReplaceResult",
    ),
    ExecutionResult::Keep(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "KeepResult",
    ),
    ExecutionResult::Drop(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "DropResult",
    ),
    ExecutionResult::Select(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "SelectResult",
    ),
    ExecutionResult::Reshape(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "ReshapeResult",
    ),
    ExecutionResult::By(result) => (table_result_data(&result.headers, &result.rows), "ByResult"),
    ExecutionResult::Append(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "AppendResult",
    ),
    ExecutionResult::Join(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "JoinResult",
    ),
    ExecutionResult::Encode(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "EncodeResult",
    ),
    ExecutionResult::Decode(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "DecodeResult",
    ),
    ExecutionResult::Label(result) => (
      json!({"action": result.action, "message": result.message, "metadata": result.metadata}),
      "LabelResult",
    ),
    ExecutionResult::Recode(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "RecodeResult",
    ),
    ExecutionResult::Rename(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "RenameResult",
    ),
    ExecutionResult::Sort(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "SortResult",
    ),
    ExecutionResult::Gsort(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "GsortResult",
    ),
    ExecutionResult::Describe(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "DescribeResult",
    ),
    ExecutionResult::Count(count) => (json!({ "row_count": count.row_count }), "CountResult"),
    ExecutionResult::Duplicates(result) => (
      json!({"variables":result.variables,"total_rows":result.total_rows,"unique_groups":result.unique_groups,"duplicate_groups":result.duplicate_groups,"duplicate_rows":result.duplicate_rows,"extra_rows":result.extra_rows,"max_copies":result.max_copies}),
      "DuplicatesResult",
    ),
    ExecutionResult::Isid(result) => (
      json!({"variables":result.variables,"total_rows":result.total_rows,"unique_groups":result.unique_groups,"missing_key_rows":result.missing_key_rows,"missok":result.missok}),
      "IsidResult",
    ),
    ExecutionResult::Assert(result) => (
      json!({"checked":result.checked,"failed":result.failed}),
      "AssertResult",
    ),
    ExecutionResult::Datasignature(result) => (
      json!({"algorithm":result.algorithm,"signature":result.signature,"row_count":result.row_count,"column_count":result.column_count}),
      "DatasignatureResult",
    ),
    ExecutionResult::Collapse(result) => (
      json!({"dataset":dataset_info_data(&result.dataset)}),
      "CollapseResult",
    ),
    ExecutionResult::Codebook(result) => (codebook_result_data(result), "CodebookResult"),
    ExecutionResult::HetTest(result) => (json!(result), "HetTestResult"),
    ExecutionResult::SkTest(result) => (json!(result), "SkTestResult"),
    ExecutionResult::Condition(result) => (json!(result), "ConditionResult"),
    ExecutionResult::Correlate(result) => (json!(result), "CorrelateResult"),
    ExecutionResult::Summarize(summary) => (summarize_result_data(summary), "SummarizeResult"),
    ExecutionResult::PsMatchBootstrap(result) => {
      let mut data = json!(result);
      data["seed"] = json!(result.bootstrap.seed.to_string());
      data["estimator"] = json!("iid_pairs_matching_descriptive");
      data["draw_index_base"] = json!(0);
      data["quantile_method"] = json!("type_7");
      data["sd_denominator"] = json!(result.bootstrap.replications - 1);
      (data, "PsMatchBootstrapResult")
    }
    ExecutionResult::PsMatch(result) => (json!(result), "PsMatchResult"),
    ExecutionResult::PsBalance(result) => (json!(result), "PsBalanceResult"),
    ExecutionResult::XtSum(result) => (
      json!({
        "id_variable": result.id_variable,
        "rows": result.rows.iter().map(|row| json!({
          "variable": row.variable,
          "overall_n": row.overall_n,
          "overall_mean": row.overall_mean,
          "overall_sd": row.overall_sd,
          "overall_min": row.overall_min,
          "overall_max": row.overall_max,
          "between_n": row.between_n,
          "between_sd": row.between_sd,
          "between_min": row.between_min,
          "between_max": row.between_max,
          "within_n": row.within_n,
          "within_sd": row.within_sd,
          "within_min": row.within_min,
          "within_max": row.within_max,
          "mean_t": row.mean_t,
        })).collect::<Vec<_>>()
      }),
      "XtSumResult",
    ),
    ExecutionResult::XtDes(result) => (
      json!({
        "id_variable": result.id_variable,
        "time_variable": result.time_variable,
        "observation_count": result.observation_count,
        "panel_count": result.panel_count,
        "panel_min": result.panel_min.as_ref().map(cell_value_data).unwrap_or(Value::Null),
        "panel_max": result.panel_max.as_ref().map(cell_value_data).unwrap_or(Value::Null),
        "period_count": result.period_count,
        "time_min": result.time_min.as_ref().map(cell_value_data).unwrap_or(Value::Null),
        "time_max": result.time_max.as_ref().map(cell_value_data).unwrap_or(Value::Null),
        "duplicate_key_pairs": result.duplicate_key_pairs,
        "extra_pair_observations": result.extra_pair_observations,
        "missing_panel_periods": result.missing_panel_periods,
        "balanced": result.balanced,
        "observations_per_panel": result.observations_per_panel,
        "periods_per_panel": result.periods_per_panel,
        "time_values": result.time_values.iter().map(cell_value_data).collect::<Vec<_>>(),
        "distinct_pattern_count": result.distinct_pattern_count,
        "requested_patterns": result.requested_patterns,
        "omitted_pattern_count": result.omitted_pattern_count,
        "patterns": result.patterns.iter().map(|pattern| json!({
          "counts_by_period": pattern.counts_by_period,
          "panel_count": pattern.panel_count,
          "percent": pattern.percent,
          "cumulative_percent": pattern.cumulative_percent,
          "periods_observed": pattern.periods_observed,
          "observations_per_panel": pattern.observations_per_panel,
        })).collect::<Vec<_>>(),
      }),
      "XtDesResult",
    ),
    ExecutionResult::SummarizeDetail(result) => (
      json!({
        "quantile_method": "linear_type_7",
        "rows": result.rows.iter().map(|row| json!({
          "summary": summary_row_data(&row.summary),
          "percentiles": row.percentiles.iter().map(|percentile| json!({
            "percentile": percentile.percentile,
            "value": percentile.value.and_then(Number::from_f64),
          })).collect::<Vec<_>>()
        })).collect::<Vec<_>>()
      }),
      "SummarizeDetailResult",
    ),
    ExecutionResult::Missing(result) => (missing_result_data(result), "MissingResult"),
    ExecutionResult::Tabulate(table) => (
      table_result_data(&table.headers, &table.rows),
      "TabulateResult",
    ),
    ExecutionResult::Table(table) => (
      table_result_data(&table.headers, &table.rows),
      "TableResult",
    ),
    ExecutionResult::Head(preview) | ExecutionResult::Tail(preview) => {
      (preview_result_data(preview), "PreviewResult")
    }
    ExecutionResult::Logit(result) => (
      json!({
        "outcome": result.outcome, "predictors": result.predictor_names,
        "estimator": "logit", "cluster": result.cluster,
        "omnibus_wald": binary_wald_json(result.omnibus_wald.as_ref()),
        "covariance": if result.cluster.is_some() { "cluster_sandwich_g_over_g_minus_1" } else if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_fisher_information" },
        "reference_distribution": "asymptotic_standard_normal", "confidence_level": 95.0,
        "include_intercept": result.include_intercept, "observation_count": result.observation_count,
        "event_count": result.event_count, "coefficients": result.coefficients,
        "covariance_matrix": result.covariance, "log_likelihood": result.log_likelihood,
        "null_log_likelihood": result.null_log_likelihood, "likelihood_ratio": result.likelihood_ratio,
        "likelihood_ratio_df": result.likelihood_ratio_df,
        "likelihood_ratio_p_value": result.likelihood_ratio_p_value,
        "likelihood_ratio_reference_distribution": if result.robust { None } else { Some("asymptotic_chi_square") },
        "mcfadden_r_squared": result.mcfadden_r_squared, "sample": result.sample,
        "converged": true, "iterations": result.iterations,
        "convergence_coordinate_system": "unit_column_norm",
        "convergence_absolute_tolerance": 1e-10,
        "max_abs_scaled_score": result.max_abs_scaled_score,
        "max_abs_scaled_newton_step": result.max_abs_scaled_newton_step,
      }),
      "BinaryLogitResult",
    ),
    ExecutionResult::LogitMarginalEffects(result) => (
      json!({
        "estimator": "logit", "effect": if result.original_variable_derivatives { "average_original_continuous_variable_derivative" } else { "average_continuous_predictor_column_derivative" },
        "sample": "retained_estimation_design", "uncertainty": "conditional_on_observed_design_delta_method",
        "cluster": result.cluster,
        "covariance": if result.cluster.is_some() { "cluster_sandwich_g_over_g_minus_1" } else if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_fisher_information" }, "confidence_level": 95.0,
        "reference_distribution": "asymptotic_standard_normal",
        "observation_count": result.observation_count, "effects": result.effects,
      }),
      "LogitMarginalEffectsResult",
    ),
    ExecutionResult::BinaryDiscreteChange(result) => (
      json!({
        "estimator": if result.model == tabdat_stats::BinaryModel::Logit { "logit" } else { "probit" },
        "effect": "average_discrete_probability_change",
        "predictor": result.predictor,
        "from_value": result.from_value,
        "to_value": result.to_value,
        "sample": "retained_estimation_design",
        "uncertainty": "conditional_on_observed_design_delta_method",
        "cluster": result.cluster,
        "covariance": if result.cluster.is_some() { "cluster_sandwich_g_over_g_minus_1" } else if result.robust { "robust_sandwich_n_over_n_minus_1" } else if result.model == tabdat_stats::BinaryModel::Logit { "model_based_fisher_information" } else { "model_based_observed_information" },
        "confidence_level": 95.0,
        "reference_distribution": "asymptotic_standard_normal",
        "observation_count": result.observation_count,
        "causal_interpretation": false,
        "effect_estimate": result.effect,
      }),
      "BinaryDiscreteChangeResult",
    ),
    ExecutionResult::BinaryFactorContrasts(result) => (
      json!({
        "estimator": if result.model == tabdat_stats::BinaryModel::Logit { "logit" } else { "probit" },
        "effect": "average_factor_probability_contrast",
        "factor_variable": result.factor_variable,
        "baseline_level": result.baseline_level,
        "sample": "retained_estimation_design",
        "uncertainty": "conditional_on_observed_design_delta_method",
        "cluster": result.cluster,
        "covariance": if result.cluster.is_some() { "cluster_sandwich_g_over_g_minus_1" } else if result.robust { "robust_sandwich_n_over_n_minus_1" } else if result.model == tabdat_stats::BinaryModel::Logit { "model_based_fisher_information" } else { "model_based_observed_information" },
        "confidence_level": 95.0,
        "reference_distribution": "asymptotic_standard_normal",
        "observation_count": result.observation_count,
        "causal_interpretation": false,
        "contrasts": result.contrasts,
      }),
      "BinaryFactorContrastsResult",
    ),
    ExecutionResult::NormalizedCommonNestedLogit(result) => {
      let mut data = serde_json::to_value(result).expect("finite normalized nested fit");
      let object = data.as_object_mut().expect("fit object");
      object.remove("fitted_probabilities");
      let predictors = object.remove("predictor_names").expect("predictors");
      object.insert("predictors".into(), predictors);
      let covariance = object.remove("covariance").expect("covariance");
      object.insert("covariance_matrix".into(), covariance);
      object.extend(json!({
        "estimator":"nlogit", "parameterization":"normalized_common_utility",
        "preferred_rum_normalization":true, "shared_nest_scale":true,
        "include_intercept":false, "parameter_count":result.predictor_names.len()+1,
        "missingness":"whole_choice_set_complete_finite_exclusion_after_structural_validation",
        "coefficient_test_null":0.0, "covariance":"model_based_joint_observed_normalized_common_nested_choice_hessian",
        "covariance_correction":1.0, "independent_unit":"choice_set",
        "reference_distribution":"asymptotic_standard_normal", "confidence_level":95.0,
        "confidence_interval_method":"normal_wald_natural_scale_may_leave_parameter_domain",
        "independence_null":"shared_positive_nest_scale_equal_one_slopes_reestimated",
        "independence_reference_distribution":"asymptotic_chi_square",
        "converged":true,"optimization_starts_attempted":2,
        "convergence_coordinate_system":"within_case_baseline_rms_beta_over_common_scale_and_log_scale_per_choice_set_score",
        "convergence_absolute_tolerance":1e-10
      }).as_object().expect("literal object").clone());
      (data, "NormalizedCommonNestedLogitResult")
    }
    ExecutionResult::NonNormalizedNestedLogit(result) => {
      // Split the literal objects rather than raising the crate's macro recursion limit.
      let mut data = json!({
        "estimator":"nlogit","parameterization":"non_normalized_conditional_utilities",
        "preferred_rum_normalization":false,"outcome":result.outcome,"predictors":result.predictor_names,
        "lower_predictor_count":result.lower_predictor_count,"include_intercept":false,
        "group_variable":result.group_variable,"alternative_variable":result.alternative_variable,"nest_variable":result.nest_variable,
        "alternative_levels":result.alternative_levels,"nest_levels":result.nest_levels,"alternative_nests":result.alternative_nests,"chosen_counts":result.chosen_counts,
        "observation_count":result.observation_count,"choice_set_count":result.choice_set_count,"choice_set_size":result.choice_set_size,
        "candidate_choice_set_count":result.candidate_choice_set_count,"excluded_choice_set_count":result.excluded_choice_set_count,"sample":result.sample,
        "parameter_count":result.predictor_names.len()+result.dissimilarities.len(),
        "missingness":"whole_choice_set_complete_finite_exclusion_after_structural_validation",
        "coefficients":result.coefficients,"coefficient_test_null":0.0,"dissimilarities":result.dissimilarities,
        "covariance_matrix":result.covariance,"covariance_parameter_names":result.covariance_parameter_names,
        "covariance":"model_based_joint_observed_nested_choice_hessian","covariance_correction":1.0,"independent_unit":"choice_set",
      });
      let inference = json!({
        "reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
        "confidence_interval_method":"normal_wald_natural_scale_may_leave_parameter_domain",
        "log_likelihood":result.log_likelihood,"restricted_log_likelihood":result.restricted_log_likelihood,
        "independence_null":"both_positive_nest_scales_equal_one_slopes_reestimated",
        "independence_likelihood_ratio":result.independence_likelihood_ratio,"independence_df":result.independence_df,
        "independence_p_value":result.independence_p_value,"independence_reference_distribution":"asymptotic_chi_square",
        "random_utility_iv_bounds_satisfied":result.random_utility_iv_bounds_satisfied,
        "converged":true,"iterations":result.iterations,"optimization_starts_attempted":2,"converged_starts":result.converged_starts,
        "convergence_coordinate_system":"raw_predictor_rms_and_log_scale_per_choice_set_score",
        "convergence_absolute_tolerance":1e-10,"max_abs_scaled_score":result.max_abs_scaled_score,"max_abs_scaled_newton_step":result.max_abs_scaled_newton_step,
      });
      data
        .as_object_mut()
        .expect("literal object")
        .extend(inference.as_object().expect("literal object").clone());
      (data, "NonNormalizedNestedLogitResult")
    }
    ExecutionResult::PoissonGee(r) => {
      let mut data = serde_json::to_value(r).expect("finite Poisson GEE result");
      data.as_object_mut().unwrap().remove("fitted_means");
      data["predictors"] = data
        .as_object_mut()
        .unwrap()
        .remove("predictor_names")
        .unwrap();
      data["sample"] = json!({"total_observations":r.sample.total_observations,"dropped_observations":r.sample.dropped_observations});
      let metadata = json!({"estimator":"poisson_log_exchangeable_gee","family":"poisson","link":"log","include_intercept":true,
        "correlation":"legacy_balanced_normalized_pearson","working_covariance":"inverse_gee_bread_fixed_scale1",
        "sandwich_covariance":"group_scores_G_over_G_minus_1","independent_unit":"group",
        "reference_distribution":"asymptotic_standard_normal","joint_test_reference":"asymptotic_chi_square","confidence_level":95,
        "missingness":"joint_finite_outcome_predictors_and_group","prediction_scope":"population_marginal_mean_log_link","converged":true});
      data
        .as_object_mut()
        .unwrap()
        .extend(metadata.as_object().unwrap().clone());
      (data, "PoissonGeeResult")
    }
    ExecutionResult::GaussianLogGee(result) => {
      let r = &result.fit;
      let mut data = json!({
        "estimator":"gaussian_log_independent_gee", "family":"gaussian", "link":"log",
        "outcome":r.outcome, "predictors":r.predictor_names, "include_intercept":true,
        "entity_variable":r.entity_variable,"observation_count":r.observation_count,
        "group_count":r.group_count,"minimum_group_size":r.minimum_group_size,
        "maximum_group_size":r.maximum_group_size,"singleton_group_count":r.singleton_group_count,
        "sample":{"total_observations":r.sample.total_observations,
          "dropped_observations":r.sample.dropped_observations},
        "missingness":"joint_finite_outcome_predictors_and_group",
        "scale":"pearson_rss_over_n","phi":r.phi,
        "correlation_structure":"independent","correlation":"fixed_identity",
        "working_covariance":"rss_over_n_times_inverse_j_prime_j",
        "sandwich_covariance":"group_scores_G_over_G_minus_1",
        "working_correction":1.0,"sandwich_correction":result.sandwich_correction,
        "independent_unit":"group","reference_distribution":"asymptotic_standard_normal",
        "joint_test_reference":"asymptotic_chi_square","confidence_level":95,
        "working":r.working,"sandwich":r.sandwich,
        "prediction_scope":"population_marginal_mean_log_link",
        "start_values":result.start_values,"iterations":r.iterations,"converged":true,
        "normalized_score":r.max_abs_scaled_score,"evaluation_work":result.evaluation_work,
        "relative_full_gauss_newton_step":result.relative_full_gauss_newton_step,
      });
      if let Some(choice) = r.postestimation_covariance {
        data["postestimation_covariance"] = json!(choice);
      }
      (data, "GaussianLogGeeResult")
    }
    ExecutionResult::GaussianGee(r) => {
      let mut data = serde_json::to_value(r).expect("finite Gaussian GEE result");
      data.as_object_mut().unwrap().remove("fitted_means");
      data["predictors"] = data
        .as_object_mut()
        .unwrap()
        .remove("predictor_names")
        .unwrap();
      data["sample"] = json!({"total_observations":r.sample.total_observations,"dropped_observations":r.sample.dropped_observations});
      let independent = r.correlation == tabdat_stats::GaussianGeeCorrelation::Independent;
      let metadata = json!({
        "estimator":if independent { "gaussian_identity_independent_gee" } else { "gaussian_identity_exchangeable_gee" },"include_intercept":true,
        "scale":"pearson_rss_over_n","correlation":if independent { "fixed_identity" } else { "ordered_pair_weighted_pearson" },
        "working_covariance":if independent { "rss_over_n_times_inverse_x_prime_x" } else { "inverse_gee_bread" },"sandwich_covariance":if r.sandwich.group_adjustment.is_some() { "unit_sandwich_G_over_G_minus_1" } else { "uncorrected_unit_sandwich" },
        "covariance_correction":r.sandwich.group_adjustment.unwrap_or(1.0),"independent_unit":"group","reference_distribution":"asymptotic_standard_normal",
        "joint_test_reference":"asymptotic_chi_square","confidence_level":95,
        "missingness":"joint_finite_outcome_predictors_and_group",
        "prediction_scope":"population_marginal_mean_identity_link","converged":true
      });
      data
        .as_object_mut()
        .unwrap()
        .extend(metadata.as_object().unwrap().clone());
      (data, "GaussianGeeResult")
    }
    ExecutionResult::GaussianGeeUnstructured(_) | ExecutionResult::GaussianGeeAr1(_) => {
      let (r, ar1, label, estimator, scale, correlation) = match result {
        ExecutionResult::GaussianGeeUnstructured(r) if r.pooled_pivot.is_some() => (
          r.as_ref(),
          None,
          "PooledPivotGaussianGeeResult",
          "gaussian_identity_unstructured_pooled_pivot_gee",
          "pearson_rss_over_n",
          "balanced_unstructured_pooled_positive_pivots",
        ),
        ExecutionResult::GaussianGeeUnstructured(r) => (
          r.as_ref(),
          None,
          "UnstructuredGaussianGeeResult",
          "gaussian_identity_unstructured_gee",
          "pearson_rss_over_n_minus_parameters",
          "balanced_unstructured_period_standardized_residual_moments",
        ),
        ExecutionResult::GaussianGeeAr1(r) => (
          &r.fit,
          Some(r.as_ref()),
          "Ar1GaussianGeeResult",
          "gaussian_identity_ar1_gee",
          "pearson_rss_over_n",
          "balanced_ar1_adjacent_pair_pearson",
        ),
        _ => unreachable!(),
      };
      let mut data = serde_json::to_value(r).expect("finite time-keyed Gaussian GEE result");
      data.as_object_mut().unwrap().remove("fitted_means");
      data["predictors"] = data
        .as_object_mut()
        .unwrap()
        .remove("predictor_names")
        .unwrap();
      data["sample"] = json!({"total_observations":r.sample.total_observations,"dropped_observations":r.sample.dropped_observations});
      if let Some(ar1) = ar1 {
        data["rho"] = json!(ar1.rho);
        data["adjacent_pair_count"] = json!(ar1.adjacent_pair_count);
      }
      let metadata = json!({
        "estimator":estimator,"include_intercept":true,
        "scale":scale,"correlation":correlation,
        "working_covariance":"scale_times_inverse_gee_bread","sandwich_covariance":if r.sandwich.group_adjustment.is_some() { "unit_sandwich_G_over_G_minus_1" } else { "uncorrected_panel_cluster_sandwich" },
        "covariance_correction":r.sandwich.group_adjustment.unwrap_or(1.0),"independent_unit":"entity","reference_distribution":"asymptotic_standard_normal",
        "joint_test_reference":"asymptotic_chi_square","confidence_level":95,
        "missingness":"complete_finite_outcome_predictors_entity_and_time",
        "prediction_scope":"population_marginal_mean_identity_link","converged":true
      });
      data
        .as_object_mut()
        .unwrap()
        .extend(metadata.as_object().unwrap().clone());
      (data, label)
    }
    ExecutionResult::NormalPoisson(r) => {
      let mut data = serde_json::to_value(r).expect("finite normal RE result");
      data.as_object_mut().unwrap().remove("fitted_means");
      data["predictors"] = data
        .as_object_mut()
        .unwrap()
        .remove("predictor_names")
        .unwrap();
      data["covariance_matrix"] = data["covariance"].take();
      data["sample"] = json!({"total_observations":r.sample.total_observations,"dropped_observations":r.sample.dropped_observations});
      let metadata = json!({
        "estimator":"normal_random_intercept_poisson_re","include_intercept":true,"likelihood":"integrated_mean_zero_gaussian_log_effect_poisson",
        "random_effects_distribution":"mean_zero_gaussian_log_intercept","variance_parameterization":"lnsigma2_is_log_variance_of_gaussian_log_effect",
        "covariance":"inverse_full_joint_observed_information","covariance_correction":1.0,"reference_distribution":"asymptotic_standard_normal","confidence_level":95,
        "coefficient_test_null":0.0,"ln_variance_test_null":"lnsigma2=0_equivalently_variance=1_not_zero_variance",
        "sigma_standard_error_method":"delta_sigma_over_two_times_se_lnvariance","sigma_interval_method":"exponentiated_lnvariance_normal_interval_over_two",
        "joint_test_reference":"asymptotic_chi_square","variance_likelihood_ratio_null":"variance=0_same_sample_refitted_pooled_poisson",
        "variance_likelihood_ratio_reference":"equal_mixture_chi_square_0_1","missingness":"joint_finite_rows_all_groups_retained_after_raw_key_validation",
        "prediction_scope":"population_marginal_exp_xbeta_plus_variance_over_two_not_posterior_group_effects","converged":true,
        "convergence_absolute_tolerance":1e-10,"convergence_relative_step_tolerance":1e-12,"convergence_coordinate_system":"raw_predictor_rms_and_log_variance_per_group_score",
        "quadrature":"posterior_adaptive_paired_physicists_gauss_hermite_80_96","quadrature_relative_discrepancy_limit":1e-9,"quadrature_discrepancy_is_error_bound":false
      });
      data
        .as_object_mut()
        .unwrap()
        .extend(metadata.as_object().unwrap().clone());
      (data, "NormalPoissonResult")
    }
    ExecutionResult::GammaPoisson(r) => {
      let mut data = serde_json::to_value(r).expect("finite gamma RE result");
      data.as_object_mut().unwrap().remove("fitted_means");
      data["predictors"] = data
        .as_object_mut()
        .unwrap()
        .remove("predictor_names")
        .unwrap();
      data["covariance_matrix"] = data["covariance"].take();
      data["sample"] = json!({"total_observations":r.sample.total_observations,"dropped_observations":r.sample.dropped_observations});
      let metadata = json!({
        "estimator":"shared_gamma_poisson_re","include_intercept":true,"likelihood":"integrated_shared_mean_one_gamma_poisson",
        "random_effects_distribution":"mean_one_gamma","alpha_parameterization":"variance_of_shared_multiplicative_group_effect",
        "covariance":"inverse_full_joint_observed_information","covariance_correction":1.0,"reference_distribution":"asymptotic_standard_normal","confidence_level":95,
        "coefficient_test_null":0.0,"ln_alpha_test_null":"ln_alpha=0_equivalently_alpha=1_not_zero_variance",
        "joint_test_reference":"asymptotic_chi_square","dispersion_likelihood_ratio_null":"alpha=0_same_sample_refitted_pooled_poisson",
        "dispersion_likelihood_ratio_reference":"equal_mixture_chi_square_0_1","missingness":"joint_finite_rows_all_groups_retained_after_raw_key_validation",
        "prediction_scope":"population_marginal_not_posterior_group_effects","converged":true,"convergence_absolute_tolerance":1e-10,
        "convergence_coordinate_system":"raw_predictor_rms_and_log_alpha_per_group_score"
      });
      data
        .as_object_mut()
        .unwrap()
        .extend(metadata.as_object().unwrap().clone());
      (data, "GammaPoissonResult")
    }
    ExecutionResult::ConditionalPoisson(r) => {
      let mut data = json!({
        "estimator":"conditional_poisson_fe","likelihood":"conditional_multinomial_given_selected_group_totals",
        "outcome":r.outcome,"predictors":r.predictor_names,"entity_variable":r.entity_variable,"include_intercept":false,
        "observation_count":r.observation_count,"joint_finite_observation_count":r.joint_finite_observation_count,
        "candidate_group_count":r.candidate_group_count,"group_count":r.group_count,
        "zero_total_group_count":r.zero_total_group_count,"zero_total_observation_count":r.zero_total_observation_count,
        "minimum_group_size":r.minimum_group_size,"maximum_group_size":r.maximum_group_size,"zero_count":r.zero_count,"count_sum":r.count_sum,
        "sample":{"total_observations":r.sample.total_observations,"dropped_observations":r.sample.dropped_observations},
        "missingness":"joint_finite_rows_then_zero_total_group_exclusion_after_raw_key_validation",
      });
      let inference = json!({
        "coefficients":r.coefficients,"covariance_matrix":r.covariance,"covariance_parameter_names":r.predictor_names,
        "covariance":"inverse_conditional_information","covariance_correction":1.0,"reference_distribution":"asymptotic_standard_normal","confidence_level":95,
        "conditional_log_likelihood":r.conditional_log_likelihood,"null_conditional_log_likelihood":r.null_conditional_log_likelihood,
        "null_model":"zero_slopes_same_selected_group_totals","likelihood_ratio":r.likelihood_ratio,"likelihood_ratio_df":r.likelihood_ratio_df,"likelihood_ratio_p_value":r.likelihood_ratio_p_value,
        "wald_statistic":r.wald_statistic,"wald_df":r.predictor_names.len(),"wald_p_value":r.wald_p_value,"joint_test_reference":"asymptotic_chi_square",
        "converged":true,"iterations":r.iterations,"convergence_absolute_tolerance":1e-10,"convergence_coordinate_system":"within_first_row_rms_scaled_per_positive_group_score",
        "max_abs_scaled_score":r.max_abs_scaled_score,"max_abs_scaled_newton_step":r.max_abs_scaled_newton_step,
        "prediction_scope":"retained_positive_group_normalization_not_population_forecast"
      });
      data
        .as_object_mut()
        .expect("literal object")
        .extend(inference.as_object().expect("literal object").clone());
      (data, "ConditionalPoissonResult")
    }
    ExecutionResult::ConditionalLogitMarginalEffects(result) => (
      json!({
        "estimator": "clogit",
        "effect": "average_alternative_specific_continuous_derivative",
        "sample": "retained_choice_sets",
        "uncertainty": "conditional_on_observed_design_delta_method",
        "covariance": "model_based_joint_conditional_fisher_information",
        "covariance_correction": 1.0,
        "reference_distribution": "asymptotic_standard_normal",
        "confidence_level": 95.0,
        "choice_set_count": result.choice_set_count,
        "alternative_levels": result.alternative_levels,
        "effects": result.effects,
      }),
      "ConditionalLogitMarginalEffectsResult",
    ),
    ExecutionResult::ConditionalLogit(result) => (
      json!({
        "estimator":"clogit","likelihood":"single_choice_conditional_multinomial",
        "outcome":result.outcome,"predictors":result.predictor_names,"include_intercept":false,
        "group_variable":result.group_variable,"alternative_variable":result.alternative_variable,
        "alternative_levels":result.alternative_levels,"chosen_counts":result.chosen_counts,
        "observation_count":result.observation_count,"choice_set_count":result.choice_set_count,
        "choice_set_size":result.choice_set_size,"candidate_choice_set_count":result.candidate_choice_set_count,
        "excluded_choice_set_count":result.excluded_choice_set_count,"sample":result.sample,
        "missingness":"whole_choice_set_complete_finite_exclusion_after_structural_validation",
        "coefficients":result.coefficients,"covariance_matrix":result.covariance,
        "covariance_parameter_names":result.predictor_names,"covariance":"model_based_joint_conditional_fisher_information",
        "independent_unit":"choice_set","covariance_correction":1.0,
        "reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
        "log_likelihood":result.log_likelihood,"null_log_likelihood":result.null_log_likelihood,
        "null_model":"equal_probabilities_within_complete_choice_sets_all_coefficients_zero",
        "likelihood_ratio":result.likelihood_ratio,"likelihood_ratio_df":result.likelihood_ratio_df,
        "likelihood_ratio_p_value":result.likelihood_ratio_p_value,"likelihood_ratio_reference_distribution":"asymptotic_chi_square",
        "mcfadden_r_squared":result.mcfadden_r_squared,"converged":true,"iterations":result.iterations,
        "convergence_coordinate_system":"within_first_alternative_rms_scaled_per_choice_set_score",
        "convergence_absolute_tolerance":1e-10,"max_abs_scaled_score":result.max_abs_scaled_score,
        "max_abs_scaled_newton_step":result.max_abs_scaled_newton_step,
      }),
      "ConditionalLogitResult",
    ),
    ExecutionResult::OrdinalLogit(result) => (
      json!({
        "estimator":"ologit","link":"logit","outcome":result.outcome,"predictors":result.predictor_names,
        "category_levels":result.category_levels,"category_counts":result.category_counts,
        "observation_count":result.observation_count,"coefficients":result.coefficients,"cutpoints":result.cutpoints,
        "coefficient_order":"slopes_in_predictor_order_then_ascending_cutpoints",
        "covariance_matrix":result.covariance,"covariance":"model_based_joint_observed_information",
        "covariance_correction":1.0,"reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
        "log_likelihood":result.log_likelihood,"null_log_likelihood":result.null_log_likelihood,
        "null_model":"cutpoints_only_estimated_category_shares","likelihood_ratio":result.likelihood_ratio,
        "likelihood_ratio_df":result.likelihood_ratio_df,"likelihood_ratio_p_value":result.likelihood_ratio_p_value,
        "likelihood_ratio_reference_distribution":"asymptotic_chi_square","mcfadden_r_squared":result.mcfadden_r_squared,
        "sample":result.sample,"converged":true,"iterations":result.iterations,
        "convergence_coordinate_system":"centered_rms_scaled_slopes_and_joint_cutpoints",
        "convergence_absolute_tolerance":1e-10,"max_abs_scaled_score":result.max_abs_scaled_score,
        "max_abs_scaled_newton_step":result.max_abs_scaled_newton_step,
      }),
      "OrdinalLogitResult",
    ),
    ExecutionResult::CoxPhTest(r) => {
      let mut data = json!(r);
      data["method"] = json!(match r.ties {
        CoxTies::Breslow => "breslow_time_interaction_score",
        CoxTies::Efron => "efron_time_interaction_score",
        CoxTies::Exactp => "exactp_time_interaction_score",
      });
      data["reference_distribution"] = json!("asymptotic_chi_square");
      (data, "CoxPhTestResult")
    }
    ExecutionResult::ProportionalOddsTest(result) => (
      json!({
        "estimator":"ologit","test":"rao_score_test","null":"equal_slopes_across_cutpoints",
        "information":"expected_conditional_on_retained_design","reference_distribution":"asymptotic_chi_square",
        "outcome":result.outcome,"predictors":result.predictor_names,"category_levels":result.category_levels,
        "observation_count":result.observation_count,"statistic":result.statistic,
        "degrees_of_freedom":result.degrees_of_freedom,"p_value":result.p_value,
        "max_abs_restricted_score":result.max_abs_restricted_score,
      }),
      "ProportionalOddsTestResult",
    ),
    ExecutionResult::OrdinalLogitMarginalEffects(result) => (
      json!({
        "estimator":"ologit",
        "effect":if result.discrete_predictor.is_some() {"discrete_change_0_to_1"} else {"continuous_derivative"},
        "discrete_predictor":result.discrete_predictor,
        "sample":"retained_estimation_design","observation_count":result.observation_count,
        "category_levels":result.category_levels,"effects":result.effects,
        "uncertainty":"conditional_on_observed_design_delta_method",
        "covariance":"model_based_joint_observed_information","covariance_correction":1.0,
        "reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
      }),
      "OrdinalLogitMarginalEffectsResult",
    ),
    ExecutionResult::MultinomialLogit(result) => (
      json!({
        "estimator":"mlogit", "outcome":result.outcome, "predictors":result.predictor_names,
        "include_intercept":result.include_intercept, "category_levels":result.category_levels,
        "base_outcome":result.base_outcome, "category_counts":result.category_counts,
        "observation_count":result.observation_count, "coefficients":result.coefficients,
        "coefficient_order":"category_major_nonbase_intercept_then_predictors",
        "covariance_matrix":result.covariance, "covariance":"model_based_joint_fisher_information",
        "covariance_correction":1.0, "reference_distribution":"asymptotic_standard_normal", "confidence_level":95.0,
        "log_likelihood":result.log_likelihood,"null_log_likelihood":result.null_log_likelihood,
        "null_model":if result.include_intercept { "intercept_only_estimated_category_shares" } else { "equal_probabilities_all_coefficients_zero" },
        "likelihood_ratio":result.likelihood_ratio,"likelihood_ratio_df":result.likelihood_ratio_df,
        "likelihood_ratio_p_value":result.likelihood_ratio_p_value,"likelihood_ratio_reference_distribution":"asymptotic_chi_square",
        "mcfadden_r_squared":result.mcfadden_r_squared,"sample":result.sample,
        "converged":true,"iterations":result.iterations,"convergence_coordinate_system":"rms_column_scaled_per_observation_score",
        "convergence_absolute_tolerance":1e-10,"max_abs_scaled_score":result.max_abs_scaled_score,
        "max_abs_scaled_newton_step":result.max_abs_scaled_newton_step,
      }),
      "MultinomialLogitResult",
    ),
    ExecutionResult::MultinomialIia(result) => (
      json!({
        "estimator":"mlogit","test":"hausman_mcfadden","reference_distribution":"asymptotic_chi_square",
        "sample":"retained_estimation_design","excluded_category":result.excluded_category,
        "full_count":result.full_count,"reduced_count":result.reduced_count,"base_outcome":result.base_outcome,
        "reduced_categories":result.reduced_categories,"parameter_names":result.parameter_names,
        "full_coefficients":result.full_coefficients,"reduced_coefficients":result.reduced_coefficients,
        "full_covariance":result.full_covariance,"reduced_covariance":result.reduced_covariance,
        "covariance_difference":result.covariance_difference,"minimum_scaled_pivot":result.minimum_scaled_pivot,
        "statistic":result.statistic,"degrees_of_freedom":result.degrees_of_freedom,"p_value":result.p_value,
      }),
      "MultinomialIiaTestResult",
    ),
    ExecutionResult::MultinomialEffectsAtMeans(result) => (
      json!({
        "estimator":"mlogit","effect":"continuous_predictor_column_derivative_at_means",
        "sample":"retained_estimation_design","uncertainty":"conditional_on_predictor_means_delta_method",
        "covariance":"model_based_joint_fisher_information","covariance_correction":1.0,
        "reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
        "observation_count":result.margins.observation_count,"category_levels":result.margins.category_levels,
        "base_outcome":result.margins.base_outcome,"predictors":result.predictor_names,"predictor_means":result.predictor_means,
        "probabilities_at_means":result.probabilities,"effects":result.margins.effects,
      }),
      "MultinomialEffectsAtMeansResult",
    ),
    ExecutionResult::MultinomialMarginalEffects(result) => (
      json!({
        "estimator":"mlogit","effect":"average_continuous_predictor_column_derivative",
        "sample":"retained_estimation_design","uncertainty":"conditional_on_observed_design_delta_method",
        "covariance":"model_based_joint_fisher_information","covariance_correction":1.0,
        "confidence_level":95.0,"reference_distribution":"asymptotic_standard_normal",
        "observation_count":result.observation_count,"category_levels":result.category_levels,
        "base_outcome":result.base_outcome,"effects":result.effects,
      }),
      "MultinomialMarginalEffectsResult",
    ),
    ExecutionResult::Probit(result) => (
      json!({
        "outcome": result.outcome, "predictors": result.predictor_names,
        "estimator": "probit", "cluster": result.cluster,
        "omnibus_wald": binary_wald_json(result.omnibus_wald.as_ref()),
        "covariance": if result.cluster.is_some() { "cluster_sandwich_g_over_g_minus_1" } else if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_observed_information" },
        "reference_distribution": "asymptotic_standard_normal", "confidence_level": 95.0,
        "include_intercept": result.include_intercept, "observation_count": result.observation_count,
        "event_count": result.event_count, "coefficients": result.coefficients,
        "covariance_matrix": result.covariance, "log_likelihood": result.log_likelihood,
        "null_log_likelihood": result.null_log_likelihood, "likelihood_ratio": result.likelihood_ratio,
        "likelihood_ratio_df": result.likelihood_ratio_df,
        "likelihood_ratio_p_value": result.likelihood_ratio_p_value,
        "likelihood_ratio_reference_distribution": if result.robust { None } else { Some("asymptotic_chi_square") },
        "mcfadden_r_squared": result.mcfadden_r_squared, "sample": result.sample,
        "converged": true, "iterations": result.iterations,
        "convergence_coordinate_system": "unit_column_norm",
        "convergence_absolute_tolerance": 1e-10,
        "max_abs_scaled_score": result.max_abs_scaled_score,
        "max_abs_scaled_newton_step": result.max_abs_scaled_newton_step,
      }),
      "BinaryProbitResult",
    ),
    ExecutionResult::ProbitMarginalEffects(result) => (
      json!({
        "estimator": "probit", "effect": if result.original_variable_derivatives { "average_original_continuous_variable_derivative" } else { "average_continuous_predictor_column_derivative" },
        "sample": "retained_estimation_design", "uncertainty": "conditional_on_observed_design_delta_method",
        "cluster": result.cluster,
        "covariance": if result.cluster.is_some() { "cluster_sandwich_g_over_g_minus_1" } else if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_observed_information" }, "confidence_level": 95.0,
        "reference_distribution": "asymptotic_standard_normal",
        "observation_count": result.observation_count, "effects": result.effects,
      }),
      "ProbitMarginalEffectsResult",
    ),
    ExecutionResult::HeckmanTwoStep(result) => (
      json!({
        "estimator":"heckman", "method":"twostep", "distribution":"iid_gaussian_sample_selection",
        "outcome":result.outcome, "predictors":result.predictor_names,
        "include_intercept":result.include_intercept,
        "observation_count":result.selection.observation_count,
        "selected_count":result.selected_count, "unselected_count":result.unselected_count,
        "selection_outcome":result.selection.outcome, "selection_predictors":result.selection.predictor_names,
        "selection_coefficients":result.selection.coefficients,
        "selection_covariance_matrix":result.selection.covariance,
        "selection_covariance_parameter_names":result.selection.coefficients.iter().map(|c|c.name.as_str()).collect::<Vec<_>>(),
        "selection_covariance":"model_based_observed_probit_information",
        "selection_sample":result.selection.sample, "selected_sample":result.sample,
        "selection_log_likelihood":result.selection.log_likelihood,
        "selection_iterations":result.selection.iterations,
        "selection_max_abs_scaled_score":result.selection.max_abs_scaled_score,
        "selection_max_abs_scaled_newton_step":result.selection.max_abs_scaled_newton_step,
        "max_abs_scaled_outcome_normal_equation":result.max_abs_scaled_normal_equation,
        "coefficients":result.coefficients, "covariance_matrix":result.covariance,
        "covariance_parameter_names":result.coefficients.iter().map(|c|c.name.as_str()).collect::<Vec<_>>(),
        "covariance":"model_based_heckman_two_step_generated_regressor_correction",
        "covariance_blocks":"separate_selection_and_augmented_outcome_no_cross_equation_inference",
        "covariance_correction":1.0,"reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
        "sigma":result.sigma,"rho":result.rho,"scale_correlation_inference":"points_only",
        "scale_moment":"selected_rss_over_selected_n_plus_alpha_squared_mean_delta",
        "outcome_sse":result.outcome_sse,
        "excluded_selection_predictors":result.excluded_selection_predictors,
        "identification_warning":if result.excluded_selection_predictors.is_empty() {Some("No excluded selection predictor; identification relies on the Gaussian functional form and may be weak.")} else {None},
        "exclusion_validity":"user_assumption_not_tested", "joint_log_likelihood":null,
        "converged":true,
      }),
      "HeckmanTwoStepResult",
    ),
    ExecutionResult::HeckmanMl(result) => (
      json!({
        "estimator":"heckman", "method":"maximum_likelihood", "distribution":"iid_gaussian_sample_selection",
        "outcome":result.outcome, "predictors":result.predictor_names,
        "selection_outcome":result.selection_outcome, "selection_predictors":result.selection_predictor_names,
        "include_intercept":result.include_intercept,
        "observation_count":result.observation_count,
        "selected_count":result.selected_count, "unselected_count":result.unselected_count,
        "samples":{"selection":result.selection_sample,"outcome":result.outcome_sample,"selected_selection_indices":result.selected_selection_indices},
        "estimates":{"outcome":result.outcome_coefficients,"selection":result.selection_coefficients,"ancillary":result.ancillary_coefficients},
        "covariance_matrix":result.covariance,
        "covariance_parameter_names":result.covariance_parameter_names,
        "covariance":"model_based_joint_observed_information",
        "covariance_correction":1.0, "reference_distribution":"asymptotic_standard_normal", "confidence_level":95.0,
        "likelihood":{"joint":result.log_likelihood,"independent":result.independent_log_likelihood,
          "independence_lr_chi_square":result.independence_lr_chi_square,"independence_lr_df":1,"independence_lr_p_value":result.independence_lr_p_value},
        "sigma":{"value":result.sigma,"standard_error":result.sigma_standard_error,
          "confidence_interval":[result.sigma_confidence_lower,result.sigma_confidence_upper]},
        "rho":{"value":result.rho,"standard_error":result.rho_standard_error,
          "confidence_interval":[result.rho_confidence_lower,result.rho_confidence_upper]},
        "lambda":{"value":result.lambda,"standard_error":result.lambda_standard_error,
          "confidence_interval":[result.lambda_confidence_lower,result.lambda_confidence_upper]},
        "parameterization":"outcome coefficients, selection coefficients, lnsigma, athrho",
        "optimizer":{"iterations":result.iterations,"max_abs_scaled_score":result.max_abs_scaled_score,
          "max_abs_scaled_step":result.max_abs_scaled_step,"converged":true},
        "excluded_selection_predictors":result.excluded_selection_predictors,
        "identification_warning":if result.excluded_selection_predictors.is_empty() {Some("No excluded selection predictor; identification relies on the Gaussian functional form and may be weak.")} else {None},
        "exclusion_validity":"user_assumption_not_tested"
      }),
      "HeckmanMlResult",
    ),
    ExecutionResult::TruncatedGaussian(result) => (
      json!({
        "estimator":"truncreg", "distribution":"iid_homoskedastic_gaussian_conditioned_above_known_lower_limit",
        "outcome":result.outcome, "predictors":result.predictor_names,
        "include_intercept":result.include_intercept,"lower_limit":result.lower_limit,
        "support":"joint_finite_sample_then_strictly_above_limit_or_error_no_censoring",
        "observation_count":result.observation_count,"sample":result.sample,
        "coefficients":result.coefficients,"scale":result.scale,
        "scale_interval":"exponentiated_log_scale_normal_wald_95_not_sigma_zero_test",
        "covariance_matrix":result.covariance,
        "covariance_parameter_names":result.coefficients.iter().map(|c|c.name.as_str()).chain(std::iter::once("lnsigma")).collect::<Vec<_>>(),
        "covariance_parameter_order":"location_coefficients_then_lnsigma",
        "covariance":"model_based_joint_observed_beta_lnsigma_information","covariance_correction":1.0,
        "reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
        "log_likelihood":result.log_likelihood,"log_likelihood_convention":"gaussian_density_divided_by_population_retention_probability",
        "null_log_likelihood":result.null_log_likelihood,
        "null_model":if result.include_intercept {"intercept_and_scale_refitted_same_sample_bound"}else{"zero_latent_location_scale_refitted_same_sample_bound"},
        "likelihood_ratio":result.likelihood_ratio,"likelihood_ratio_df":result.likelihood_ratio_df,
        "likelihood_ratio_p_value":result.likelihood_ratio_p_value,
        "likelihood_ratio_reference_distribution":result.likelihood_ratio_p_value.map(|_|"asymptotic_chi_square"),
        "mean_conditional_derivative":result.mean_conditional_derivative,
        "mean_conditional_derivative_gradient":result.mean_conditional_derivative_gradient,
        "converged":true,"iterations":result.iterations,
        "convergence_coordinate_system":"rms_predictors_effective_response_canonical_eta_and_precision",
        "convergence_score_normalization":"per_observation_mean","convergence_step_normalization":"1_plus_abs_parameter","convergence_tolerance":1e-10,
        "max_abs_scaled_score":result.max_abs_scaled_score,"max_abs_scaled_newton_step":result.max_abs_scaled_newton_step,
      }),
      "TruncatedGaussianResult",
    ),
    ExecutionResult::TruncatedGaussianMarginalEffects(result) => (
      json!({"estimator":"truncreg","effect":"average_continuous_conditional_truncated_mean_derivative",
        "sample":"retained_estimation_design","lower_limit":result.lower_limit,
        "uncertainty":"conditional_on_observed_design_full_joint_beta_lnsigma_delta_method",
        "covariance":"model_based_joint_observed_beta_lnsigma_information","covariance_correction":1.0,
        "reference_distribution":"asymptotic_standard_normal","confidence_level":95.0,
        "observation_count":result.observation_count,"effects":result.effects}),
      "TruncatedGaussianMarginalEffectsResult",
    ),
    ExecutionResult::Nl(result) => {
      let mut data = serde_json::to_value(result).expect("finite NLS result");
      data["covariance"] = json!(result.covariance_name());
      if let Some(g) = &result.gaussian {
        data["method"] = json!("profiled_gaussian_nonlinear_regression");
        data["covariance_bread"] = json!("inverse_joint_observed_information");
        data["covariance_assumptions"] = json!(if result.robust {
          "independent_rows_gaussian_quasi_likelihood"
        } else {
          "independent_homoskedastic_gaussian_errors"
        });
        data["inference"] = json!({"reference_distribution":"asymptotic_standard_normal","degrees_of_freedom":null,
          "confidence_level":0.95,"null_hypothesis":"mean_parameter_equals_zero","zero_standard_error":"inference_unavailable",
          "scale_interval":"symmetric_delta_method","scale_test":null});
        data["log_likelihood"] = json!(g.log_likelihood);
        data["log_likelihood_convention"] = json!("gaussian_working_model_ml_variance_rss_over_n");
      } else {
        data["method"] = json!("nonlinear_least_squares");
        data["covariance_bread"] = json!("inverse_jacobian_cross_product");
        data["covariance_assumptions"] = json!("independent_rows_correct_conditional_mean");
        data["inference"] = json!({"reference_distribution":"approximate_student_t", "degrees_of_freedom":result.residual_degrees_of_freedom, "confidence_level":0.95, "null_hypothesis":"parameter_equals_zero", "zero_standard_error":"inference_unavailable"});
        data["log_likelihood"] = Value::Null;
      }
      data["mean_definition"] = json!("explicit_formula_no_automatic_intercept");
      data["solution_scope"] = json!("regular_local_full_rank_positive_observed_loss_curvature");
      data["likelihood_ratio"] = Value::Null;
      data["omnibus_f"] = Value::Null;
      (
        data,
        if result.gaussian.is_some() {
          "GaussianNlsResult"
        } else {
          "NlsResult"
        },
      )
    }
    ExecutionResult::DifferenceGmm(fit) => (
      json!(fit),
      if fit.system {
        "SystemGmmResult"
      } else {
        "DifferenceGmmResult"
      },
    ),
    ExecutionResult::DifferenceGmmOverid(result) => (json!(result), "DifferenceGmmOveridResult"),
    ExecutionResult::DifferenceGmmSerialCorrelation(result) => {
      (json!(result), "DifferenceGmmSerialCorrelationResult")
    }
    ExecutionResult::GmmComparison(report) => (json!(report), "GmmComparisonResult"),
    ExecutionResult::HansenJ(report) => (json!(report), "HansenJResult"),
    ExecutionResult::LinearGmm(fit) => {
      let r = &fit.result;
      let predictors = fit.predictors();
      let instruments = fit.instrument_names();
      let clustered = fit.cluster_variable.is_some();
      (
        json!({"estimator":"two_step_linear_gmm", "outcome":fit.outcome,
        "predictors":predictors, "exogenous":fit.exogenous,
        "endogenous":fit.endogenous(), "excluded_instruments":fit.instruments,
        "instrument_names":instruments, "instrument_count":instruments.len(),
        "cluster_variable":fit.cluster_variable, "cluster_count":clustered.then_some(r.cluster_count),
        "observation_count":fit.sample.retained_count(), "sample":fit.sample,
        "include_intercept":fit.include_intercept, "coefficients":r.estimates(),
        "covariance_parameter_names":r.parameter_names,
        "fixed_weight_sandwich_covariance":r.fixed_covariance,
        "moment_covariance":if clustered {"uncentered_cluster_cr0"} else {"uncentered_row_hc0"},
        "pilot":"2sls", "covariance_correction":1.0, "reference_distribution":"asymptotic_standard_normal",
        "overidentification_df":instruments.len()-r.parameter_names.len(),
        "fixed_weight_j":r.fixed_j, "fixed_weight_j_p_value":r.fixed_j_p_value,
        "overidentification_reference_distribution":"asymptotic_chi_square"}),
        "LinearGmmResult",
      )
    }
    ExecutionResult::ClusterGmm(fit) => {
      let r = &fit.result;
      let coefficients: Vec<_> = r
        .parameter_names
        .iter()
        .zip(&r.coefficients)
        .enumerate()
        .map(|(i, (name, value))| {
          let se = r.fixed_covariance[i][i].sqrt();
          let z = value / se;
          json!({"name": name, "value": value, "standard_error": se,
          "statistic": z, "p_value": 2.0 * tabdat_stats::normal_cdf(-z.abs()),
          "confidence_lower": value - 1.959963984540054 * se,
          "confidence_upper": value + 1.959963984540054 * se,
          "author_updated_standard_error": r.updated_covariance[i][i].sqrt()})
        })
        .collect();
      (
        json!({"estimator":"cluster_two_step_gmm", "outcome":fit.outcome,
        "predictors":r.parameter_names, "instruments":fit.instruments,
        "cluster_variable":fit.cluster_variable, "cluster_count":r.cluster_count,
        "observation_count":fit.sample.retained_count(), "sample":fit.sample,
        "include_intercept":false, "coefficients":coefficients,
        "covariance_parameter_names":r.parameter_names,
        "fixed_weight_sandwich_covariance":r.fixed_covariance,
        "author_updated_inverse_information_covariance":r.updated_covariance,
        "covariance_correction":1.0, "reference_distribution":"asymptotic_standard_normal",
        "overidentification_df":fit.instruments.len().saturating_sub(r.parameter_names.len()),
        "fixed_weight_j":r.fixed_j, "fixed_weight_j_p_value":r.fixed_j_p_value,
        "author_updated_j":r.updated_j, "author_updated_j_p_value":r.updated_j_p_value,
        "overidentification_reference_distribution":"asymptotic_chi_square"}),
        "ClusterGmmResult",
      )
    }
    ExecutionResult::CompetingIncidence(result) => (json!(result), "CompetingIncidenceResult"),
    ExecutionResult::Cox(result) => {
      let mut data = serde_json::to_value(result).expect("finite Cox result");
      let object = data.as_object_mut().expect("Cox result object");
      for key in [
        "ph_diagnostics",
        "fitted_xb",
        "fitted_cumulative_hazard",
        "fitted_survival",
        "fitted_martingale",
        "predictor_names",
      ] {
        object.remove(key);
      }
      // Product-limit steps are retained and reported only for an explicit
      // `stcox ..., kp` fit; keep the historical JSON shape otherwise.
      if let Some(steps) = &result.kp_baseline {
        object.insert("kp_baseline".to_string(), json!(steps));
      } else {
        object.remove("kp_baseline");
      }
      if result.strata.is_some() {
        object.remove("baseline");
        object.remove("baseline_reference_values");
      }
      data["estimator"] = json!(match result.ties {
        CoxTies::Breslow => "stcox_breslow",
        CoxTies::Efron => "stcox_efron",
        CoxTies::Exactp => "stcox_exactp",
      });
      if result.hazard_ratios.is_some() {
        data["hazard_ratio_scale"] = json!("one_unit_at_fixed_other_predictors");
      }
      data["predictors"] = json!(result.predictor_names);
      data["ties"] = json!(result.ties);
      data["include_intercept"] = json!(false);
      data["support"] = json!(if result.entry_variable.is_some() {
        "counting_process_joint_finite_then_nonnegative_entry_before_exit_exact_binary_event_or_error"
      } else {
        "entry_zero_single_spell_joint_finite_then_positive_time_exact_binary_event_or_error"
      });
      data["covariance"] = json!(if result.cluster_variable.is_some() {
        "clustered_full_efficient_martingale_score_sandwich"
      } else if result.robust {
        "full_efficient_martingale_score_sandwich"
      } else {
        "inverse_partial_likelihood_observed_information"
      });
      data["covariance_parameter_names"] = json!(result.predictor_names);
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95.0);
      data["log_likelihood_convention"] = json!(match result.ties {
        CoxTies::Breslow => "breslow_tied_partial_likelihood_not_duration_density",
        CoxTies::Efron => "efron_tied_partial_likelihood_not_duration_density",
        CoxTies::Exactp => "exact_conditional_partial_likelihood_given_failure_count",
      });
      if result.ties == CoxTies::Efron {
        data["martingale_exposure"] = json!("fractional_at_current_tied_failure_full_otherwise");
      }
      if result.ties == CoxTies::Exactp {
        data["baseline_method"] = json!("breslow_at_exactp_coefficients");
        data["martingale_exposure"] = json!("full_breslow_at_exactp_coefficients");
        data["conditional_on_failure_count"] = json!(true);
        data["exponentiated_slope"] = json!("conditional_failure_odds_ratio_within_risk_set");
      }
      data["null_model"] = json!("all_beta_zero_same_sample");
      data["likelihood_ratio_reference_distribution"] = json!(
        result
          .likelihood_ratio_p_value
          .map(|_| "asymptotic_chi_square")
      );
      data["omnibus_wald_reference_distribution"] =
        json!(result.omnibus_wald.p_value.map(|_| "asymptotic_chi_square"));
      if result.strata.is_some() {
        data["baseline_reference"] =
          json!("within_stratum_retained_predictor_means_including_dummy_means");
        data["convergence_coordinate_system"] =
          json!("within_stratum_centered_pooled_rms_predictors");
        data["null_model"] = json!("all_beta_zero_same_sample_and_strata");
        if result.hazard_ratios.is_some() {
          data["hazard_ratio_scale"] = json!("one_unit_within_stratum_at_fixed_other_predictors");
        }
      } else {
        data["baseline_reference"] =
          json!("all_retained_predictor_means_in_predictor_order_including_dummy_means");
        data["convergence_coordinate_system"] = json!("centered_rms_predictors");
      }
      data["baseline_uncertainty"] =
        json!(if !result.robust && result.predictor_names.is_empty() {
          if result.has_product_limit() {
            "pointwise_via_predict_aalen_log_and_greenwood_log_log"
          } else {
            "pointwise_via_predict_aalen_log"
          }
        } else {
          "unavailable"
        });
      data["prediction_time_convention"] = json!(if result.entry_variable.is_some() {
        "conditional_on_entry_increments_in_open_left_closed_right_interval"
      } else {
        "right_continuous_step_including_ties_zero_before_first_hold_after_last"
      });
      data["survival_interpretation"] =
        json!("net_cause_specific_not_all_cause_survival_or_competing_risk_cumulative_incidence");
      data["converged"] = json!(true);
      data["convergence_score_normalization"] = json!("per_observation_mean");
      data["convergence_step_normalization"] = json!("1_plus_abs_parameter");
      data["convergence_tolerance"] = json!(1e-10);
      (data, "CoxResult")
    }
    ExecutionResult::Exponential(result) => {
      let mut data = json!(result);
      let obj = data.as_object_mut().expect("exponential result object");
      for key in [
        "fitted_xb",
        "fitted_hazard",
        "fitted_cumulative_hazard",
        "fitted_survival",
        "predictor_names",
      ] {
        obj.remove(key);
      }
      data["estimator"] = json!("streg_exponential");
      if result.hazard_ratios.is_some() {
        data["hazard_ratio_scale"] = json!("one_unit_at_fixed_other_predictors");
      }
      data["distribution"] = json!("exponential_proportional_hazards_entry_zero_single_spell");
      data["predictors"] = json!(result.predictor_names);
      data["support"] = json!("joint_finite_sample_then_positive_time_exact_binary_event_or_error");
      data["covariance"] = json!(if result.cluster.is_some() {
        "clustered_score_sandwich"
      } else if result.robust {
        "robust_score_sandwich"
      } else {
        "model_based_observed_information"
      });
      data["covariance_parameter_names"] = json!(
        result
          .coefficients
          .iter()
          .map(|c| c.name.as_str())
          .collect::<Vec<_>>()
      );
      data["covariance_parameter_order"] = json!("ph_coefficients");
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95.);
      data["log_likelihood_convention"] =
        json!("event_log_exponential_density_and_nonevent_log_survival");
      data["normalized_log_likelihood_convention"] =
        json!("duration_density_plus_fixed_sum_event_log_time");
      data["null_model"] = json!(if result.include_intercept {
        "intercept_refitted_same_sample"
      } else {
        "zero_ph_index_same_sample"
      });
      data["likelihood_ratio_reference_distribution"] = json!(
        result
          .likelihood_ratio_p_value
          .map(|_| "asymptotic_chi_square")
      );
      data["omnibus_wald_reference_distribution"] =
        json!(result.omnibus_wald.p_value.map(|_| "asymptotic_chi_square"));
      data["survival_interpretation"] =
        json!("net_cause_specific_not_all_cause_survival_or_competing_risk_cumulative_incidence");
      data["converged"] = json!(true);
      data["convergence_coordinate_system"] = json!("unit_norm_scaled_design");
      data["convergence_tolerance"] = json!(1e-10);
      if let Some((kind, _)) = result.frailty_report() {
        add_frailty_predictions(&mut data, kind);
        if result.hazard_ratios.is_some() {
          data["hazard_ratio_scale"] = json!("one_unit_at_fixed_other_predictors_and_frailty");
        }
        data["covariance_parameter_names"]
          .as_array_mut()
          .expect("exponential parameters")
          .push(json!("lnfrailty"));
        data["covariance_parameter_order"] = json!("ph_coefficients_then_lnfrailty");
        data["covariance"] = json!(if result.cluster.is_some() {
          "clustered_full_joint_observed_information_score_sandwich"
        } else if result.robust {
          "robust_full_joint_observed_information_score_sandwich"
        } else {
          "model_based_full_joint_observed_information"
        });
        data["log_likelihood_convention"] =
          json!("event_log_marginal_exponential_frailty_density_and_nonevent_marginal_survival");
        data["normalized_log_likelihood_convention"] =
          json!("marginal_duration_density_plus_fixed_sum_event_log_time");
        data["null_model"] = json!(if result.include_intercept {
          "intercept_frailty_refitted_same_sample"
        } else {
          "zero_ph_index_frailty_refitted_same_sample"
        });
        data["convergence_coordinate_system"] = json!("rms_predictors_lnfrailty");
        data["convergence_score_normalization"] = json!("per_observation_mean");
        data["convergence_step_normalization"] = json!("1_plus_abs_parameter");
      }
      (data, "ExponentialResult")
    }
    ExecutionResult::Gompertz(result) => {
      let mut data = serde_json::to_value(result).expect("finite Gompertz result");
      let object = data.as_object_mut().expect("Gompertz result object");
      for key in [
        "fitted_xb",
        "fitted_hazard",
        "fitted_cumulative_hazard",
        "fitted_survival",
        "predictor_names",
      ] {
        object.remove(key);
      }
      data["estimator"] = json!("streg_gompertz");
      if result.hazard_ratios.is_some() {
        data["hazard_ratio_scale"] = json!("one_unit_at_fixed_other_predictors");
      }
      data["distribution"] = json!("gompertz_proportional_hazards_entry_zero_single_spell");
      data["predictors"] = json!(result.predictor_names);
      data["support"] = json!("joint_finite_sample_then_positive_time_exact_binary_event_or_error");
      data["covariance"] = json!(if result.robust {
        "robust_full_joint_observed_information_score_sandwich"
      } else {
        "model_based_full_joint_observed_information"
      });
      data["covariance_parameter_names"] = json!(
        result
          .coefficients
          .iter()
          .map(|c| c.name.as_str())
          .chain(std::iter::once("gamma"))
          .collect::<Vec<_>>()
      );
      data["covariance_parameter_order"] = json!("ph_coefficients_then_natural_gamma");
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95.0);
      data["shape_interval"] =
        json!("natural_gamma_normal_wald_95_zero_tests_exponential_within_family");
      data["shape_units"] = json!("inverse_recorded_time_unit");
      data["negative_gamma_implies_positive_survival_mass_at_infinity"] =
        json!(result.shape.value < 0.0);
      data["log_likelihood_convention"] =
        json!("event_log_gompertz_density_and_nonevent_log_survival");
      data["normalized_log_likelihood_convention"] =
        json!("duration_density_plus_fixed_sum_event_log_time");
      data["null_model"] = json!(if result.include_intercept {
        "intercept_and_gamma_refitted_same_sample"
      } else {
        "zero_ph_index_gamma_refitted_same_sample"
      });
      data["likelihood_ratio_reference_distribution"] = json!(
        result
          .likelihood_ratio_p_value
          .map(|_| "asymptotic_chi_square")
      );
      data["omnibus_wald_reference_distribution"] =
        json!(result.omnibus_wald.p_value.map(|_| "asymptotic_chi_square"));
      data["survival_interpretation"] =
        json!("net_cause_specific_not_all_cause_survival_or_competing_risk_cumulative_incidence");
      data["converged"] = json!(true);
      data["convergence_coordinate_system"] =
        json!("rms_predictors_duration_rescaled_unrestricted_natural_gamma");
      data["convergence_score_normalization"] = json!("per_observation_mean");
      data["convergence_step_normalization"] = json!("1_plus_abs_parameter");
      data["convergence_tolerance"] = json!(1e-10);
      (data, "GompertzResult")
    }
    ExecutionResult::Weibull(result) => {
      let mut data = serde_json::to_value(result).expect("finite Weibull result");
      let object = data.as_object_mut().expect("Weibull result object");
      for key in [
        "fitted_xb",
        "fitted_hazard",
        "fitted_cumulative_hazard",
        "fitted_survival",
        "predictor_names",
      ] {
        object.remove(key);
      }
      let mut covariance_parameter_names = result
        .coefficients
        .iter()
        .map(|c| c.name.as_str())
        .chain(std::iter::once("lnshape"))
        .collect::<Vec<_>>();
      let frailty_kind = result.frailty_report().map(|(k, _)| k);
      let frailty = frailty_kind.is_some();
      if frailty {
        covariance_parameter_names.push("lnfrailty");
      }
      data["estimator"] = json!("streg_weibull");
      if result.hazard_ratios.is_some() {
        data["hazard_ratio_scale"] = json!(if frailty {
          "one_unit_at_fixed_other_predictors_and_frailty"
        } else {
          "one_unit_at_fixed_other_predictors"
        });
      }
      data["distribution"] = json!("weibull_proportional_hazards_entry_zero_single_spell");
      data["predictors"] = json!(result.predictor_names);
      data["support"] = json!("joint_finite_sample_then_positive_time_exact_binary_event_or_error");
      data["covariance"] = json!(if result.robust {
        "robust_full_joint_observed_information_score_sandwich"
      } else {
        "model_based_full_joint_observed_information"
      });
      data["covariance_parameter_names"] = json!(covariance_parameter_names);
      data["covariance_parameter_order"] = json!(if frailty {
        "ph_coefficients_then_lnshape_then_lnfrailty"
      } else {
        "ph_coefficients_then_lnshape"
      });
      if let Some(kind) = frailty_kind {
        add_frailty_predictions(&mut data, kind);
      }
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95.0);
      data["shape_interval"] =
        json!("exponentiated_logshape_normal_wald_95_shape_one_test_not_shape_zero");
      data["log_likelihood_convention"] =
        json!("event_log_weibull_density_and_nonevent_log_survival");
      data["normalized_log_likelihood_convention"] =
        json!("duration_density_plus_fixed_sum_event_log_time");
      data["null_model"] = json!(if result.include_intercept {
        "intercept_and_shape_refitted_same_sample"
      } else {
        "zero_ph_index_shape_refitted_same_sample"
      });
      if frailty {
        data["shape_interval"] = json!(
          "exponentiated_logshape_normal_wald_95_conditional_baseline_hazard_shape_one_test_not_shape_zero"
        );
        data["log_likelihood_convention"] =
          json!("event_log_marginal_weibull_frailty_density_and_nonevent_marginal_survival");
        data["normalized_log_likelihood_convention"] =
          json!("marginal_duration_density_plus_fixed_sum_event_log_time");
        data["null_model"] = json!(if result.include_intercept {
          "intercept_shape_frailty_refitted_same_sample"
        } else {
          "zero_ph_index_shape_frailty_refitted_same_sample"
        });
      }
      data["likelihood_ratio_reference_distribution"] = json!(
        result
          .likelihood_ratio_p_value
          .map(|_| "asymptotic_chi_square")
      );
      data["omnibus_wald_reference_distribution"] =
        json!(result.omnibus_wald.p_value.map(|_| "asymptotic_chi_square"));
      data["survival_interpretation"] =
        json!("net_cause_specific_not_all_cause_survival_or_competing_risk_cumulative_incidence");
      data["converged"] = json!(true);
      data["convergence_coordinate_system"] =
        json!("rms_predictors_positive_rescaled_natural_shape");
      if frailty {
        data["convergence_coordinate_system"] =
          json!("rms_predictors_positive_rescaled_natural_shape_lnfrailty");
      }
      data["convergence_score_normalization"] = json!("per_observation_mean");
      data["convergence_step_normalization"] = json!("1_plus_abs_parameter");
      data["convergence_tolerance"] = json!(1e-10);
      (data, "WeibullResult")
    }
    ExecutionResult::Tobit(result) => {
      let mut data = json!({
        "estimator":"tobit", "distribution":"iid_homoskedastic_gaussian",
        "outcome":result.outcome, "predictors":result.predictor_names,
        "include_intercept":result.include_intercept, "lower_limit":result.lower_limit,
        "censoring": if result.upper_limit.is_some() { "recorded_response_at_or_outside_limits" } else { "recorded_response_at_or_below_lower_limit" },
        "observation_count":result.observation_count, "left_censored_count":result.left_censored_count,
        "uncensored_count":result.uncensored_count, "sample":result.sample,
        "mean_uncensored_probability":result.mean_uncensored_probability,
        "mean_probability_gradient":result.mean_probability_gradient,
        "coefficients":result.coefficients, "scale":result.scale,
        "scale_interval":"exponentiated_log_scale_normal_wald_95_not_sigma_zero_test",
        "covariance_matrix":result.covariance,
        "covariance_parameter_names":result.coefficients.iter().map(|c|c.name.as_str()).chain(std::iter::once("lnsigma")).collect::<Vec<_>>(),
        "covariance_parameter_order":"location_coefficients_then_lnsigma",
        "covariance":"model_based_joint_observed_beta_lnsigma_information", "covariance_correction":1.0,
        "reference_distribution":"asymptotic_standard_normal", "confidence_level":95.0,
        "log_likelihood":result.log_likelihood,
        "log_likelihood_convention":tabdat_domain::TOBIT_LOG_LIKELIHOOD_CONVENTION,
        "null_log_likelihood":result.null_log_likelihood,
        "null_model":if result.include_intercept {"intercept_and_scale_refitted_same_sample_bound"}else{"zero_latent_location_scale_refitted_same_sample_bound"},
        "likelihood_ratio":result.likelihood_ratio, "likelihood_ratio_df":result.likelihood_ratio_df,
        "likelihood_ratio_p_value":result.likelihood_ratio_p_value,
        "likelihood_ratio_reference_distribution":result.likelihood_ratio_p_value.map(|_|"asymptotic_chi_square"),
        "converged":true, "iterations":result.iterations,
        "convergence_coordinate_system":"rms_predictors_delta_and_scaled_inverse_sigma",
        "convergence_score_normalization":"per_observation_mean",
        "convergence_step_normalization":"1_plus_abs_parameter", "convergence_tolerance":1e-10,
        "max_abs_scaled_score":result.max_abs_scaled_score,
        "max_abs_scaled_newton_step":result.max_abs_scaled_newton_step,
      });
      if let Some(upper) = result.upper_limit {
        data["upper_limit"] = json!(upper);
        data["right_censored_count"] = json!(result.right_censored_count);
      }
      (data, "TobitResult")
    }
    ExecutionResult::TobitMarginalEffects(result) => (
      json!({
        "estimator":"tobit", "effect":"average_continuous_observed_censored_mean_derivative",
        "sample":"retained_estimation_design", "lower_limit":result.lower_limit,
        "uncertainty":"conditional_on_observed_design_full_joint_beta_lnsigma_delta_method",
        "covariance":"model_based_joint_observed_beta_lnsigma_information", "covariance_correction":1.0,
        "reference_distribution":"asymptotic_standard_normal", "confidence_level":95.0,
        "observation_count":result.observation_count, "effects":result.effects,
      }),
      "TobitMarginalEffectsResult",
    ),
    ExecutionResult::Poisson(result) => {
      let mut data = json!({
        "estimator": "poisson", "outcome": result.outcome, "predictors": result.predictor_names,
        "include_intercept": result.include_intercept, "observation_count": result.observation_count,
        "zero_count": result.zero_count, "count_sum": result.count_sum,
        "coefficients": result.coefficients, "covariance_matrix": result.covariance,
        "covariance_parameter_names": result.coefficients.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        "covariance": if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_poisson_information" },
        "reference_distribution": "asymptotic_standard_normal", "confidence_level": 95.0,
        "log_likelihood": result.log_likelihood, "log_likelihood_convention": "poisson_count_pmf",
        "null_log_likelihood": result.null_log_likelihood,
        "null_model": if result.include_intercept { "intercept_only_estimated_mean" } else { "unit_mean_all_coefficients_zero" },
        "likelihood_ratio": result.likelihood_ratio, "likelihood_ratio_df": result.likelihood_ratio_df,
        "likelihood_ratio_p_value": result.likelihood_ratio_p_value,
        "likelihood_ratio_reference_distribution": result.likelihood_ratio_p_value.map(|_| "asymptotic_chi_square"),
        "omnibus_wald": binary_wald_json(result.omnibus_wald.as_ref()),
        "mcfadden_r_squared": result.mcfadden_r_squared, "residual_deviance": result.residual_deviance,
        "pearson_chi_square": result.pearson_chi_square, "df_residual": result.df_residual,
        "pearson_dispersion": result.pearson_dispersion,
        "dispersion_inference": "descriptive_not_a_panel_or_specification_test",
        "sample": result.sample, "converged": true, "iterations": result.iterations,
        "convergence_coordinate_system": "unit_column_norm", "convergence_absolute_tolerance": 1e-10,
        "max_abs_scaled_score": result.max_abs_scaled_score,
        "max_abs_scaled_newton_step": result.max_abs_scaled_newton_step,
      });
      add_count_cluster_metadata(
        &mut data,
        result.cluster.as_ref(),
        "cluster_sandwich_g_over_g_minus_1",
      );
      if let Some(variable) = &result.offset_variable {
        data["offset_variable"] = json!(variable);
        data["offset_coefficient"] = json!(1.0);
        data["linear_index"] = json!("x_beta_plus_offset");
        data["null_model"] = json!(if result.include_intercept {
          "intercept_only_with_same_fixed_offset"
        } else {
          "all_coefficients_zero_with_same_fixed_offset"
        });
      }
      if let Some(variable) = &result.exposure_variable {
        data["exposure_variable"] = json!(variable);
        data["exposure_coefficient"] = json!(1.0);
        data["linear_index"] = json!("x_beta_plus_log_exposure");
        data["null_model"] = json!(if result.include_intercept {
          "intercept_only_with_same_fixed_log_exposure"
        } else {
          "all_coefficients_zero_with_same_fixed_log_exposure"
        });
      }
      (data, "PoissonResult")
    }
    ExecutionResult::PoissonOverdispersionScoreTest(result) => {
      let mut data = serde_json::to_value(result).expect("finite overdispersion score test");
      data["estimator"] = json!(if result.method == "one_sided_nb1_variance_score" {
        "poisson_nb1_overdispersion_score"
      } else {
        "poisson_nb2_overdispersion_score"
      });
      data["effect"] = json!("one_sided_test_alpha_greater_than_zero");
      data["sample"] = json!("retained_estimation_design");
      data["uncertainty"] = json!("selected_score_variance_conditional_on_retained_fit");
      data["independent_unit"] = json!(if result.cluster.is_some() {
        "cluster"
      } else {
        "observation"
      });
      (data, "PoissonOverdispersionScoreTestResult")
    }
    ExecutionResult::PoissonMarginalEffects(result) => {
      let mut data = json!({
        "estimator": "poisson", "effect": "average_continuous_predictor_column_derivative",
        "sample": "retained_estimation_design", "uncertainty": "conditional_on_observed_design_delta_method",
        "covariance": if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_poisson_information" },
        "reference_distribution": "asymptotic_standard_normal", "confidence_level": 95.0,
        "observation_count": result.observation_count, "effects": result.effects,
      });
      add_count_cluster_metadata(
        &mut data,
        result.cluster.as_ref(),
        "cluster_sandwich_g_over_g_minus_1",
      );
      if let Some(variable) = &result.offset_variable {
        data["offset_variable"] = json!(variable);
        data["offset_treatment"] =
          json!("fixed_at_retained_values_in_derivatives_and_delta_uncertainty");
      }
      if let Some(variable) = &result.exposure_variable {
        data["exposure_variable"] = json!(variable);
        data["exposure_coefficient"] = json!(1.0);
        data["exposure_treatment"] =
          json!("fixed_at_retained_values_in_derivatives_and_delta_uncertainty");
      }
      (data, "PoissonMarginalEffectsResult")
    }
    ExecutionResult::CountProbabilities(result) => {
      let mut data = serde_json::to_value(&result.table).expect("finite count probability table");
      data["estimator"] = json!(match result.distribution {
        tabdat_domain::CountProbabilityLaw::Poisson => "poisson",
        tabdat_domain::CountProbabilityLaw::Nb2 { .. } => "nb2",
      });
      data["outcome"] = json!(result.outcome);
      data["distribution"] = json!(result.distribution);
      data["sample"] = json!(result.sample);
      data["sample_role"] = json!("retained_estimation_sample");
      data["probability_role"] = json!("mean_of_individual_plugin_conditional_probabilities");
      data["covariance_role"] = json!("does_not_establish_distribution");
      data["uncertainty"] = json!("not_computed");
      data["goodness_of_fit_test"] = json!("not_performed");
      (data, "CountProbabilityResult")
    }
    ExecutionResult::CountGoodnessOfFit(result) => {
      let mut data =
        serde_json::to_value(&result.test).expect("finite NB2 count goodness-of-fit result");
      data["estimator"] = json!("nb2_grouped_probability_gof");
      data["method"] = json!(if result.test.cluster.is_some() {
        "cluster_adjusted_score_influence_chi_square"
      } else {
        "andrews_score_adjusted_grouped_chi_square"
      });
      data["outcome"] = json!(result.outcome);
      data["sample"] = json!(result.sample);
      data["sample_role"] = json!("retained_estimation_sample");
      data["null_hypothesis"] = json!(if result.test.cluster.is_some() {
        "conditional_NB2_marginal_distribution_is_correctly_specified"
      } else {
        "conditional_NB2_distribution_is_correctly_specified"
      });
      data["reference_distribution"] = json!({
        "family": "chi_square",
        "degrees_of_freedom": result.test.degrees_of_freedom,
      });
      data["assumptions"] = if result.test.cluster.is_some() {
        json!([
          "independent_clusters",
          "correctly_specified_conditional_NB2_marginal_distribution",
          "many_independent_clusters_no_few_cluster_guarantee",
        ])
      } else {
        json!([
          "independent_observations",
          "correctly_specified_conditional_NB2_distribution",
        ])
      };
      (data, "CountGoodnessOfFitResult")
    }
    ExecutionResult::BinaryGoodnessOfFit(result) => {
      let mut data = serde_json::to_value(&result.test)
        .expect("finite binary Hosmer-Lemeshow goodness-of-fit result");
      data["estimator"] = json!(result.model);
      data["method"] = json!("hosmer_lemeshow_quantile_group_calibration");
      data["outcome"] = json!(result.outcome);
      data["sample"] = json!(result.sample);
      data["sample_role"] = json!("retained_estimation_sample");
      data["observation_count"] = json!(
        result
          .test
          .groups
          .iter()
          .map(|group| group.observation_count)
          .sum::<usize>()
      );
      data["covariance"] = json!("unweighted_model_based_bernoulli");
      data["reference_distribution"] = json!({
        "family": "chi_square",
        "degrees_of_freedom": result.test.degrees_of_freedom,
      });
      data["null_hypothesis"] =
        json!("observed_grouped_event_counts_match_retained_model_fitted_expectations");
      data["assumptions"] = json!([
        "independent_bernoulli_observations",
        "correctly_specified_binary_response_model",
      ]);
      data["grouping"] = json!("quantile_boundaries_keep_exact_fitted_probability_ties_together");
      data["sensitivity"] =
        json!("result_depends_on_requested_group_count_and_sparse_expected_cells");
      (data, "BinaryGoodnessOfFitResult")
    }
    ExecutionResult::BinaryClassification(result) => {
      let metrics = &result.metrics;
      (
        json!({
          "estimator": if result.model == tabdat_stats::BinaryModel::Logit { "logit" } else { "probit" },
          "method": "retained_sample_probability_cutoff_classification",
          "outcome": result.outcome,
          "sample": result.sample,
          "sample_role": "retained_estimation_sample",
          "observation_count": metrics.observation_count,
          "event_definition": "outcome_equals_1",
          "cutoff": metrics.cutoff,
          "classification_rule": "predicted_positive_when_probability_greater_than_or_equal_to_cutoff",
          "confusion": {
            "actual_positive_count": metrics.actual_positive_count,
            "actual_negative_count": metrics.actual_negative_count,
            "predicted_positive_count": metrics.predicted_positive_count,
            "predicted_negative_count": metrics.predicted_negative_count,
            "true_positive": metrics.true_positive,
            "false_positive": metrics.false_positive,
            "false_negative": metrics.false_negative,
            "true_negative": metrics.true_negative,
          },
          "metrics_percent": {
            "sensitivity": metrics.sensitivity,
            "specificity": metrics.specificity,
            "positive_predictive_value": metrics.positive_predictive_value,
            "negative_predictive_value": metrics.negative_predictive_value,
            "false_positive_rate_given_negative": metrics.false_positive_rate_given_negative,
            "false_negative_rate_given_positive": metrics.false_negative_rate_given_positive,
            "false_positive_rate_given_positive": metrics.false_positive_rate_given_positive,
            "false_negative_rate_given_negative": metrics.false_negative_rate_given_negative,
            "correctly_classified": metrics.correctly_classified,
          },
          "metric_units": "percent_0_to_100",
          "uncertainty": "not_computed",
        }),
        "BinaryClassificationResult",
      )
    }
    ExecutionResult::BayesMcmc(r) => {
      // Build the envelope directly to avoid materializing raw draws in JSON.
      let sample = r.sample.as_ref().map(|s| {
        json!({
          "total_observations": s.total_observations,
          "dropped_observations": s.dropped_observations,
        })
      });
      let sigma_prior = r.sigma_prior_scale.map(|scale| {
        json!({
          "family": "half_student_t", "df":4, "scale":scale
        })
      });
      let mut data = json!({
        "outcome": r.outcome, "predictors": r.predictors, "command_name": r.command_name,
        "include_intercept": r.include_intercept, "observation_count": r.observation_count,
        "sample":sample, "draws": r.draws, "burnin": r.burnin, "chains": r.chains, "thin": r.thin,
        "seed": r.seed, "sampler":r.sampler, "rng": tabdat_stats::BAYES_MCMC_RNG,
        "priors": r.priors, "predictor_centers":r.predictor_centers,
        "sigma_prior":sigma_prior, "ci_level":r.ci_level, "interval_method":"equal_tail",
        "estimates":r.estimates, "diagnostics": r.diagnostics,
      });
      if let Some(sur) = &r.sur {
        data["equations"] = json!(sur.equations);
        data["coefficient_prior_variance"] = json!(sur.prior_variance);
        data["precision_prior"] =
          json!({"family":"wishart","df":sur.precision_df,"scale":[[1,0],[0,1]]});
      }
      (data, "BayesMcmcResult")
    }
    ExecutionResult::BayesLincom(r) => (
      json!({"label":r.estimate.name,"mean":r.estimate.mean,"sd":r.estimate.sd,
        "mcse":r.estimate.mcse,"ci_level":0.95,"interval_method":"equal_tail",
        "ci_lower":r.estimate.ci_lower,"ci_upper":r.estimate.ci_upper,
        "probability_positive":r.probability_positive,"diagnostics":r.diagnostics}),
      "BayesLincomResult",
    ),
    ExecutionResult::PosteriorDrawsSaved {
      path,
      complete_observations,
      chains,
      draws,
    } => (
      json!({"path":path.to_string_lossy(), "complete_observations":complete_observations,
        "chains":chains, "draws":draws, "row_count": complete_observations * chains * draws,
        "format":"parquet"}),
      "PosteriorDrawsSavedResult",
    ),
    ExecutionResult::RegularizedCv {
      result: r,
      report_path,
    } => {
      use tabdat_stats::CvEstimator::*;
      let name = match r.estimator {
        Cvlasso => "CvlassoRegressionResult",
        Cvridge => "CvridgeRegressionResult",
        Cvelasticnet => "CvelasticnetRegressionResult",
      };
      let mut data = regularized_json(&r.fit);
      data["estimator"] = json!(r.estimator);
      data["cv"] = json!(r.cv);
      data["seed"] = json!(r.seed);
      data["shuffle"] = json!("pcg64");
      data["fold_sizes"] = json!(r.fold_sizes);
      data["grid"] = json!(r.grid);
      data["selected_index"] = json!(r.selected_index);
      data["selected_alpha"] = json!(r.fit.alpha);
      data["selected_l1_ratio"] = json!(r.fit.l1_ratio);
      data["mean_mse"] = json!(r.grid[r.selected_index].mean_mse);
      data["report_path"] = json!(report_path);
      (data, name)
    }
    ExecutionResult::Regularized(r) => {
      use tabdat_stats::RegularizedEstimator::*;
      let data = regularized_json(r);
      let name = match r.estimator {
        Lasso => "LassoRegressionResult",
        Ridge => "RidgeRegressionResult",
        Elasticnet => "ElasticnetRegressionResult",
        Postlasso => "PostlassoRegressionResult",
      };
      (data, name)
    }
    ExecutionResult::BayesLinear(r) => {
      let mut data = serde_json::to_value(r).expect("finite empirical Bayes result");
      if let Some(sample) = &r.sample {
        data["sample"] = json!({"total_observations":sample.total_observations,"dropped_observations":sample.dropped_observations});
      }
      data["estimator"] = json!("bayesian_ridge");
      data["precision_update"] = json!("mackay");
      data["prior_shape_rate"] = json!(1e-6);
      data["posterior_parameter_names"] = json!(r.predictors);
      data["posterior_method"] = json!("conditional_gaussian_slopes");
      data["credible_level"] = json!(95);
      data["intercept_treatment"] = json!(if r.include_intercept {
        "unpenalized_plugin"
      } else {
        "excluded"
      });
      (data, "BayesRegressionResult")
    }
    ExecutionResult::Dml(r) => {
      let mut data = serde_json::to_value(r).expect("finite dml result");
      for field in ["assignment", "outcome_fit", "treatment_fit"] {
        data.as_object_mut().unwrap().remove(field);
      }
      if let Some(s) = &r.sample {
        data["sample"] = json!({"total_observations":s.total_observations,"dropped_observations":s.dropped_observations});
      }
      data["estimator"] = json!("partial_linear_dml");
      data["nuisance"] = json!("lasso_squared_error");
      data["split_rng"] = json!("mt19937_randomstate_permutation");
      data["covariance"] = json!(if r.robust { "robust" } else { "nonrobust" });
      data["covariance_method"] = json!(if r.robust {
        "residual_hc1"
      } else {
        "residual_classical"
      });
      data["reference_distribution"] = json!("student_t");
      data["confidence_level"] = json!(95);
      data["assumptions"] = json!(
        "independent_sampling_conditional_exogeneity_overlap_constant_additive_treatment_effect_for_ate"
      );
      (data, "DmlRegressionResult")
    }
    ExecutionResult::DrDid(r) => {
      let mut data = serde_json::to_value(r).expect("finite drdid result");
      data.as_object_mut().unwrap().remove("influence");
      data["sample"] = json!({"total_observations":r.sample.total_observations,"dropped_observations":r.sample.dropped_observations});
      let mut notes = Vec::new();
      if r.dropped_covariate_units > 0 {
        notes.push(format!(
          "Note: drdid dropped {} unit(s) because covariates had missing or non-finite values.",
          r.dropped_covariate_units
        ));
      }
      data["notes"] = json!(notes);
      data["lci"] = json!(r.coefficients[0].confidence_lower);
      data["uci"] = json!(r.coefficients[0].confidence_upper);
      data["covariance"] = json!(if r.bootstrap.is_some() {
        "bootstrap"
      } else if r.robust {
        "robust"
      } else {
        "nonrobust"
      });
      data["covariance_method"] = json!(if r.bootstrap.is_some() {
        "paired_refit_iqr"
      } else {
        "paired_unit_influence"
      });
      data["reference_distribution"] = json!("standard_normal");
      data["confidence_level"] = json!(95);
      data["confidence_method"] = json!(if r.bootstrap.is_some() {
        "paired_absolute_deviation"
      } else {
        "normal"
      });
      data["assumptions"] =
        json!("stable_groups_no_anticipation_conditional_parallel_trends_overlap");
      (data, "DrDidRegressionResult")
    }
    ExecutionResult::Did(result) => {
      use tabdat_stats::CovarianceType;
      let (label, method) = match &result.covariance.covariance_type {
        CovarianceType::NonRobust => ("nonrobust".to_owned(), "classical_absorbed_df"),
        CovarianceType::RobustHc1 => ("robust".to_owned(), "row_hc1_absorbed_df"),
        CovarianceType::Cluster(id) => (format!("cluster({id})"), "unit_cr1_nested_unit_effects"),
      };
      let mut data = serde_json::to_value(result).expect("finite did result");
      data["sample"] = json!({"total_observations":result.sample.total_observations,"dropped_observations":result.sample.dropped_observations});
      data["estimator"] = json!("did_twfe");
      data["covariance"] = json!(label);
      data["covariance_method"] = json!(method);
      data["covariance_parameter_names"] = json!(result.covariance.parameter_names);
      data["covariance_matrix"] = json!(result.covariance.matrix);
      data["reference_distribution"] = json!("student_t");
      data["confidence_level"] = json!(95);
      data["assumptions"] =
        json!("common_adoption_stable_groups_no_anticipation_parallel_untreated_trends");
      (data, "DidRegressionResult")
    }
    ExecutionResult::PanelLogit(result) => {
      let mut data = serde_json::to_value(result).expect("finite panel logit fit");
      data["sample"] = json!({"total_observations":result.sample.total_observations,
        "dropped_observations":result.sample.dropped_observations});
      data["estimator"] = json!("conditional_fixed_effects_logit");
      data["covariance"] = json!(if result.robust { "robust" } else { "nonrobust" });
      data["covariance_method"] = json!(if result.robust {
        "unit_score_sandwich_g_over_g_minus_1"
      } else {
        "inverse_conditional_information"
      });
      data["covariance_parameter_names"] = json!(result.predictors);
      data["include_intercept"] = json!(false);
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95);
      data["assumptions"] =
        json!("independent_units_strictly_exogenous_predictors_conditional_logit_given_unit_total");
      (data, "XtLogitRegressionResult")
    }
    ExecutionResult::IvProbit(f) => {
      let mut data = serde_json::to_value(f).expect("finite IV probit fit");
      if let Some(sample) = &f.sample {
        data["sample"] = json!({"total_observations":sample.total_observations,"dropped_observations":sample.dropped_observations});
      }
      data["estimator"] = json!("ivprobit");
      data["method"] = json!("exactly_identified_joint_gaussian_ml");
      data["covariance"] = json!(if f.cluster.is_some() {
        "cluster_sandwich_g_over_g_minus_1"
      } else if f.robust {
        "robust_sandwich_n_over_n_minus_1"
      } else {
        "inverse_joint_observed_information"
      });
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["test_distribution"] = json!("asymptotic_chi_square");
      data["confidence_level"] = json!(95);
      data["converged"] = json!(true);
      data["brier_probability"] = json!("conditional");
      data["convergence_coordinate_system"] = json!("conditional_probit_unit_column_norm");
      data["convergence_absolute_tolerance"] = json!(1e-10);
      data["weak_instrument_robust"] = json!(false);
      (data, "IvProbitResult")
    }
    ExecutionResult::Fractional(f) => (
      json!({
        "estimator": "fracreg", "link": f.model, "objective": "bernoulli_quasi_log_likelihood",
        "outcome": f.outcome, "predictors": f.predictor_names, "include_intercept": f.include_intercept,
        "weighting": "equal_rows", "observation_count": f.observation_count,
        "sample": f.sample.as_ref().map(|s| json!({"total_observations": s.total_observations, "dropped_observations": s.dropped_observations})),
        "zero_count": f.zero_count, "one_count": f.one_count, "response_mean": f.response_mean,
        "quasi_log_likelihood": f.quasi_log_likelihood, "null_quasi_log_likelihood": f.null_quasi_log_likelihood,
        "mean_squared_error": f.mean_squared_error, "coefficients": f.coefficients,
        "covariance": if f.cluster.is_some() { "cluster_sandwich_g_over_g_minus_1" } else { "robust_sandwich_n_over_n_minus_1" },
        "bread": "inverse_observed_information", "cluster": f.cluster, "covariance_matrix": f.covariance,
        "omnibus_wald": binary_wald_json(Some(&f.omnibus_wald)),
        "reference_distribution": "asymptotic_standard_normal", "confidence_level": 95.0,
        "converged": true, "iterations": f.iterations, "convergence_coordinate_system": "unit_column_norm",
        "convergence_absolute_tolerance": 1e-10, "max_abs_scaled_score": f.max_abs_scaled_score,
        "max_abs_scaled_newton_step": f.max_abs_scaled_newton_step,
      }),
      "FractionalRegressionResult",
    ),
    ExecutionResult::EivLogit(fit) => {
      let mut data = serde_json::to_value(fit).expect("finite measurement-error result");
      if let Some(sample) = &fit.sample {
        data["sample"] = json!({"total_observations":sample.total_observations,"dropped_observations":sample.dropped_observations});
      }
      data["estimator"] = json!("eivlogit");
      data["latent_distribution"] = json!("uniform01");
      data["measurement_error"] = json!("independent_normal");
      data["covariance_type"] = json!(if fit.robust {
        "robust"
      } else {
        "observed_information"
      });
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95);
      (data, "EivLogitResult")
    }
    ExecutionResult::ControlFunction(result) => {
      let (label, method) = if let Some(c) = &result.cluster {
        (
          format!("cluster({})", c.variable),
          "stacked_cluster_sandwich_g_over_g_minus_1",
        )
      } else if result.robust {
        ("robust".to_owned(), "stacked_row_sandwich_n_over_n_minus_1")
      } else {
        (
          "nonrobust".to_owned(),
          "stacked_system_homoskedastic_unadjusted",
        )
      };
      let mut data = serde_json::to_value(result).expect("finite linear control function fit");
      data["sample"] = result.sample.as_ref().map_or(Value::Null, |s| {
        json!({
          "total_observations":s.total_observations,"dropped_observations":s.dropped_observations
        })
      });
      data["estimator"] = json!("linear_control_function");
      data["covariance"] = json!(label);
      data["covariance_method"] = json!(method);
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95);
      data["r_squared_equation"] = json!("augmented");
      data["assumptions"] = json!(
        "valid_instruments_strong_identification_linear_residual_inclusion_independent_rows_or_many_independent_clusters"
      );
      (data, "CfRegressionResult")
    }
    ExecutionResult::ZeroInflated(result) | ExecutionResult::Hurdle(result) => {
      use tabdat_stats::TwoPartCountLaw::{Nb2, Poisson};
      let (estimator, kind) = match (result.is_hurdle(), result.law) {
        (true, Poisson) => ("hurdle_poisson", "HurdleRegressionResult"),
        (true, Nb2) => ("hurdle_nb2", "HurdleRegressionResult"),
        (false, Poisson) => ("zero_inflated_poisson", "ZipRegressionResult"),
        (false, Nb2) => ("zero_inflated_nb2", "ZinbRegressionResult"),
      };
      let (label, method) = if let Some(c) = &result.cluster {
        (
          format!("cluster({})", c.variable),
          "joint_score_sandwich_g_over_g_minus_1",
        )
      } else if result.robust {
        ("robust".to_owned(), "joint_score_sandwich_n_over_n_minus_1")
      } else {
        ("nonrobust".to_owned(), "joint_observed_information")
      };
      let mut data = serde_json::to_value(result).expect("finite two-part count fit");
      data["sample"] = result.sample.as_ref().map_or(Value::Null, |s| {
        json!({
          "total_observations":s.total_observations,"dropped_observations":s.dropped_observations
        })
      });
      data["estimator"] = json!(estimator);
      if result.is_hurdle() {
        data["positive_link"] = json!("logit");
        data["zero_truncated"] = json!(true);
        data["positive_observations"] = json!(result.observation_count - result.observed_zeros);
      } else {
        data["inflation_link"] = json!("logit");
      }
      data["count_link"] = json!("log");
      data["covariance"] = json!(label);
      data["covariance_method"] = json!(method);
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["confidence_level"] = json!(95);
      data["parameter_count"] = json!(result.coefficients.len());
      data["optimization"] = json!("two_start_interior_local_ml");
      data["null_model"] = json!(if !result.include_intercept {
        "unavailable_without_intercepts"
      } else if result.log_likelihood_null.is_none() {
        "unavailable_no_interior_null_fit"
      } else if result.is_hurdle() {
        "count_and_positive_intercepts"
      } else {
        "count_and_inflation_intercepts"
      });
      (data, kind)
    }
    ExecutionResult::Nbreg(result) => {
      let mut data = json!({
        "estimator": "nb2", "outcome": result.outcome, "predictors": result.predictor_names,
        "include_intercept": result.include_intercept, "observation_count": result.observation_count,
        "zero_count": result.zero_count, "count_sum": result.count_sum,
        "mean_parameter_count": result.coefficients.len(), "parameter_count": result.coefficients.len()+1,
        "coefficients": result.coefficients, "covariance_matrix": result.covariance,
        "covariance_parameter_names": result.coefficients.iter().map(|c| c.name.as_str()).chain(std::iter::once("lnalpha")).collect::<Vec<_>>(),
        "covariance": if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_joint_observed_information" },
        "reference_distribution": "asymptotic_standard_normal", "confidence_level": 95.0,
        "variance_function": "mu_plus_alpha_mu_squared", "dispersion_parameterization": "alpha_exp_lnalpha_size_inverse_alpha",
        "dispersion": result.dispersion,
        "dispersion_boundary_test": "not_implemented_no_normal_alpha_zero_test",
        "dispersion_test": result.dispersion_test,
        "sample": result.sample,
      });
      let diagnostics = json!({
        "log_likelihood": result.log_likelihood, "log_likelihood_convention": "nb2_count_pmf",
        "null_log_likelihood": result.null_log_likelihood, "null_alpha": result.null_alpha,
        "null_model": if result.include_intercept { "intercept_only_mean_and_dispersion_reestimated" } else { "unit_mean_dispersion_reestimated" },
        "likelihood_ratio": result.likelihood_ratio, "likelihood_ratio_df": result.likelihood_ratio_df,
        "likelihood_ratio_p_value": result.likelihood_ratio_p_value,
        "likelihood_ratio_reference_distribution": result.likelihood_ratio_p_value.map(|_| "asymptotic_chi_square"),
        "omnibus_wald": binary_wald_json(result.omnibus_wald.as_ref()),
        "mcfadden_r_squared": result.mcfadden_r_squared, "residual_deviance": result.residual_deviance,
        "pearson_chi_square": result.pearson_chi_square, "df_residual": result.df_residual,
        "pearson_dispersion": result.pearson_dispersion,
        "dispersion_inference": "descriptive_not_a_panel_or_specification_test",
        "converged": true, "iterations": result.iterations,
        "iterations_role": "full_model_outer_iterations",
        "convergence_coordinate_system": "unit_mean_design_column_norm_and_log_alpha_sqrt_n",
        "convergence_absolute_tolerance": 1e-10,
        "max_abs_scaled_score": result.max_abs_scaled_score,
        "max_abs_scaled_newton_step": result.max_abs_scaled_newton_step,
        "supported_maximum_count": 100000, "supported_log_alpha_open_bounds": [-12.0,12.0],
      });
      data
        .as_object_mut()
        .unwrap()
        .extend(diagnostics.as_object().unwrap().clone());
      add_count_cluster_metadata(
        &mut data,
        result.cluster.as_ref(),
        "cluster_joint_score_sandwich_g_over_g_minus_1",
      );
      if let Some(variable) = &result.offset_variable {
        data["offset_variable"] = json!(variable);
        data["offset_coefficient"] = json!(1.0);
        data["linear_index"] = json!("x_beta_plus_offset");
        data["null_model"] = json!(if result.include_intercept {
          "intercept_and_dispersion_reestimated_with_same_fixed_offset"
        } else {
          "all_beta_zero_dispersion_reestimated_with_same_fixed_offset"
        });
      }
      if let Some(variable) = &result.exposure_variable {
        data["exposure_variable"] = json!(variable);
        data["exposure_coefficient"] = json!(1.0);
        data["linear_index"] = json!("x_beta_plus_log_exposure");
        data["null_model"] = json!(if result.include_intercept {
          "intercept_and_dispersion_reestimated_with_same_fixed_log_exposure"
        } else {
          "all_beta_zero_dispersion_reestimated_with_same_fixed_log_exposure"
        });
      }
      (data, "NbregResult")
    }
    ExecutionResult::NbregMarginalEffects(result) => {
      let mut data = json!({
        "estimator": "nb2", "effect": "average_continuous_predictor_column_derivative",
        "sample": "retained_estimation_design", "uncertainty": "conditional_on_observed_design_delta_method",
        "covariance": if result.robust { "robust_sandwich_n_over_n_minus_1" } else { "model_based_joint_observed_information" },
        "covariance_role": "beta_block_of_full_joint_beta_lnalpha_covariance",
        "reference_distribution": "asymptotic_standard_normal", "confidence_level": 95.0,
        "observation_count": result.observation_count, "effects": result.effects,
      });
      add_count_cluster_metadata(
        &mut data,
        result.cluster.as_ref(),
        "cluster_joint_score_sandwich_g_over_g_minus_1",
      );
      if let Some(variable) = &result.offset_variable {
        data["offset_variable"] = json!(variable);
        data["offset_treatment"] =
          json!("fixed_at_retained_values_in_derivatives_and_delta_uncertainty");
      }
      if let Some(variable) = &result.exposure_variable {
        data["exposure_variable"] = json!(variable);
        data["exposure_coefficient"] = json!(1.0);
        data["exposure_treatment"] =
          json!("fixed_at_retained_values_in_derivatives_and_delta_uncertainty");
      }
      (data, "NbregMarginalEffectsResult")
    }
    ExecutionResult::Regression(result) => (regression_result_data(result), "RegressionResult"),
    ExecutionResult::HausmanTaylor(result) => (json!(result), "HausmanTaylorResult"),
    ExecutionResult::RandomEffects(result) => (
      random_effects_result_data(result),
      if result.result.group_size == 0 && result.result.ml.is_some() {
        "UnbalancedRandomEffectsMlResult"
      } else if result.result.group_size == 0 {
        "UnbalancedRandomEffectsGlsResult"
      } else {
        "RandomEffectsResult"
      },
    ),
    ExecutionResult::BetweenEffects(state) => {
      (between_effects_result_data(state), "BetweenEffectsResult")
    }
    ExecutionResult::FixedEffects(result) => {
      (fixed_effects_result_data(result), "FixedEffectsResult")
    }
    ExecutionResult::Ttest(result) => (ttest_result_data(result), "TtestResult"),
    ExecutionResult::Prediction(result) => (
      json!({"dataset": dataset_info_data(&result.dataset)}),
      "PredictionResult",
    ),
    ExecutionResult::HazardContrast(result) => {
      let mut data = json!(result);
      data["reference_distribution"] = json!("asymptotic_standard_normal");
      data["null_hazard_ratio"] = json!(1.);
      (data, "HazardContrastResult")
    }
    ExecutionResult::Lincom(result) => (json!(result), "LincomResult"),
    ExecutionResult::Test(result) => (json!(result), "TestResult"),
    _ => return None,
  };

  let envelope = ResultEnvelope::new(data, result_type);
  Some(serde_json::to_string(&envelope).expect("JSON value envelopes serialize infallibly"))
}

fn persistence_result_data(path: &std::path::Path, dataset: &DatasetInfo) -> Value {
  json!({"path": path.to_string_lossy(), "dataset": dataset_info_data(dataset)})
}

fn table_result_data(headers: &[String], rows: &[Vec<CellValue>]) -> Value {
  json!({
    "headers": headers,
    "rows": rows.iter().map(|row| row.iter().map(cell_value_data).collect::<Vec<_>>()).collect::<Vec<_>>(),
  })
}

fn codebook_result_data(result: &CodebookResult) -> Value {
  json!({
    "missing_definition": "sql_null", "example_limit": 3, "examples_nonfinite_encoding": "null",
    "rows": result.rows.iter().map(|row| json!({
      "variable": row.variable, "data_type": row.data_type,
      "nonmissing": row.nonmissing, "missing": row.missing, "distinct": row.distinct,
      "examples": row.examples.iter().map(cell_value_data).collect::<Vec<_>>(),
    })).collect::<Vec<_>>()
  })
}

fn missing_result_data(result: &MissingResult) -> Value {
  json!({
    "missing_definition": "sql_null",
    "rows": result.rows.iter().map(|row| json!({
      "variable": row.variable, "data_type": row.data_type, "total": row.total,
      "missing": row.missing, "nonmissing": row.nonmissing,
      "missing_percent": Number::from_f64(row.missing_percent),
    })).collect::<Vec<_>>()
  })
}

fn ttest_group_data(group: &TtestGroupStats, count: Option<usize>) -> Value {
  json!({
    "name": group.name, "count": count,
    "mean": Number::from_f64(group.mean), "standard_error": Number::from_f64(group.standard_error),
    "standard_deviation": Number::from_f64(group.standard_deviation),
    "ci_lower": Number::from_f64(group.ci_lower), "ci_upper": Number::from_f64(group.ci_upper),
  })
}

fn ttest_result_data(result: &TtestResult) -> Value {
  // Independent differences store legacy residual-df/zero, not an observation
  // count. Never expose that field as a sample size in the CLI contract.
  let difference_count = result
    .by_variable
    .is_none()
    .then_some(result.difference_stats.observations);
  json!({
    "varname1": result.varname1, "varname2": result.varname2, "by_variable": result.by_variable,
    "is_paired": result.is_paired, "is_welch": result.is_welch,
    "null_value": Number::from_f64(result.null_value), "reference_distribution": "student_t", "ci_level": 95.0,
    "group1_stats": ttest_group_data(&result.group1_stats, Some(result.group1_stats.observations)),
    "group2_stats": result.group2_stats.as_ref().map(|group| ttest_group_data(group, Some(group.observations))),
    "combined_stats": result.combined_stats.as_ref().map(|group| ttest_group_data(group, Some(group.observations))),
    "difference_stats": ttest_group_data(&result.difference_stats, difference_count),
    "t_statistic": Number::from_f64(result.t_statistic), "degrees_of_freedom": Number::from_f64(result.degrees_of_freedom),
    "p_left": Number::from_f64(result.p_left), "p_two": Number::from_f64(result.p_two), "p_right": Number::from_f64(result.p_right),
  })
}

fn random_effects_result_data(state: &tabdat_domain::RandomEffectsState) -> Value {
  let r = &state.result;
  let fit = &r.gls;
  let clustered = matches!(
    fit.covariance.covariance_type,
    tabdat_domain::CovarianceType::Cluster(_)
  );
  let covariance = if r.ml.is_some() && !clustered {
    "observed_information".into()
  } else if clustered {
    format!("cluster({})", r.entity_variable)
  } else {
    "nonrobust".into()
  };
  let mut data = json!({
    "estimator":fit.diagnostics.method, "outcome":r.outcome,"predictors":r.predictor_names,
    "entity_variable":r.entity_variable,"time_variable":state.time_variable,"entity_data_type":state.entity_data_type,
    "observation_count":fit.fit_statistics.observation_count,"group_count":r.group_count,"group_size":r.group_size,
    "df_residual":fit.fit_statistics.degrees_of_freedom,"reference_distribution":"normal","covariance":covariance,
    "covariance_convention": if clustered { "unit_grouped_quasi_demeaned_scores" } else { "quasi_demeaned_rss_over_n_minus_k" },
    "covariance_matrix":fit.covariance.matrix,"covariance_parameter_names":fit.parameter_names,
    "sigma_e_squared":r.sigma_e_squared,"sigma_u_squared":r.sigma_u_squared,"raw_sigma_u_squared":r.raw_sigma_u_squared,
    "variance_component_method":if r.ml.is_some() { "balanced_gaussian_marginal_ml" } else if r.component_method == tabdat_stats::RandomEffectsComponentMethod::EqualGroupBetween { "equal_group_between" } else if r.group_size == 0 { "unbalanced_swamy_arora" } else { "balanced_swamy_arora" },
    "theta":r.theta,"rho":r.rho,
    "transformed_root_mse":fit.fit_statistics.root_mse,"transformed_rss":fit.fit_statistics.residual_sum_of_squares,
    "wald_statistic":r.wald_statistic,"wald_p_value":r.wald_p_value,"wald_df":r.predictor_names.len(),"wald_reference":"chi_square",
    "sample":fit.sample.as_ref().map(|s|json!({"total_observations":s.total_observations,"dropped_observations":s.dropped_observations})),
    "coefficients":fit.coefficients.iter().zip(&r.confidence_intervals).map(|(c,ci)|json!({"name":c.name,"value":c.value,"standard_error":c.standard_error,
      "statistic":c.statistic,"p_value":c.p_value,"ci_lower":ci[0],
      "ci_upper":ci[1],"ci_level":95})).collect::<Vec<_>>()
  });
  if let Some(ml) = &r.ml {
    data["covariance_convention"] = json!(if ml.cluster.is_some() {
      "unit_grouped_joint_ml_scores_observed_bread"
    } else if ml.unit_variance_boundary() {
      "constrained_observed_information"
    } else {
      "joint_observed_information"
    });
    data["ml"] = json!(ml);
    data["ml"]["unit_variance_boundary"] = json!(ml.unit_variance_boundary());
    data["log_likelihood"] = json!(ml.log_likelihood);
    match r.variance_component_inference() {
      Ok(Some(inference)) => {
        data["ml"]["variance_component_inference"] = json!(inference);
      }
      Ok(None) => {
        data["ml"]["variance_component_inference_unavailable_reason"] =
          json!("variance-component inference requires an ML result");
      }
      Err(error) => {
        data["ml"]["variance_component_inference_unavailable_reason"] = json!(error.to_string());
      }
    }
    if r.group_size == 0 {
      let (minimum, maximum) = r.group_size_range().unwrap_or((0, 0));
      let (theta_min, theta_max) = r.theta_range().unwrap_or((f64::NAN, f64::NAN));
      data["balanced"] = json!(false);
      data["group_size"] = Value::Null;
      data["minimum_group_size"] = json!(minimum);
      data["maximum_group_size"] = json!(maximum);
      data["theta"] = Value::Null;
      data["theta_at_minimum_group_size"] = json!(r.theta);
      data["theta_min"] = json!(theta_min);
      data["theta_max"] = json!(theta_max);
      data["eta_reference_group_size"] = json!(minimum);
      data["variance_component_method"] = json!("unbalanced_gaussian_marginal_ml");
    }
  } else if r.group_size == 0 {
    let (minimum, maximum) = r.group_size_range().unwrap_or((0, 0));
    let (theta_min, theta_max) = r.theta_range().unwrap_or((f64::NAN, f64::NAN));
    data["balanced"] = json!(false);
    data["group_size"] = Value::Null;
    data["minimum_group_size"] = json!(minimum);
    data["maximum_group_size"] = json!(maximum);
    data["theta"] = Value::Null;
    data["theta_at_minimum_group_size"] = json!(r.theta);
    data["theta_min"] = json!(theta_min);
    data["theta_max"] = json!(theta_max);
  }
  if clustered {
    let n = fit.fit_statistics.observation_count;
    let g = r.group_count;
    let k = fit.parameter_names.len();
    data["cluster"] = if let Some(cluster) = r.ml.as_ref().and_then(|ml| ml.cluster.as_ref()) {
      json!({"variable":r.entity_variable,"group_count":g,
        "finite_sample_multiplier":cluster.finite_sample_multiplier,
        "correction_convention":"gaussian_marginal_ml_full_joint_scores_g_over_g_minus_1",
        "independence_assumption":"across_units"})
    } else {
      json!({"variable":r.entity_variable,"group_count":g,
        "finite_sample_multiplier":g as f64/(g-1) as f64*(n-1) as f64/(n-k) as f64,
        "correction_convention":"plm_arellano_sss_transformed_gls","independence_assumption":"across_units"})
    };
  }
  if let Some(reason) = &r.wald_unavailable_reason {
    data["wald_unavailable_reason"] = json!(reason);
  }
  data
}

fn between_effects_result_data(state: &tabdat_domain::BetweenEffectsState) -> Value {
  let r = &state.result;
  let fit = &r.regression;
  let robust = matches!(
    fit.covariance.covariance_type,
    tabdat_stats::CovarianceType::RobustHc1
  );
  let g = r.units.len();
  let df = fit.degrees_of_freedom();
  json!({
    "estimator":"between_effects", "outcome":r.outcome, "predictors":r.predictor_names,
    "entity_variable":r.entity_variable,"entity_data_type":state.entity_data_type,"time_variable":state.time_variable,
    "sample":r.source_sample,"observation_count":r.source_sample.retained_indices.len(),
    "group_count":g,"units":r.units,"unit_weighting":"equal",
    "coefficients":fit.coefficients,"confidence_intervals_95":r.confidence_intervals_95,
    "covariance":if robust {"hc1_between_unit_means"} else {"model_based_between"},
    "covariance_correction":if robust {g as f64 / df as f64} else {1.0},
    "covariance_parameter_names":fit.parameter_names,"covariance_matrix":fit.covariance.matrix,
    "reference_distribution":"student_t","inference_degrees_of_freedom":df,
    "mean_fit":fit.fit_statistics,"mean_fitted_values":fit.fitted_values,"mean_residuals":fit.residuals,
    "slope_test_p_value":r.slope_test_p_value,"slope_test_numerator_df":r.predictor_names.len(),
    "overall_correlation_squared":r.overall_correlation_squared,
    "within_correlation_squared":r.within_correlation_squared
  })
}

fn fixed_effects_result_data(state: &tabdat_domain::FixedEffectsState) -> Value {
  let result = &state.result;
  let fit = &result.within;
  let stats = &fit.fit_statistics;
  let n = stats.observation_count;
  let g = result.effects.len();
  let p = fit.parameter_names.len();
  let clustered = matches!(
    fit.covariance.covariance_type,
    tabdat_domain::CovarianceType::Cluster(_)
  );
  let inference_df = if clustered {
    g.saturating_sub(1)
  } else {
    stats.degrees_of_freedom
  };
  let covariance = if clustered {
    format!("cluster({})", result.entity_variable)
  } else {
    "nonrobust".into()
  };
  let mut data = json!({
    "estimator":"within_fixed_effects","outcome":result.outcome,"predictors":fit.parameter_names,
    "entity_variable":result.entity_variable,"time_variable":state.time_variable,"entity_data_type":state.entity_data_type,
    "observation_count":n,"group_count":g,"slope_count":p,"absorbed_intercepts":g,
    "df_residual":stats.degrees_of_freedom,"inference_df":inference_df,"reference_distribution":"student_t",
    "covariance":covariance,"covariance_matrix":fit.covariance.matrix,"covariance_parameter_names":fit.parameter_names,
    "within_r_squared":stats.r_squared.and_then(Number::from_f64),"conditional_r_squared":result.conditional_r_squared.and_then(Number::from_f64),
    "root_mse":stats.root_mse.and_then(Number::from_f64),"residual_sum_of_squares":stats.residual_sum_of_squares.and_then(Number::from_f64),
    "within_total_sum_of_squares":stats.total_sum_of_squares.and_then(Number::from_f64),
    "minimum_group_size":result.minimum_group_size,"maximum_group_size":result.maximum_group_size,"singleton_groups":result.singleton_groups,
    "common_intercept":Number::from_f64(result.common_intercept),"common_intercept_inference":"normalization_point_only",
    "unit_effect_normalization":"estimation_observation_weighted_zero_mean",
    "sample":fit.sample.as_ref().map(|sample|json!({"total_observations":sample.total_observations,"dropped_observations":sample.dropped_observations})),
    "coefficients":fit.coefficients.iter().map(|c|json!({"name":c.name,"value":Number::from_f64(c.value),
      "standard_error":c.standard_error.and_then(Number::from_f64),"statistic":c.statistic.and_then(Number::from_f64),"p_value":c.p_value.and_then(Number::from_f64)})).collect::<Vec<_>>()
  });
  if let Some(model) = &result.normalized_level {
    let mut weights = vec![0.0; model.parameters.len()];
    weights[0] = 1.0;
    if let Ok(inference) = model.linear_combination_with_inference(&weights, 0.0, 95.0) {
      data["common_intercept_inference"] = json!("classical_student_t");
      data["common_intercept_statistics"] = json!({
        "name":"_cons","value":Number::from_f64(inference.estimate),
        "standard_error":Number::from_f64(inference.standard_error),
        "statistic":inference.statistic.and_then(Number::from_f64),
        "p_value":Number::from_f64(inference.p_value),
        "ci_lower":Number::from_f64(inference.ci_lower),"ci_upper":Number::from_f64(inference.ci_upper),
        "confidence_level":inference.confidence_level,"degrees_of_freedom":inference.degrees_of_freedom
      });
      data["normalized_level"] = json!({"parameter_names":model.parameter_names,
        "parameters":model.parameters,"covariance_matrix":model.covariance.matrix,
        "inference_df":model.degrees_of_freedom,"reference_distribution":"student_t"});
    }
  }
  if let Some(reason) = &result.normalized_level_unavailable_reason {
    data["common_intercept_inference_unavailable_reason"] = json!(reason);
  }
  if clustered {
    data["cluster"] = json!({"variable":result.entity_variable,"group_count":g,
      "finite_sample_multiplier":Number::from_f64(g as f64/g.saturating_sub(1) as f64*(n-1) as f64/(n-p) as f64),
      "correction_convention":"plm_arellano_sss_nested_unit_effects","independence_assumption":"across_units"});
  }
  if let Some(test) = &result.unit_effects_f_test {
    data["unit_effects_f_test"] = json!({
      "null":"all unit intercepts are equal",
      "f_statistic":Number::from_f64(test.f_statistic),
      "df_num":test.df_num,
      "df_denom":test.df_denom,
      "p_value":Number::from_f64(test.p_value),
      "reference":"classical_homoskedastic_pooled_vs_within",
      "exact_finite_sample_requires_normal_errors":true
    });
  }
  if let Some(reason) = &result.unit_effects_f_test_unavailable_reason {
    data["unit_effects_f_test_unavailable_reason"] = json!(reason);
  }
  if let Some(test) = &result.mundlak_test {
    data["mundlak_test"] = json!({
      "null":"unit-mean coefficients are zero (correlated random effects)",
      "f_statistic":Number::from_f64(test.f_statistic),
      "df_num":test.df_num,
      "df_denom":test.df_denom,
      "p_value":Number::from_f64(test.p_value),
      "tested_variables":test.tested_variables,
      "reference":"cluster_robust_mundlak_wald"
    });
  }
  if let Some(reason) = &result.mundlak_test_unavailable_reason {
    data["mundlak_test_unavailable_reason"] = json!(reason);
  }
  data
}

fn regression_result_data(result: &RegressionResult) -> Value {
  let mut data = json!({
    "outcome": result.outcome, "predictors": result.predictors,
    "estimator": result.estimator, "covariance": result.covariance,
    "observation_count": result.observation_count, "include_intercept": result.include_intercept,
    "df_residual": result.least_squares.fit_statistics.degrees_of_freedom,
    "r_squared": result.r_squared.and_then(Number::from_f64),
    "adjusted_r_squared": result.adjusted_r_squared.and_then(Number::from_f64),
    "root_mse": result.root_mse.and_then(Number::from_f64),
    "log_likelihood": result.gaussian_working_log_likelihood().and_then(Number::from_f64),
    "log_likelihood_convention": result.gaussian_working_log_likelihood().map(|_| "gaussian_working_model_ml_variance_rss_over_n"),
    "covariance_matrix": result.least_squares.covariance.matrix,
    "covariance_parameter_names": result.least_squares.covariance.parameter_names,
    "sample": result.least_squares.sample.as_ref().map(|sample| json!({
      "total_observations": sample.total_observations, "dropped_observations": sample.dropped_observations,
    })),
    "coefficients": result.coefficients.iter().map(|coefficient| json!({
      "name": coefficient.name, "value": Number::from_f64(coefficient.value),
      "standard_error": coefficient.standard_error.and_then(Number::from_f64),
      "statistic": coefficient.statistic.and_then(Number::from_f64),
      "p_value": coefficient.p_value.and_then(Number::from_f64),
    })).collect::<Vec<_>>()
  });
  if let Some(first_stage) = &result.first_stage {
    data["first_stage"] = json!({
      "test": "classical_excluded_instrument_partial_f",
      "weak_iv_robust_inference_available": false,
      "joint_ar_postestimation_available": true,
      "scalar_ar_confidence_set_available": first_stage.len() == 1
        && (result.covariance == "nonrobust"
          || first_stage[0].excluded_instruments.len() <= 25),
      "coefficient_inference": "conventional_t_not_weak_iv_robust",
      "rows": first_stage.iter().map(|diagnostic| json!({
        "endogenous": diagnostic.endogenous,
        "excluded_instruments": diagnostic.excluded_instruments,
        "observation_count": diagnostic.observation_count,
        "numerator_df": diagnostic.numerator_df,
        "denominator_df": diagnostic.denominator_df,
        "partial_r_squared": diagnostic.partial_r_squared.and_then(Number::from_f64),
        "shea_partial_r_squared": diagnostic.shea_partial_r_squared.and_then(Number::from_f64),
        "f_statistic": diagnostic.f_statistic.and_then(Number::from_f64),
        "p_value": diagnostic.p_value.and_then(Number::from_f64),
      })).collect::<Vec<_>>()
    });
  }
  // Additive: absent for legacy continuous-only fits and IV, so existing
  // envelopes keep their shape while factor designs stay machine-readable.
  if !result.design_terms.is_empty() {
    data["design_terms"] = serde_json::to_value(&result.design_terms).expect("finite design terms");
  }
  data
}

fn summary_row_data(row: &SummaryRow) -> Value {
  json!({
    "variable": row.variable,
    "count": row.count,
    "mean": row.mean.and_then(Number::from_f64),
    "std_dev": row.std_dev.and_then(Number::from_f64),
    "minimum": row.minimum.as_ref().map(cell_value_data),
    "maximum": row.maximum.as_ref().map(cell_value_data),
  })
}

fn summarize_result_data(result: &SummarizeResult) -> Value {
  json!({"rows": result.rows.iter().map(summary_row_data).collect::<Vec<_>>()})
}

fn preview_result_data(result: &PreviewResult) -> Value {
  json!({
    "columns": result.columns,
    "rows": result.rows.iter().map(|row| row.iter().map(cell_value_data).collect::<Vec<_>>()).collect::<Vec<_>>(),
  })
}

fn cell_value_data(value: &CellValue) -> Value {
  match value {
    CellValue::Null => Value::Null,
    CellValue::Boolean(value) => json!(value),
    CellValue::SignedInteger(value) => Value::Number(
      Number::from_i128(*value).expect("arbitrary precision is enabled for JSON results"),
    ),
    CellValue::UnsignedInteger(value) => Value::Number(
      Number::from_u128(*value).expect("arbitrary precision is enabled for JSON results"),
    ),
    CellValue::Float(value) => Number::from_f64(*value).map_or(Value::Null, Value::Number),
    CellValue::Decimal { scale, value, .. } => Value::String(decimal_string(*value, *scale)),
    CellValue::Text(value) => Value::String(value.clone()),
    CellValue::Bytes(value) => Value::String(format!("base64:{}", BASE64.encode(value))),
  }
}

fn decimal_string(value: i128, scale: u8) -> String {
  let scale = usize::from(scale);
  let digits = value.unsigned_abs().to_string();
  let formatted = if scale == 0 {
    digits
  } else if digits.len() <= scale {
    format!("0.{}{}", "0".repeat(scale - digits.len()), digits)
  } else {
    let split = digits.len() - scale;
    format!("{}.{}", &digits[..split], &digits[split..])
  };

  if value.is_negative() {
    format!("-{formatted}")
  } else {
    formatted
  }
}

fn load_result_data(result: &LoadResult) -> Value {
  json!({ "dataset": dataset_info_data(&result.dataset) })
}

fn dataset_info_data(dataset: &DatasetInfo) -> Value {
  // Keep the Python DatasetInfo field set; panel and label metadata are not
  // represented by this bounded Rust result type.
  json!({
    "columns": dataset.columns.iter().map(|column| json!({
      "data_type": column.data_type,
      "name": column.name,
    })).collect::<Vec<_>>(),
    "execution_mode": match dataset.execution_mode {
      ExecutionMode::Eager => "eager",
      ExecutionMode::Lazy => "lazy",
    },
    "label_metadata": null,
    "lazy_engine": match dataset.lazy_engine {
      Some(LazyEngine::DuckDb) => Some("duckdb"),
      Some(LazyEngine::Polars) => Some("polars"),
      None => None,
    },
    "panel_metadata": null,
    "path": dataset.source.to_string_lossy(),
    "row_count": dataset.row_count,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn xtsum_json_envelope_preserves_order_counts_and_undefined_moments() {
    let result = ExecutionResult::XtSum(tabdat_domain::XtSumResult {
      id_variable: "firm".into(),
      rows: vec![tabdat_domain::XtSumRow {
        variable: "x".into(),
        overall_n: 2,
        overall_mean: Some(3.0),
        overall_sd: Some(2.0_f64.sqrt()),
        overall_min: Some(1.0),
        overall_max: Some(5.0),
        between_n: 1,
        between_sd: None,
        between_min: Some(3.0),
        between_max: Some(3.0),
        within_n: 2,
        within_sd: Some(2.0_f64.sqrt()),
        within_min: Some(2.0),
        within_max: Some(4.0),
        mean_t: Some(2.0),
      }],
    });
    let value: Value = serde_json::from_str(&serialize_execution_result(&result).unwrap()).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["result_type"], "XtSumResult");
    assert_eq!(value["data"]["id_variable"], "firm");
    assert_eq!(value["data"]["rows"][0]["overall_n"], 2);
    assert_eq!(value["data"]["rows"][0]["between_n"], 1);
    assert_eq!(value["data"]["rows"][0]["within_n"], 2);
    assert_eq!(value["data"]["rows"][0]["between_sd"], Value::Null);
    assert_eq!(value["data"]["rows"][0]["mean_t"], 2.0);
  }

  #[test]
  fn xtdes_json_envelope_preserves_key_types_patterns_and_empty_fields() {
    let result = ExecutionResult::XtDes(tabdat_domain::XtDesResult {
      id_variable: "firm".into(),
      time_variable: "year".into(),
      observation_count: 3,
      panel_count: 2,
      panel_min: Some(CellValue::Text("A".to_owned())),
      panel_max: Some(CellValue::Text("B".to_owned())),
      period_count: 2,
      time_min: Some(CellValue::SignedInteger(2000)),
      time_max: Some(CellValue::SignedInteger(2002)),
      duplicate_key_pairs: 1,
      extra_pair_observations: 1,
      missing_panel_periods: 1,
      balanced: Some(false),
      observations_per_panel: tabdat_domain::XtDesCountDistribution {
        minimum: Some(1),
        p5: Some(1.05),
        p25: Some(1.25),
        p50: Some(1.5),
        p75: Some(1.75),
        p95: Some(1.95),
        maximum: Some(2),
      },
      periods_per_panel: tabdat_domain::XtDesCountDistribution {
        minimum: Some(1),
        p5: Some(1.0),
        p25: Some(1.0),
        p50: Some(1.0),
        p75: Some(1.0),
        p95: Some(1.0),
        maximum: Some(1),
      },
      time_values: vec![
        CellValue::SignedInteger(2000),
        CellValue::SignedInteger(2002),
      ],
      distinct_pattern_count: 2,
      requested_patterns: 9,
      omitted_pattern_count: 0,
      patterns: vec![tabdat_domain::XtDesPatternRow {
        counts_by_period: vec![2, 0],
        panel_count: 1,
        percent: 50.0,
        cumulative_percent: 50.0,
        periods_observed: 1,
        observations_per_panel: 2,
      }],
    });
    let value: Value = serde_json::from_str(&serialize_execution_result(&result).unwrap()).unwrap();
    assert_eq!(value["result_type"], "XtDesResult");
    assert_eq!(value["data"]["time_values"], json!([2000, 2002]));
    assert_eq!(value["data"]["balanced"], false);
    assert_eq!(
      value["data"]["patterns"][0]["counts_by_period"],
      json!([2, 0])
    );
    assert_eq!(value["data"]["time_min"], 2000);
    assert_eq!(value["data"]["panel_min"], "A");
    assert_eq!(value["data"]["periods_per_panel"]["p50"], 1.0);
  }

  #[test]
  fn unbalanced_random_effects_gls_uses_its_own_type_and_retained_count_metadata() {
    let sizes = [1, 2, 3, 4, 5, 3, 2, 4];
    let mut rows = Vec::new();
    let mut groups = Vec::new();
    for (unit, &size) in sizes.iter().enumerate() {
      let id = unit + 1;
      for time in 0..size {
        let x = 0.3 * id as f64 + 0.2 * time as f64 + 0.07 * ((id * time + 2) % 5) as f64;
        let z = 0.13 * (time * time) as f64 + 0.03 * ((id + 2 * time) % 4) as f64;
        let y = 1.0 + 0.7 * x - 0.3 * z
          + 0.3 * ((id * id + 1) % 5) as f64
          + 0.11 * ((id * time + 3) % 7) as f64;
        rows.push((y, x, z));
        groups.push(id.to_string());
      }
    }
    let n = rows.len();
    let problem = tabdat_stats::EstimationProblem::new(
      "y",
      vec!["x".into(), "z".into()],
      rows.iter().map(|row| row.0).collect(),
      rows.iter().map(|row| vec![row.1, row.2]).collect(),
    )
    .unwrap()
    .with_sample(
      tabdat_stats::EstimationSample::new((0..n).collect(), n, 0, None, Some(groups)).unwrap(),
    );
    let result = tabdat_stats::fit_random_effects_unbalanced(&problem, "id").unwrap();
    let state = tabdat_domain::RandomEffectsState {
      time_variable: "time".into(),
      entity_data_type: "BIGINT".into(),
      result,
      unit_predictions: Vec::new(),
      hausman_problem: None,
    };
    let result = ExecutionResult::RandomEffects(Box::new(state));
    let envelope: Value =
      serde_json::from_str(&serialize_execution_result(&result).unwrap()).unwrap();
    assert_eq!(envelope["result_type"], "UnbalancedRandomEffectsGlsResult");
    let data = &envelope["data"];
    assert_eq!(data["variance_component_method"], "unbalanced_swamy_arora");
    assert_eq!(data["balanced"], false);
    assert_eq!(data["group_size"], Value::Null);
    assert_eq!(data["minimum_group_size"], 1);
    assert_eq!(data["maximum_group_size"], 5);
    assert_eq!(data["theta"], Value::Null);
    assert_eq!(data["theta_at_minimum_group_size"], data["theta_min"]);
    assert!(data["theta_min"].as_f64().unwrap() <= data["theta_max"].as_f64().unwrap());
  }

  #[test]
  fn expression_results_encode_owned_metadata_without_affected_or_overflow_counts() {
    let dataset = DatasetInfo {
      source: std::path::PathBuf::from("source\t目录.csv"),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "new\n".to_owned(),
        data_type: "DECIMAL(38,0)".to_owned(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    for (result, result_type) in [
      (
        ExecutionResult::Generate(tabdat_domain::GenerateResult {
          dataset: dataset.clone(),
        }),
        "GenerateResult",
      ),
      (
        ExecutionResult::Replace(tabdat_domain::ReplaceResult {
          dataset: dataset.clone(),
        }),
        "ReplaceResult",
      ),
    ] {
      let serialized = serialize_execution_result(&result).unwrap();
      assert_eq!(serialized.lines().count(), 1);
      let value: Value = serde_json::from_str(&serialized).unwrap();
      assert_eq!(value["schema_version"], 1);
      assert_eq!(value["result_type"], result_type);
      assert_eq!(
        value["data"],
        json!({"dataset": dataset_info_data(&dataset)})
      );
    }
  }

  #[test]
  fn key_integrity_envelopes_preserve_owned_counts_names_and_do_not_admit_grouped_guards() {
    let variables = vec!["key\t列".into(), "key\t列".into()];
    let duplicates = ExecutionResult::Duplicates(tabdat_domain::DuplicatesResult {
      variables: variables.clone(),
      total_rows: u64::MAX,
      unique_groups: 1,
      duplicate_groups: 1,
      duplicate_rows: u64::MAX,
      extra_rows: u64::MAX - 1,
      max_copies: u64::MAX,
    });
    let isid = ExecutionResult::Isid(tabdat_domain::IsidResult {
      variables: variables.clone(),
      total_rows: u64::MAX,
      unique_groups: u64::MAX,
      missing_key_rows: 1,
      missok: true,
    });
    for (result, expected) in [
      (
        duplicates,
        json!({"schema_version":1,"result_type":"DuplicatesResult","data":{"variables":variables,"total_rows":u64::MAX,"unique_groups":1,"duplicate_groups":1,"duplicate_rows":u64::MAX,"extra_rows":u64::MAX-1,"max_copies":u64::MAX}}),
      ),
      (
        isid,
        json!({"schema_version":1,"result_type":"IsidResult","data":{"variables":variables,"total_rows":u64::MAX,"unique_groups":u64::MAX,"missing_key_rows":1,"missok":true}}),
      ),
    ] {
      let text = serialize_execution_result(&result).unwrap();
      assert_eq!(text.lines().count(), 1);
      assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), expected);
    }
    for source in [
      "duplicates",
      "duplicates report x x",
      "isid x",
      "isid x y, missok",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
    for source in ["by g: duplicates x", "by g: isid x"] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(!supports_batch_command(&command));
      assert!(!supports_script_command(&command));
    }
  }

  #[test]
  fn conditional_summary_admission_allows_only_bare_detail_and_not_grouped_queries() {
    assert!(tabdat_language::parse_command("summarize x if x > 0,").is_err());
    for source in [
      "summarize x if g == 'A'",
      "summarize if g == null",
      "summarize x, detail",
      "summarize x if g == 'A', detail",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
    for source in [
      "summarize x, detail detail",
      "summarize x if g == 'A', detail(x)",
      "summarize x if x > 0, limit=2",
      "by g: summarize x, detail",
      "by g: summarize x if x > 0",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(!supports_batch_command(&command));
      assert!(!supports_script_command(&command));
    }
  }

  #[test]
  fn projection_and_row_filter_commands_share_owned_dataset_envelopes() {
    let dataset = DatasetInfo {
      source: std::path::PathBuf::from("source\t目录.parquet"),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "wide\n".to_owned(),
        data_type: "DECIMAL(38,0)".to_owned(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    for (result, result_type) in [
      (
        ExecutionResult::Keep(tabdat_domain::KeepResult {
          dataset: dataset.clone(),
        }),
        "KeepResult",
      ),
      (
        ExecutionResult::Drop(tabdat_domain::DropResult {
          dataset: dataset.clone(),
        }),
        "DropResult",
      ),
      (
        ExecutionResult::Select(tabdat_domain::SelectResult {
          dataset: dataset.clone(),
        }),
        "SelectResult",
      ),
    ] {
      let serialized = serialize_execution_result(&result).unwrap();
      assert_eq!(serialized.lines().count(), 1);
      let value: Value = serde_json::from_str(&serialized).unwrap();
      assert_eq!(value["schema_version"], 1);
      assert_eq!(value["result_type"], result_type);
      assert_eq!(
        value["data"],
        json!({"dataset": dataset_info_data(&dataset)})
      );
    }
    for source in [
      "keep x",
      "drop x",
      "select x x",
      "keep if x > 0",
      "drop if x == null",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
    for source in ["by g: keep if x > 0", "by g: drop if x == null"] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(!supports_batch_command(&command));
      assert!(!supports_script_command(&command));
    }
  }

  #[test]
  fn ordering_results_encode_owned_metadata_without_inventing_keys_or_counts() {
    let dataset = DatasetInfo {
      source: std::path::PathBuf::from("source\t目录.csv"),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "sort\n".to_owned(),
        data_type: "DECIMAL(38,0)".to_owned(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    for (result, tag) in [
      (
        ExecutionResult::Sort(tabdat_domain::SortResult {
          dataset: dataset.clone(),
        }),
        "SortResult",
      ),
      (
        ExecutionResult::Gsort(tabdat_domain::GsortResult {
          dataset: dataset.clone(),
        }),
        "GsortResult",
      ),
    ] {
      let serialized = serialize_execution_result(&result).unwrap();
      assert_eq!(serialized.lines().count(), 1);
      let value: Value = serde_json::from_str(&serialized).unwrap();
      assert_eq!(value["schema_version"], 1);
      assert_eq!(value["result_type"], tag);
      assert_eq!(
        value["data"],
        json!({"dataset": dataset_info_data(&dataset)})
      );
    }
    for source in ["sort x x", "gsort -x +y", "gsort `-x`"] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
    let command = tabdat_language::parse_command("by x: sort y").unwrap();
    assert!(!supports_batch_command(&command));
    assert!(!supports_script_command(&command));
  }

  #[test]
  fn rename_result_encodes_only_owned_post_operation_metadata() {
    let dataset = DatasetInfo {
      source: std::path::PathBuf::from("source\t目录.csv"),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "renamed\n".to_owned(),
        data_type: "DECIMAL(38,0)".to_owned(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    let result = ExecutionResult::Rename(tabdat_domain::RenameResult {
      dataset: dataset.clone(),
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["result_type"], "RenameResult");
    assert_eq!(
      value["data"],
      json!({"dataset": dataset_info_data(&dataset)})
    );
    let command = tabdat_language::parse_command("rename old new").unwrap();
    assert!(supports_batch_command(&command));
    assert!(supports_script_command(&command));
  }

  #[test]
  fn grouped_tables_encode_owned_scalars_with_bounded_count_and_mean_admission() {
    let result = ExecutionResult::By(tabdat_domain::ByResult {
      headers: vec!["group\t列".into(), "Count".into()],
      rows: vec![
        vec![
          CellValue::Text("".into()),
          CellValue::UnsignedInteger(u128::from(u64::MAX)),
        ],
        vec![CellValue::Null, CellValue::SignedInteger(1)],
      ],
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(
      value,
      json!({"schema_version":1,"result_type":"ByResult","data":{"headers":["group\t列","Count"],"rows":[["",u64::MAX],[null,1]]}})
    );
    for source in [
      "by group: count",
      "by group other: count",
      "by group: summarize x",
      "by group other: summarize",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
    for source in [
      "by group: summarize x, detail",
      "by group: summarize x if x > 0",
      "by group: tabulate x",
      "by group: sort x",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(!supports_batch_command(&command));
      assert!(!supports_script_command(&command));
    }
  }

  #[test]
  fn nested_grouped_count_is_rejected_by_parser_and_raw_command_admission() {
    assert!(tabdat_language::parse_command("by group: by other: count").is_err());
    let command = Command::By {
      command: tabdat_domain::ByCommand {
        groups: vec!["group".into()],
        command: Box::new(Command::By {
          command: tabdat_domain::ByCommand {
            groups: vec!["other".into()],
            command: Box::new(Command::Count),
          },
        }),
      },
    };
    assert!(!supports_batch_command(&command));
    assert!(!supports_script_command(&command));
  }

  #[test]
  fn reshape_reports_owned_metadata_without_guessing_direction_or_changed_rows() {
    let dataset = DatasetInfo {
      source: "wide\t目录".into(),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "x\n".into(),
        data_type: "DECIMAL(38,4)".into(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    let result = ExecutionResult::Reshape(tabdat_domain::ReshapeResult {
      dataset: dataset.clone(),
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    assert_eq!(
      serde_json::from_str::<Value>(&serialized).unwrap(),
      json!({"schema_version":1,"result_type":"ReshapeResult","data":{"dataset":dataset_info_data(&dataset)}})
    );
    for source in [
      "reshape long x y, i(id) j(t)",
      "reshape wide x, i(id `group name`) j(t)",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
    let command = tabdat_language::parse_command("by id: reshape long x, i(id) j(t)").unwrap();
    assert!(!supports_batch_command(&command));
    assert!(!supports_script_command(&command));
  }

  #[test]
  fn append_result_preserves_owned_metadata_without_guessing_added_rows_or_sources() {
    let dataset = DatasetInfo {
      source: "primary\t目录".into(),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "x\n".into(),
        data_type: "BIGINT".into(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    let result = ExecutionResult::Append(tabdat_domain::AppendResult {
      dataset: dataset.clone(),
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(
      value,
      json!({"schema_version":1,"result_type":"AppendResult","data":{"dataset":dataset_info_data(&dataset)}})
    );
    let command = tabdat_language::parse_command("append followup").unwrap();
    assert!(supports_batch_command(&command));
    assert!(supports_script_command(&command));
  }

  #[test]
  fn join_result_preserves_owned_metadata_without_guessed_matching_diagnostics() {
    let dataset = DatasetInfo {
      source: "primary\t目录".into(),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "right\n".into(),
        data_type: "BIGINT".into(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    let result = ExecutionResult::Join(tabdat_domain::JoinResult {
      dataset: dataset.clone(),
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(
      value,
      json!({"schema_version":1,"result_type":"JoinResult","data":{"dataset":dataset_info_data(&dataset)}})
    );
    for source in [
      "join lookup on key",
      "join lookup on key year, how=left suffix(_lookup)",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
  }

  #[test]
  fn sql_creation_and_activation_report_owned_names_and_metadata() {
    let dataset = DatasetInfo {
      source: "cohort\t目录".into(),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "x\n".into(),
        data_type: "DECIMAL(38,4)".into(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    for (result, name) in [
      (
        ExecutionResult::SqlCreate(tabdat_domain::SqlCreateResult {
          table_name: "cohort\t目录".into(),
          dataset: dataset.clone(),
        }),
        "SqlCreateResult",
      ),
      (
        ExecutionResult::Activate(tabdat_domain::ActivateResult {
          table_name: "cohort\t目录".into(),
          dataset: dataset.clone(),
        }),
        "ActivateResult",
      ),
    ] {
      let serialized = serialize_execution_result(&result).unwrap();
      assert_eq!(serialized.lines().count(), 1);
      let value: Value = serde_json::from_str(&serialized).unwrap();
      assert_eq!(
        value,
        json!({"schema_version":1,"result_type":name,"data":{"table_name":"cohort\t目录","dataset":dataset_info_data(&dataset)}})
      );
    }
    for source in [
      "sql select 1",
      "sql with q as (select 1 as x) select x from q into cohort",
      "use cohort",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
  }

  #[test]
  fn category_coding_reports_owned_schema_without_dictionary_or_guessed_counts() {
    let dataset = DatasetInfo {
      source: "source\t目录.csv".into(),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "code\n".into(),
        data_type: "BIGINT".into(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    for (result, name) in [
      (
        ExecutionResult::Encode(tabdat_domain::EncodeResult {
          dataset: dataset.clone(),
        }),
        "EncodeResult",
      ),
      (
        ExecutionResult::Decode(tabdat_domain::DecodeResult {
          dataset: dataset.clone(),
        }),
        "DecodeResult",
      ),
    ] {
      let serialized = serialize_execution_result(&result).unwrap();
      assert_eq!(serialized.lines().count(), 1);
      let value: Value = serde_json::from_str(&serialized).unwrap();
      assert_eq!(
        value,
        json!({"schema_version":1,"result_type":name,"data":{"dataset":dataset_info_data(&dataset)}})
      );
    }
    for source in [
      "encode x, generate(code)",
      "encode x, generate(code) label(codes)",
      "decode code, generate(text)",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
  }

  #[test]
  fn label_results_preserve_owned_tagged_keys_order_and_absent_metadata() {
    use tabdat_domain::{LabelMetadata, LabelResult, LabelResultAction, LabelValue, ValueLabelSet};
    let metadata = LabelMetadata {
      variable_labels: vec![
        ("z\t列".into(), "Title\n\u{1b}".into()),
        ("a".into(), "A".into()),
      ],
      value_sets: vec![ValueLabelSet {
        name: "codes".into(),
        mappings: vec![
          (LabelValue::Integer(i64::MAX), "wide".into()),
          (
            LabelValue::Number("9007199254740993.001".into()),
            "exact".into(),
          ),
          (LabelValue::Text("1".into()), "text".into()),
          (LabelValue::Integer(i64::MIN), "negative".into()),
        ],
      }],
      attachments: vec![("z\t列".into(), "codes".into())],
    };
    for (action, spelling) in [
      (LabelResultAction::Variable, "variable"),
      (LabelResultAction::Define, "define"),
      (LabelResultAction::Values, "values"),
      (LabelResultAction::List, "list"),
      (LabelResultAction::Drop, "drop"),
    ] {
      let result = ExecutionResult::Label(LabelResult {
        action,
        message: "Done\n".into(),
        metadata: Some(metadata.clone()),
      });
      let serialized = serialize_execution_result(&result).unwrap();
      assert_eq!(serialized.lines().count(), 1);
      let value: Value = serde_json::from_str(&serialized).unwrap();
      assert_eq!(
        value,
        json!({"schema_version":1,"result_type":"LabelResult","data":{
          "action":spelling,"message":"Done\n","metadata":{
            "variable_labels":[["z\t列","Title\n\u{1b}"],["a","A"]],
            "value_sets":[{"name":"codes","mappings":[
              [{"kind":"integer","payload":i64::MAX},"wide"],
              [{"kind":"number","payload":"9007199254740993.001"},"exact"],
              [{"kind":"text","payload":"1"},"text"],
              [{"kind":"integer","payload":i64::MIN},"negative"]
            ]}],"attachments":[["z\t列","codes"]]
          }
        }})
      );
    }
    let result = ExecutionResult::Label(LabelResult {
      action: LabelResultAction::List,
      message: "Label dictionary".into(),
      metadata: None,
    });
    let value: Value = serde_json::from_str(&serialize_execution_result(&result).unwrap()).unwrap();
    assert_eq!(
      value["data"],
      json!({"action":"list","message":"Label dictionary","metadata":null})
    );
    for source in [
      "label variable x 'X'",
      "label define codes 1 'one'",
      "label values x codes",
      "label list codes",
      "label drop codes",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
  }

  #[test]
  fn recode_result_encodes_owned_metadata_without_rule_or_changed_cell_fields() {
    let dataset = DatasetInfo {
      source: std::path::PathBuf::from("source\t目录.csv"),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "recoded\n".to_owned(),
        data_type: "DECIMAL(38,0)".to_owned(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    let result = ExecutionResult::Recode(tabdat_domain::RecodeResult {
      dataset: dataset.clone(),
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["result_type"], "RecodeResult");
    assert_eq!(
      value["data"],
      json!({"dataset": dataset_info_data(&dataset)})
    );
    for source in [
      "recode x (1=2), replace",
      "recode x (missing=0), generate(flag)",
    ] {
      let command = tabdat_language::parse_command(source).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
  }

  #[test]
  fn persistence_json_encodes_requested_paths_and_owned_output_metadata() {
    let path = std::path::PathBuf::from("目录/out\t\".parquet");
    let dataset = DatasetInfo {
      source: path.clone(),
      row_count: u64::MAX,
      columns: vec![tabdat_domain::ColumnInfo {
        name: "wide\n".to_owned(),
        data_type: "DECIMAL(38,2)".to_owned(),
      }],
      execution_mode: ExecutionMode::Eager,
      lazy_engine: None,
    };
    for (result, result_type) in [
      (
        ExecutionResult::Save(tabdat_domain::SaveResult {
          path: path.clone(),
          dataset: dataset.clone(),
        }),
        "SaveResult",
      ),
      (
        ExecutionResult::Export(tabdat_domain::ExportResult {
          path: path.clone(),
          dataset: dataset.clone(),
        }),
        "ExportResult",
      ),
    ] {
      let serialized = serialize_execution_result(&result).unwrap();
      assert_eq!(serialized.lines().count(), 1);
      let value: Value = serde_json::from_str(&serialized).unwrap();
      assert_eq!(value["schema_version"], 1);
      assert_eq!(value["result_type"], result_type);
      assert_eq!(value["data"]["path"], "目录/out\t\".parquet");
      assert_eq!(value["data"]["dataset"], dataset_info_data(&dataset));
      assert_eq!(value["data"]["dataset"]["row_count"], u64::MAX);
    }
    for input in [
      "save out.parquet",
      "save out.parquet, replace",
      "export out.csv",
      "export out.csv, replace",
    ] {
      let command = tabdat_language::parse_command(input).unwrap();
      assert!(supports_batch_command(&command));
      assert!(supports_script_command(&command));
    }
  }

  #[test]
  fn describe_json_preserves_owned_metadata_with_existing_placeholder_policy() {
    let result = ExecutionResult::Describe(tabdat_domain::DescribeResult {
      dataset: DatasetInfo {
        source: std::path::PathBuf::from("目录/source\t\".parquet"),
        row_count: u64::MAX,
        columns: vec![
          tabdat_domain::ColumnInfo {
            name: "é\t\"\n".to_owned(),
            data_type: "DECIMAL(38,2)".to_owned(),
          },
          tabdat_domain::ColumnInfo {
            name: "wide".to_owned(),
            data_type: "UHUGEINT".to_owned(),
          },
        ],
        execution_mode: ExecutionMode::Eager,
        lazy_engine: None,
      },
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["result_type"], "DescribeResult");
    assert_eq!(
      value["data"]["dataset"],
      json!({
        "path": "目录/source\t\".parquet", "row_count": u64::MAX,
        "columns": [{"name": "é\t\"\n", "data_type": "DECIMAL(38,2)"}, {"name": "wide", "data_type": "UHUGEINT"}],
        "execution_mode": "eager", "lazy_engine": null,
        "label_metadata": null, "panel_metadata": null,
      })
    );
    assert!(supports_batch_command(&Command::Describe));
    assert!(supports_script_command(&Command::Describe));
  }

  #[test]
  fn owned_tables_encode_cells_without_reinterpreting_vif_labels() {
    let result = ExecutionResult::Table(tabdat_domain::TableResult {
      headers: vec!["Variable\n".to_owned(), "VIF".to_owned()],
      rows: vec![
        vec![
          CellValue::Text("mean_vif".to_owned()),
          CellValue::Float(0.0),
        ],
        vec![
          CellValue::Text("mean_vif".to_owned()),
          CellValue::Float(f64::INFINITY),
        ],
        vec![CellValue::Text("label\t\"\n".to_owned()), CellValue::Null],
        vec![
          CellValue::Float(f64::NAN),
          CellValue::Float(f64::NEG_INFINITY),
        ],
        vec![
          CellValue::SignedInteger(i128::MAX),
          CellValue::Decimal {
            width: 38,
            scale: 2,
            value: -1,
          },
        ],
      ],
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["result_type"], "TableResult");
    assert_eq!(value["data"]["headers"], json!(["Variable\n", "VIF"]));
    assert_eq!(
      value["data"]["rows"],
      json!([
        ["mean_vif", 0.0],
        ["mean_vif", null],
        ["label\t\"\n", null],
        [null, null],
        [i128::MAX, "-0.01"],
      ])
    );
    for input in ["estat residuals", "by x: summarize x, detail"] {
      let command = tabdat_language::parse_command(input).unwrap();
      assert!(!supports_batch_command(&command));
      assert!(!supports_script_command(&command));
    }
    let command = tabdat_language::parse_command("estat vif").unwrap();
    assert!(supports_batch_command(&command));
    assert!(supports_script_command(&command));
  }

  #[test]
  fn codebook_json_uses_existing_scalar_policy_without_loss_of_owned_labels_or_counts() {
    let row = |variable: &str, data_type: &str, examples| tabdat_domain::CodebookRow {
      variable: variable.to_owned(),
      data_type: data_type.to_owned(),
      nonmissing: u64::MAX,
      missing: 0,
      distinct: u64::MAX,
      examples,
    };
    let result = ExecutionResult::Codebook(CodebookResult {
      rows: vec![
        row(
          "signed",
          "HUGEINT",
          vec![
            CellValue::SignedInteger(i128::MIN),
            CellValue::SignedInteger(i128::MAX),
          ],
        ),
        row(
          "unsigned",
          "UHUGEINT",
          vec![CellValue::UnsignedInteger(u128::MAX)],
        ),
        row(
          "decimal",
          "DECIMAL(38,2)",
          vec![CellValue::Decimal {
            width: 38,
            scale: 2,
            value: -1,
          }],
        ),
        row("blob", "BLOB", vec![CellValue::Bytes(vec![0, 255])]),
        row(
          "label\t\"\n",
          "VARCHAR",
          vec![CellValue::Text("text\t\"\n".to_owned())],
        ),
        row(
          "bool",
          "BOOLEAN",
          vec![CellValue::Boolean(true), CellValue::Boolean(false)],
        ),
        row(
          "nonfinite",
          "DOUBLE",
          vec![
            CellValue::Float(f64::NAN),
            CellValue::Float(f64::INFINITY),
            CellValue::Float(f64::NEG_INFINITY),
          ],
        ),
      ],
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let value: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(value["result_type"], "CodebookResult");
    let rows = value["data"]["rows"].as_array().unwrap();
    assert!(
      rows
        .iter()
        .all(|row| row["nonmissing"] == u64::MAX && row["distinct"] == u64::MAX)
    );
    for (index, expected) in [
      json!([i128::MIN, i128::MAX]),
      json!([u128::MAX]),
      json!(["-0.01"]),
      json!(["base64:AP8="]),
      json!(["text\t\"\n"]),
      json!([true, false]),
      json!([null, null, null]),
    ]
    .iter()
    .enumerate()
    {
      assert_eq!(rows[index]["examples"], *expected);
    }
    assert_eq!(rows[4]["variable"], "label\t\"\n");
    let empty = ExecutionResult::Codebook(CodebookResult { rows: vec![] });
    let value: Value = serde_json::from_str(&serialize_execution_result(&empty).unwrap()).unwrap();
    assert_eq!(value["data"]["rows"], json!([]));
  }

  #[test]
  fn missing_json_preserves_large_counts_labels_null_percent_and_empty_rows() {
    let result = ExecutionResult::Missing(MissingResult {
      rows: vec![tabdat_domain::MissingRow {
        variable: "label\t\"\n".to_owned(),
        data_type: "DECIMAL(38,2)".to_owned(),
        total: u64::MAX,
        missing: 1,
        nonmissing: u64::MAX - 1,
        missing_percent: f64::NAN,
      }],
    });
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let envelope: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(
      envelope,
      json!({"schema_version": 1, "result_type": "MissingResult", "data": {
        "missing_definition": "sql_null", "rows": [{"variable": "label\t\"\n", "data_type": "DECIMAL(38,2)",
        "total": u64::MAX, "missing": 1, "nonmissing": u64::MAX - 1, "missing_percent": null}]
      }})
    );
    let empty = ExecutionResult::Missing(MissingResult { rows: vec![] });
    let envelope: Value =
      serde_json::from_str(&serialize_execution_result(&empty).unwrap()).unwrap();
    assert_eq!(
      envelope["data"],
      json!({"missing_definition": "sql_null", "rows": []})
    );
  }

  #[test]
  fn robust_projected_ar_json_names_covariance_and_closed_projection() {
    let result = ExecutionResult::RobustProjectedAndersonRubinConfidenceSet(
      tabdat_stats::RobustProjectedArConfidenceSet {
        coefficient: "x1".into(),
        nuisance_endogenous: vec!["x2".into()],
        excluded_instruments: vec!["z1".into(), "z2".into()],
        confidence_level: 95.0,
        observation_count: 48,
        auxiliary_parameter_count: 4,
        auxiliary_residual_df: 44,
        covariance_type: tabdat_domain::CovarianceType::RobustHc1,
        covariance_correction: 48.0 / 44.0,
        cluster_group_count: None,
        degrees_of_freedom: 2,
        critical_chi_square: 5.99146454710798,
        shape: tabdat_stats::ArConfidenceSetShape::Bounded,
        intervals: vec![tabdat_stats::ArConfidenceInterval {
          lower: Some(0.789041366121279),
          upper: Some(1.65982451868902),
        }],
        closure_conservative: true,
        all_real_conservative_fallback: false,
      },
    );
    let envelope: Value =
      serde_json::from_str(&serialize_execution_result(&result).unwrap()).unwrap();
    assert_eq!(
      envelope["result_type"],
      "RobustProjectedAndersonRubinConfidenceSet"
    );
    assert_eq!(
      envelope["data"]["test"],
      "anderson_rubin_projected_scalar_robust_confidence_set"
    );
    assert_eq!(envelope["data"]["covariance"], "robust_hc1");
    assert_eq!(
      envelope["data"]["reference_distribution"],
      "asymptotic_chi_square"
    );
    assert_eq!(
      envelope["data"]["coverage"],
      "at_least_confidence_level_by_closed_projection"
    );
    assert_eq!(
      envelope["data"]["projection"],
      "closed_conservative_envelope"
    );
    assert_eq!(envelope["data"]["closure_conservative"], true);
    assert_eq!(envelope["data"]["all_real_conservative_fallback"], false);
    assert_eq!(envelope["data"]["nuisance_endogenous"], json!(["x2"]));
    assert!(envelope["data"].get("covariance_type").is_none());
  }

  #[test]
  fn ttest_json_boundary_preserves_labels_zero_and_null_policies() {
    let group = TtestGroupStats {
      name: "label\tline\n\"quoted\"".to_owned(),
      observations: 3,
      mean: f64::NAN,
      standard_error: 0.0,
      standard_deviation: f64::INFINITY,
      ci_lower: f64::NEG_INFINITY,
      ci_upper: 2.0,
    };
    // Synthetic owned values exercise the encoder, not a fitted inference case.
    let result = ExecutionResult::Ttest(Box::new(TtestResult {
      varname1: "x".to_owned(),
      varname2: None,
      by_variable: Some("grp".to_owned()),
      is_paired: false,
      is_welch: false,
      null_value: 0.0,
      group1_stats: group.clone(),
      group2_stats: Some(TtestGroupStats {
        name: "B".to_owned(),
        ..group.clone()
      }),
      combined_stats: Some(TtestGroupStats {
        name: "combined".to_owned(),
        observations: 6,
        ..group.clone()
      }),
      difference_stats: TtestGroupStats {
        name: "diff".to_owned(),
        observations: 4,
        ..group
      },
      t_statistic: f64::INFINITY,
      degrees_of_freedom: 4.0,
      p_left: 0.0,
      p_two: f64::INFINITY,
      p_right: f64::NAN,
    }));
    let serialized = serialize_execution_result(&result).unwrap();
    assert_eq!(serialized.lines().count(), 1);
    let envelope: Value = serde_json::from_str(&serialized).unwrap();
    assert_eq!(envelope["result_type"], "TtestResult");
    let data = &envelope["data"];
    assert_eq!(
      data["group1_stats"],
      json!({
        "name": "label\tline\n\"quoted\"", "count": 3, "mean": null,
        "standard_error": 0.0, "standard_deviation": null, "ci_lower": null, "ci_upper": 2.0,
      })
    );
    assert_eq!(data["combined_stats"]["count"], 6);
    assert!(data["difference_stats"]["count"].is_null());
    assert_eq!(data["null_value"], 0.0);
    assert_eq!(data["p_left"], 0.0);
    assert!(data["p_two"].is_null());
    assert!(data["p_right"].is_null());
    assert!(data["t_statistic"].is_null());
    assert_eq!(data["degrees_of_freedom"], 4.0);
  }

  #[test]
  fn tabulate_serialization_preserves_owned_labels_scalar_policies_and_empty_rows() {
    let result = ExecutionResult::Tabulate(tabdat_domain::TabulateResult {
      headers: vec![
        "label\tcategory".to_owned(),
        "Count".to_owned(),
        "Percent".to_owned(),
      ],
      rows: vec![
        vec![
          CellValue::Text("label\n\"quoted\"".to_owned()),
          CellValue::SignedInteger(i128::MAX),
          CellValue::Float(50.0),
        ],
        vec![
          CellValue::Null,
          CellValue::SignedInteger(1),
          CellValue::Float(f64::NAN),
        ],
      ],
    });
    let envelope: Value =
      serde_json::from_str(&serialize_execution_result(&result).unwrap()).unwrap();
    assert_eq!(
      envelope,
      json!({"schema_version": 1, "result_type": "TabulateResult", "data": {
        "headers": ["label\tcategory", "Count", "Percent"], "rows": [["label\n\"quoted\"", i128::MAX, 50.0], [null, 1, null]]
      }})
    );
    let empty = ExecutionResult::Tabulate(tabdat_domain::TabulateResult {
      headers: vec!["cat".to_owned(), "Count".to_owned(), "Percent".to_owned()],
      rows: vec![],
    });
    let envelope: Value =
      serde_json::from_str(&serialize_execution_result(&empty).unwrap()).unwrap();
    assert_eq!(
      envelope["data"],
      json!({"headers": ["cat", "Count", "Percent"], "rows": []})
    );
  }

  #[test]
  fn summary_serialization_preserves_order_precision_and_null_policies() {
    use tabdat_domain::SummaryRow;
    let large = SummaryRow {
      variable: "large".to_owned(),
      count: u64::MAX,
      mean: None,
      std_dev: None,
      minimum: Some(CellValue::SignedInteger(i128::MIN)),
      maximum: Some(CellValue::UnsignedInteger(u128::MAX)),
    };
    let result = ExecutionResult::Summarize(SummarizeResult {
      rows: vec![
        large.clone(),
        SummaryRow {
          variable: "empty".to_owned(),
          count: 0,
          mean: None,
          std_dev: None,
          minimum: None,
          maximum: None,
        },
        SummaryRow {
          variable: "decimal".to_owned(),
          count: 1,
          mean: Some(0.01),
          std_dev: None,
          minimum: Some(CellValue::Decimal {
            width: 38,
            scale: 2,
            value: 1,
          }),
          maximum: Some(CellValue::Decimal {
            width: 38,
            scale: 2,
            value: 1,
          }),
        },
        SummaryRow {
          variable: "nonfinite".to_owned(),
          count: 2,
          mean: Some(f64::INFINITY),
          std_dev: Some(f64::NAN),
          minimum: Some(CellValue::Float(f64::NEG_INFINITY)),
          maximum: Some(CellValue::Float(f64::INFINITY)),
        },
        large,
      ],
    });
    let envelope: Value =
      serde_json::from_str(&serialize_execution_result(&result).unwrap()).unwrap();
    assert_eq!(envelope["schema_version"], 1);
    assert_eq!(envelope["result_type"], "SummarizeResult");
    let rows = envelope["data"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0], rows[4]);
    assert_eq!(rows[0]["count"], json!(u64::MAX));
    assert_eq!(rows[0]["minimum"], json!(i128::MIN));
    assert_eq!(rows[0]["maximum"], json!(u128::MAX));
    assert_eq!(
      rows[1],
      json!({"variable": "empty", "count": 0, "mean": null, "std_dev": null, "minimum": null, "maximum": null})
    );
    assert_eq!(
      rows[2],
      json!({"variable": "decimal", "count": 1, "mean": 0.01, "std_dev": null, "minimum": "0.01", "maximum": "0.01"})
    );
    assert_eq!(
      rows[3],
      json!({"variable": "nonfinite", "count": 2, "mean": null, "std_dev": null, "minimum": null, "maximum": null})
    );
  }

  #[test]
  fn preview_serialization_preserves_cell_conversion_policies() {
    let result = ExecutionResult::Head(PreviewResult {
      columns: vec![
        "null".to_owned(),
        "boolean".to_owned(),
        "signed".to_owned(),
        "unsigned".to_owned(),
        "finite".to_owned(),
        "nan".to_owned(),
        "positive_infinity".to_owned(),
        "negative_infinity".to_owned(),
        "decimal".to_owned(),
        "small_decimal".to_owned(),
        "zero_decimal".to_owned(),
        "text".to_owned(),
        "bytes".to_owned(),
        "empty_bytes".to_owned(),
      ],
      rows: vec![vec![
        CellValue::Null,
        CellValue::Boolean(true),
        CellValue::SignedInteger(i128::MIN),
        CellValue::UnsignedInteger(u128::MAX),
        CellValue::Float(1.25),
        CellValue::Float(f64::NAN),
        CellValue::Float(f64::INFINITY),
        CellValue::Float(f64::NEG_INFINITY),
        CellValue::Decimal {
          width: 8,
          scale: 2,
          value: -120,
        },
        CellValue::Decimal {
          width: 5,
          scale: 3,
          value: 7,
        },
        CellValue::Decimal {
          width: 3,
          scale: 0,
          value: 0,
        },
        CellValue::Text("λ".to_owned()),
        CellValue::Bytes(vec![0xff, 0x00]),
        CellValue::Bytes(Vec::new()),
      ]],
    });

    let serialized = serialize_execution_result(&result).expect("preview is supported");
    let envelope: Value = serde_json::from_str(&serialized).expect("valid JSON");

    assert_eq!(envelope["schema_version"], 1);
    assert_eq!(envelope["result_type"], "PreviewResult");
    assert_eq!(envelope["data"]["columns"][0], "null");
    let row = &envelope["data"]["rows"][0];
    assert_eq!(row[0], Value::Null);
    assert_eq!(row[1], true);
    assert_eq!(
      row[2].as_number().unwrap().to_string(),
      i128::MIN.to_string()
    );
    assert_eq!(
      row[3].as_number().unwrap().to_string(),
      u128::MAX.to_string()
    );
    assert_eq!(row[4], 1.25);
    assert_eq!(row[5], Value::Null);
    assert_eq!(row[6], Value::Null);
    assert_eq!(row[7], Value::Null);
    assert_eq!(row[8], "-1.20");
    assert_eq!(row[9], "0.007");
    assert_eq!(row[10], "0");
    assert_eq!(row[11], "λ");
    assert_eq!(row[12], "base64:/wA=");
    assert_eq!(row[13], "base64:");
    assert!(!serialized.contains("NaN"));
    assert!(!serialized.contains("Infinity"));
  }

  #[test]
  fn tail_and_empty_previews_use_the_same_result_envelope() {
    let result = ExecutionResult::Tail(PreviewResult {
      columns: vec!["x".to_owned()],
      rows: Vec::new(),
    });

    let serialized = serialize_execution_result(&result).expect("tail preview is supported");
    let envelope: Value = serde_json::from_str(&serialized).expect("valid JSON");

    assert_eq!(envelope["result_type"], "PreviewResult");
    assert_eq!(envelope["data"], json!({"columns": ["x"], "rows": []}));
  }
}

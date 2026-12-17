//! Foundational statistical contracts, estimation samples, and pure baseline inference.
//!
//! This crate provides backend-independent statistical problem definitions, explicit
//! sample provenance tracking, parameter estimates, covariance matrices, post-estimation
//! state, and numerical least squares fitting without any runtime backend (DuckDB, C FFI)
//! dependencies.

#![forbid(unsafe_code)]

mod bayes_mcmc;
pub use bayes_mcmc::{
  BAYES_MCMC_RNG, BayesContrast, BayesMcmcEstimate, BayesMcmcMetrics, BayesMcmcOptions,
  BayesMcmcResult, BayesPrior, BayesSurDesign, BayesianPrediction, NamedBayesPrior,
  fit_bayes_gaussian, fit_bayes_logit, fit_bayes_sur, posterior_chain_acf,
};
mod bayesian_ridge;
pub use bayesian_ridge::{BayesianRidgeResult, PosteriorSlope, fit_bayesian_ridge};
mod between_effects;
mod binary;
mod treatment_panel;
pub use treatment_panel::{
  TREATMENT_PANEL_MAX_CONTROLS, TREATMENT_PANEL_MAX_ROWS, TreatmentObservation, TreatmentPanel,
};
mod eiv_logit;
pub use eiv_logit::{EivLogitResult, eiv_logit_prediction, fit_eiv_logit};
mod drdid;
pub use drdid::{DrDidBootstrap, DrDidEstimator, DrDidOverlap, DrDidResult, fit_drdid};
mod did;
pub use did::{DidCell, DidCoefficient, DidResult, fit_did};
mod panel_logit;
pub use panel_logit::{
  PANEL_LOGIT_MAX_PREDICTORS, PANEL_LOGIT_MAX_ROWS, PanelLogitResult, fit_panel_logit,
};
mod panel_means;
pub use between_effects::{BetweenEffectsResult, fit_between_effects};
pub use panel_means::PanelUnitMean;
mod bootstrap;
mod choice_prediction;
mod clad;
mod cluster_gmm;
pub use choice_prediction::{ConditionalChoiceInference, MultinomialInference};
mod conditional_logit;
mod conditional_poisson;
mod conditional_subsets;
mod dml;
mod pcg_permutation;
mod penalized;
mod regularized;
mod regularized_cv;
pub use regularized::{RegularizedEstimator, RegularizedResult, fit_regularized};
pub use regularized_cv::{CvCandidate, CvEstimator, RegularizedCvResult, fit_regularized_cv};
mod shuffled_folds;
pub use dml::{DmlFold, DmlOptions, DmlResult, fit_linear_dml};
mod difference_gmm;
pub use conditional_poisson::{
  ConditionalPoissonEffect, ConditionalPoissonOptions, ConditionalPoissonResult,
  fit_conditional_poisson,
};
mod competing_incidence;
mod count_goodness_of_fit;
mod count_probabilities;
mod count_residuals;
mod cox;
mod ph_inference;
pub use ph_inference::{HazardContrast, PhInference};
mod hazard_ratio;
pub use hazard_ratio::{HazardRatio, hazard_ratios};
mod survival;
pub use survival::{
  ExitKind, MAX_SURVIVAL_TEST_GROUPS, RankInterval, SubjectDistribution, SurvivalDescription,
  SurvivalInterval, SurvivalStep, SurvivalTest, SurvivalTestMethod, SurvivalTimeSummary,
  describe_survival, survival_table, survival_test, survival_time_summary,
};
pub mod diagnostics;
mod distributions;
mod kernel_density;
pub use kernel_density::{KernelDensityPoint, KernelDensityResult, epanechnikov_density};
pub mod error;
pub mod estimates;
mod exponential_bootstrap;
pub use exponential_bootstrap::{
  ExponentialBootstrapDraw, ExponentialExpectedTimeBootstrap, ExponentialExpectedTimeFit,
  MAX_EXPONENTIAL_BOOTSTRAP_ROWS, bootstrap_exponential_expected_time,
};
mod fixed_effects;
mod gamma_poisson;
mod hausman_taylor;
pub use gamma_poisson::{GammaPoissonOptions, GammaPoissonResult, fit_gamma_poisson};
mod gamma_poisson_bootstrap;
pub use gamma_poisson_bootstrap::{GammaPoissonBootstrapResult, bootstrap_gamma_poisson_clustered};
mod gaussian_gee;
pub use gaussian_gee::{
  GaussianGeeCorrelation, GaussianGeeInference, GaussianGeeOptions, GaussianGeeResult,
  GaussianLogGeeResult, GeeCovariance, fit_gaussian_gee, fit_gaussian_log_gee,
};
mod exchangeable_gaussian_gee_bootstrap;
pub use exchangeable_gaussian_gee_bootstrap::{
  ExchangeableGaussianGeeBootstrapResult, bootstrap_exchangeable_gaussian_gee,
};
mod timed_gaussian_gee;
pub use timed_gaussian_gee::{
  Ar1GaussianGeeBootstrapResult, Ar1GaussianGeeResult, PooledPivotAttempt, PooledPivotDiagnostics,
  PooledPivotPoint, PooledPivotStabilityResult, TimedGaussianGeeResult,
  UnstructuredGaussianGeeOptions, UnstructuredGaussianGeeResult, bootstrap_ar1_gaussian_gee,
  diagnose_pooled_pivot_gee, fit_ar1_gaussian_gee, fit_pooled_pivot_gaussian_gee,
  fit_unstructured_gaussian_gee,
};
mod poisson_gee;
pub use poisson_gee::{PoissonGeeInference, PoissonGeeOptions, PoissonGeeResult, fit_poisson_gee};
mod bayesian_sur;
mod conditional_poisson_bootstrap;
pub use bayesian_sur::{
  BAYESIAN_SUR_PRIOR_PRECISION_DF, BayesianSurOptions, BayesianSurRow, sample_bayesian_sur,
};
mod gaussian_diagnostics;
mod gaussian_imputation;
pub use gaussian_diagnostics::{
  GAUSSIAN_DIAGNOSTIC_CHAIN_COUNT, GAUSSIAN_DIAGNOSTIC_PARAMETERS, GaussianDiagnosticMetrics,
  GaussianImputationDiagnostics,
};
mod imputation_pool;
pub use imputation_pool::{
  ImputationD1Reference, ImputationD1Test, ImputationFitMoments, PooledImputationMoments,
  pool_imputation_moments,
};
mod gaussian_mle;
pub use gaussian_imputation::{
  GAUSSIAN_IMPUTATION_RNG, GaussianImputationOptions, GaussianImputations,
  MAX_GAUSSIAN_IMPUTATION_ROWS, MAX_GAUSSIAN_IMPUTATION_SWEEP_OPTION, MAX_GAUSSIAN_IMPUTATIONS,
  impute_joint_gaussian, impute_joint_gaussian_with_diagnostics,
};
pub mod condition;
mod control_function;
pub use control_function::{
  ControlFunctionCovariance, ControlFunctionResult, fit_control_function,
};
pub mod correlation;
mod exponential;
pub use exponential::{
  ExponentialPredictionKind, ExponentialResult, MAX_EXPONENTIAL_OBSERVATIONS,
  MAX_EXPONENTIAL_PARAMETERS, MAX_EXPONENTIAL_WORK, exponential_predict_row, fit_exponential,
  fit_exponential_gamma, fit_exponential_inverse_gaussian,
};
mod gompertz;
mod heckman;
mod heckman_ml;
pub mod hettest;
pub mod iv;
mod iv_probit;
pub use iv_probit::{IvProbitCovariance, IvProbitResult, IvProbitTest, fit_iv_probit};
mod iv_confidence;
mod iv_endogenous;
mod iv_overid;
mod iv_overid_score;
pub mod least_squares;
mod linear_prediction;
mod local_polynomial;
mod lowess;
pub mod matching;
pub mod matrix;
mod maximum_score;
mod multinomial;
mod nb2;
mod spline;
mod sureg;
mod survey;
mod zero_inflated;
pub use zero_inflated::{
  HurdlePrediction, TwoPartCountCovariance, TwoPartCountLaw, TwoPartCountResult,
  ZeroInflatedCovariance, ZeroInflatedLaw, ZeroInflatedPrediction, ZeroInflatedResult, fit_hurdle,
  fit_zero_inflated, hurdle_predict_row, zero_inflated_predict_row,
};
mod nested_logit;
mod nls;
mod normal_poisson;
pub mod sktest;
pub use normal_poisson::{NormalPoissonOptions, NormalPoissonResult, fit_normal_poisson};
mod normal_poisson_bootstrap;
pub use normal_poisson_bootstrap::{
  NormalPoissonBootstrapResult, bootstrap_normal_poisson_clustered,
};
mod normalized_common_nested_logit;
mod ordinal_logit;
pub use ordinal_logit::{
  MAX_ORDINAL_LOGIT_PREDICTORS, MAX_ORDINAL_LOGIT_ROWS, OrdinalLogitCut, OrdinalLogitEffect,
  OrdinalLogitMarginalEffects, OrdinalLogitResult, ProportionalOddsTest, fit_ordinal_logit,
  ordinal_logit_marginal_effects, ordinal_logit_predict_row, proportional_odds_score_test,
};
mod simulated_location;
pub use simulated_location::{
  MAX_SIMULATED_LOCATION_ROWS, SimulatedLocationFit, SimulatedLocationRow, fit_simulated_location,
};
mod poisson;
mod poisson_bootstrap;
mod probit_bootstrap;
pub use probit_bootstrap::{
  MAX_PROBIT_BOOTSTRAP_ROWS, ProbitPairsBootstrap, ProbitPairsDraw, ProbitPairsInterval,
  bootstrap_probit_pairs,
};
mod poisson_likelihood_tests;
mod poisson_moment_tests;
mod poisson_vuong;
pub use poisson_likelihood_tests::{
  MAX_POISSON_LIKELIHOOD_TEST_ROWS, PoissonLikelihoodRestrictionTests, PoissonLikelihoodScoreRow,
  PoissonLikelihoodTestFit, PoissonLikelihoodTestValue, PoissonLikelihoodTests,
  fit_poisson_likelihood_tests,
};
pub use poisson_moment_tests::{
  MAX_POISSON_MOMENT_ROWS, PoissonMomentRow, PoissonMomentTest, PoissonMomentTests,
  fit_poisson_moment_tests,
};
pub use poisson_vuong::{
  MAX_POISSON_VUONG_ROWS, PoissonVuongComparison, PoissonVuongRow, fit_poisson_vuong,
};
mod inverse_gaussian;
mod joint_quantile;
mod panel_poisson_inference;
pub use panel_poisson_inference::PanelPoissonInference;
pub mod post_estimation;
pub mod problem;
pub mod propensity;
mod quantile;
mod quantile_bootstrap;
mod quantile_slope_plot;
mod random_effects;
mod random_effects_ml;
pub mod result;
pub mod sample;
mod tobit;
pub mod traits;
mod truncated_gaussian;
pub use inverse_gaussian::{FrailtyDistribution, InverseGaussianFrailty};
mod weibull;

pub use competing_incidence::{
  CauseIncidence, CompetingIncidence, CompetingIncidenceStep, competing_incidence,
};
pub use cox::{
  CoxBaseline, CoxBaselineCurve, CoxBaselineEstimate, CoxBaselineStep, CoxEstimate,
  CoxKpBaselineStep, CoxOptions, CoxPhDiagnostics, CoxPhTerm, CoxPhTest, CoxPredictionKind,
  CoxProblem, CoxResult, CoxSampling, CoxStrata, CoxStratum, CoxTies, CoxTimeScale,
  MAX_COX_OBSERVATIONS, MAX_COX_PARAMETERS, MAX_COX_WORK, cox_predict_interval, cox_predict_row,
  fit_cox, fit_cox_intervals, fit_cox_stratified, fit_cox_with_kp, fit_cox_with_ties,
};

pub use gompertz::{
  GompertzEstimate, GompertzOmnibusWald, GompertzOptions, GompertzPredictionKind, GompertzResult,
  GompertzShape, MAX_GOMPERTZ_OBSERVATIONS, MAX_GOMPERTZ_PARAMETERS, MAX_GOMPERTZ_WORK,
  fit_gompertz, gompertz_predict_row,
};

pub use weibull::{
  MAX_WEIBULL_OBSERVATIONS, MAX_WEIBULL_PARAMETERS, MAX_WEIBULL_WORK, WeibullEstimate,
  WeibullFrailty, WeibullOmnibusWald, WeibullOptions, WeibullPredictionKind, WeibullResult,
  WeibullShape, fit_weibull, fit_weibull_gamma, fit_weibull_inverse_gaussian, weibull_predict_row,
};

pub use truncated_gaussian::{
  MAX_TRUNCATED_GAUSSIAN_OBSERVATIONS, MAX_TRUNCATED_GAUSSIAN_PARAMETERS,
  MAX_TRUNCATED_GAUSSIAN_WORK, TruncatedGaussianMarginalEffects, TruncatedGaussianOptions,
  TruncatedGaussianPredictionKind, TruncatedGaussianResult, fit_truncated_gaussian,
  truncated_gaussian_average_marginal_effects, truncated_gaussian_predict_row,
};
pub mod ttest;

pub use binary::{
  BinaryClassificationMetrics, BinaryCluster, BinaryDiscreteChange, BinaryDiscreteChangeDesign,
  BinaryFactorContrast, BinaryFactorContrastDesign, BinaryFactorContrasts,
  BinaryHosmerLemeshowGroup, BinaryHosmerLemeshowResult, BinaryLogitResult,
  BinaryMarginalEffectDesign, BinaryMleResult, BinaryModel, BinaryOmnibusWald,
  BinaryProbabilityPrediction, FractionalResult, LogitEstimate, LogitMarginalEffects, LogitOptions,
  MAX_BINARY_GOODNESS_OF_FIT_GROUPS, MIN_BINARY_GOODNESS_OF_FIT_GROUPS, ProbitOptions,
  binary_average_discrete_change, binary_average_discrete_change_for_design,
  binary_average_factor_contrasts, binary_average_factor_contrasts_with_products,
  binary_average_marginal_effects, binary_average_marginal_effects_for_columns,
  binary_average_marginal_effects_for_derivatives, binary_classification,
  binary_hosmer_lemeshow_test, binary_linear_combination, binary_probability_prediction,
  binary_wald_test, fit_binary_clustered, fit_binary_logit, fit_binary_logit_with_options,
  fit_binary_probit, fit_binary_probit_with_options, fit_binary_robust, fit_fractional,
  logit_average_marginal_effects, response_mean_prediction,
};
pub use bootstrap::{
  BOOTSTRAP_RNG, BootstrapCoefficient, BootstrapCoefficientDraws, BootstrapOlsResult,
  ClusterBootstrapOlsResult, MAX_BOOTSTRAP_REPLICATIONS, MAX_BOOTSTRAP_WORK, bootstrap_ols,
  bootstrap_ols_clustered, bootstrap_ols_clustered_with_draws, bootstrap_ols_with_draws,
};
pub use clad::{CladCoefficient, CladDraw, CladLine, CladPass, CladResult, fit_clad};
pub use cluster_gmm::{
  ClusterGmmResult, LinearGmmResult, fit_cluster_two_step_gmm, fit_linear_two_step_gmm,
};
pub use conditional_logit::{
  ConditionalLogitEffect, ConditionalLogitMarginalEffects, ConditionalLogitOptions,
  ConditionalLogitProblem, ConditionalLogitResult, conditional_logit_marginal_effects,
  conditional_logit_predict_set, fit_conditional_logit,
};
pub use conditional_poisson_bootstrap::{
  ConditionalPoissonBootstrapResult, bootstrap_conditional_poisson_clustered,
};
pub use count_goodness_of_fit::{
  CountGoodnessOfFitCluster, CountGoodnessOfFitResult, MAX_NB2_COUNT_GOF_QR_WORK,
  MAX_NB2_COUNT_GOF_TAIL, nb2_count_goodness_of_fit,
};
pub use count_probabilities::{
  CountPointProbabilityInterval, CountPredictiveInterval, CountProbabilityBin, CountProbabilityLaw,
  CountProbabilityTable, MAX_COUNT_POINT_CUTOFF, MAX_COUNT_PROBABILITY_TAIL,
  count_bin_probabilities, count_point_cdf_interval, count_point_cdf_standard_error,
  count_point_pmf_interval, count_point_pmf_standard_error, count_point_predictive_interval,
  count_point_probabilities, count_probability_table,
};
pub use count_residuals::{CountResidualKind, count_diagnostic_residual};
pub use diagnostics::variance_inflation_factors;
pub use difference_gmm::{
  DifferenceGmmBlock, DifferenceGmmFit, DifferenceGmmOverid, DifferenceGmmSerialTest,
  SystemGmmBlock, fit_difference_gmm, fit_system_gmm,
};
pub use distributions::{normal_cdf, normal_pdf, normal_quantile};
pub use error::StatsError;
pub use estimates::{
  CoefficientEstimate, CovarianceMatrix, CovarianceType, EstimationDiagnostics, FitStatistics,
  NormalEstimate,
};
pub use fixed_effects::{
  FixedEffect, FixedEffectsResult, MundlakTest, UnitEffectsFTest, fit_fixed_effects,
};
pub use hausman_taylor::{HausmanTaylorResult, HausmanTaylorRole, fit_hausman_taylor};
pub use heckman::{
  HeckmanPredictionKind, HeckmanTwoStepResult, MAX_HECKMAN_OBSERVATIONS, MAX_HECKMAN_PARAMETERS,
  MAX_HECKMAN_WORK, fit_heckman_two_step, heckman_predict_row,
};
pub use heckman_ml::{
  HeckmanMlOptions, HeckmanMlResult, MAX_HECKMAN_ML_PARAMETERS, MAX_HECKMAN_ML_WORK,
  fit_heckman_ml, heckman_ml_predict_row,
};
pub use iv::{
  AndersonRubinResult, FirstStageDiagnostic, FirstStageReport, FirstStageRow,
  InstrumentalVariablesProblem, IvOptions, IvResult, RobustAndersonRubinResult,
  anderson_rubin_test, first_stage_report, fit_two_stage_least_squares, robust_anderson_rubin_test,
};
pub use iv_confidence::{
  AndersonRubinConfidenceSet, ArConfidenceInterval, ArConfidenceSetShape, ProjectedArConfidenceSet,
  RobustAndersonRubinConfidenceSet, RobustMultipleInstrumentAndersonRubinConfidenceSet,
  RobustProjectedArConfidenceSet, SubsetAndersonRubinConfidenceSet, SubsetAndersonRubinResult,
  SubsetArDesign, anderson_rubin_confidence_set, projected_anderson_rubin_confidence_set,
  robust_anderson_rubin_confidence_set, robust_multiple_instrument_anderson_rubin_confidence_set,
  robust_projected_anderson_rubin_confidence_set, subset_anderson_rubin_confidence_set,
  subset_anderson_rubin_test,
};
pub use iv_endogenous::{
  RobustEndogeneityResult, WuHausmanResult, robust_endogeneity_test, wu_hausman_test,
};
pub use iv_overid::{SarganResult, sargan_test};
pub use iv_overid_score::{
  RobustOveridScoreResult, cluster_robust_overid_score_test, robust_overid_score_test,
};
pub use least_squares::{
  LeastSquaresOptions, PureLeastSquaresEstimator, fit_least_squares,
  fit_least_squares_with_options, predict_linear_response,
};
pub use linear_prediction::{LinearIndexInference, LinearIndexPrediction};
pub use local_polynomial::{
  LocalPolynomialPoint, MAX_LOCAL_PAIRS, MAX_LOCAL_ROWS, local_polynomial,
};
pub use lowess::{
  LowessSmoothing, LowessTieBounds, MAX_LOWESS_OBSERVATIONS, MAX_LOWESS_WORK, smooth_lowess,
  smooth_lowess_with_tie_bounds,
};
pub use matrix::{
  covariance_matrix, f_distribution_survival_probability, invert, mean, multiply, multiply_vector,
  sample_covariance, sample_variance, scale, student_t_pvalue, student_t_quantile, transpose,
};
pub use maximum_score::{
  MAX_MAXIMUM_SCORE_OBSERVATIONS, MaximumScoreClassification, MaximumScoreDirection,
  MaximumScoreRegion, MaximumScoreResult, MaximumScoreRule, fit_binary_maximum_score,
  maximum_score_predict,
};
pub use multinomial::{
  MultinomialEffectsAtMeans, MultinomialEstimate, MultinomialLogitResult,
  MultinomialMarginalEffects, MultinomialOptions, fit_multinomial_logit,
  multinomial_marginal_effects, multinomial_marginal_effects_at_means, multinomial_outcome_code,
  multinomial_predict_row,
};
pub use multinomial::{MultinomialIiaTest, multinomial_iia_test};
pub use nb2::{
  MAX_NB2_COUNT, Nb2Cluster, Nb2Dispersion, Nb2DispersionTest, Nb2Estimate, Nb2MarginalEffects,
  Nb2Options, Nb2Result, fit_nb2, fit_nb2_clustered, fit_nb2_with_exposure, fit_nb2_with_offset,
  fit_nb2_with_options, nb2_average_marginal_effects, nb2_linear_combination, nb2_wald_test,
};
pub use nested_logit::{
  NestedChoiceProblem, NestedLogitOptions, NestedScaleEstimate, NonNormalizedNestedLogitProblem,
  NonNormalizedNestedLogitResult, fit_non_normalized_nested_logit,
  non_normalized_nested_predict_set,
};
pub use nls::{
  GaussianNlsInference, MAX_NLS_DEPTH, MAX_NLS_NODES, MAX_NLS_OBSERVATIONS, MAX_NLS_PARAMETERS,
  MAX_NLS_TOTAL_WORK, MAX_NLS_WORK, NlsEstimate, NlsExpression, NlsModel, NlsResult,
  NlsRowEvaluation, fit_gaussian_nls, fit_nls,
};
pub use normalized_common_nested_logit::{
  NormalizedCommonNestedLogitResult, fit_normalized_common_nested_logit,
  normalized_common_nested_predict_set,
};
pub use poisson::{
  MAX_POISSON_COUNT, PoissonCluster, PoissonEstimate, PoissonMarginalEffects, PoissonOmnibusWald,
  PoissonOptions, PoissonOverdispersionScoreTest, PoissonResult, fit_poisson,
  fit_poisson_clustered, fit_poisson_with_exposure, fit_poisson_with_offset,
  fit_poisson_with_options, poisson_average_marginal_effects, poisson_linear_combination,
  poisson_nb1_overdispersion_score_test, poisson_nb2_overdispersion_score_test, poisson_wald_test,
};
pub use poisson_bootstrap::{ClusterBootstrapPoissonResult, bootstrap_poisson_clustered};
pub use post_estimation::{
  LinearCombinationInferenceResult, LinearCombinationResult,
  NormalLinearCombinationInferenceResult, PostEstimationModel, WaldChiSquareTestResult,
  WaldTestResult,
};
pub use problem::EstimationProblem;
pub use random_effects::{
  ClassicalPanelHausmanResult, JointPanelHausmanResult, RandomEffectsComponentMethod,
  RandomEffectsResult, RandomEffectsUnitPrediction, classical_panel_hausman, fit_random_effects,
  fit_random_effects_clustered, fit_random_effects_equal_group_between,
  fit_random_effects_unbalanced, fit_random_effects_unbalanced_clustered,
  joint_equal_group_panel_hausman,
};
pub use random_effects_ml::{
  RandomEffectsMlClusterInference, RandomEffectsMlInference, RandomEffectsMlInterior,
  RandomEffectsMlUnitVarianceTest, RandomEffectsMlVarianceComponentEstimate,
  RandomEffectsMlVarianceComponentInference, fit_random_effects_ml,
  fit_random_effects_ml_clustered, fit_random_effects_ml_interior,
};
pub use result::LeastSquaresResult;
pub use sample::EstimationSample;
pub use spline::{MAX_SPLINE_KNOTS, RestrictedCubicSpline};
pub use sureg::{
  EquationFirstStage, LinearSystemFit, MAX_SUR_EQUATIONS, MAX_SUR_PARAMETERS, MAX_SUR_ROWS,
  Reg3Design, Reg3Fit, Reg3Iteration, Reg3Spec, SurEquation, SurEquationReport, SurIteration,
  SurResult, fit_iterated_sur, fit_reg3, fit_sur, validate_sur_design,
};
pub use survey::{
  MAX_SURVEY_CELLS, MAX_SURVEY_COLUMNS, MAX_SURVEY_ROWS, SurveyCountDiagnostics, SurveyDesign,
  SurveyEstimates, SurveyGlm, SurveyGlmDiagnostics, SurveyOddsRatio, SurveyRegression,
  SurveyStatistic, SurveySummary, SurveyWald,
};
pub use tobit::{
  TobitEstimate, TobitMarginalEffects, TobitOptions, TobitResult, TobitScale, fit_tobit,
  fit_tobit_limits, tobit_average_marginal_effects, tobit_predict_row,
};
pub use traits::Estimator;
pub use ttest::{
  TtestSampleStatistics, TtestStatistics, independent_ttest, one_sample_ttest, paired_ttest,
};

pub use joint_quantile::{JointQuantileFit, JointQuantileResult, fit_joint_quantiles};
pub use quantile::{
  QuantileCoefficient, QuantileCovariance, QuantileResult, QuantileSandwichDetails, fit_quantile,
  fit_quantile_iid,
};
pub use quantile_bootstrap::{
  QuantileBootstrapContrast, QuantileBootstrapResult, bootstrap_quantiles,
  bootstrap_quantiles_clustered, bootstrap_quantiles_clustered_with_contrast,
  bootstrap_quantiles_with_contrast, bootstrap_quantiles_with_draws,
};
pub use quantile_slope_plot::{
  GRID_SUP_T_METHOD, POINTWISE_NORMAL_METHOD, QuantileSlopeBandPoint, QuantileSlopeBandResult,
  quantile_slope_bands, quantile_slope_bands_with_options,
};

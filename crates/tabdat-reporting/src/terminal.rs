use std::fmt::Write;

use crate::parametric::RatioScale;

use tabdat_domain::{
  CellValue, DatasetInfo, ExecutionResult, SummaryRow, XtDesCountDistribution, XtDesResult,
  XtSumResult,
};

fn gee_postestimation(choice: Option<tabdat_stats::GeeCovariance>) -> &'static str {
  use tabdat_stats::GeeCovariance;
  match choice {
    Some(GeeCovariance::Working) => "\nPostestimation covariance = working",
    Some(GeeCovariance::Sandwich) => "\nPostestimation covariance = sandwich",
    None => "",
  }
}

fn gee_covariance_note(adjustment: Option<f64>, raw: &str) -> String {
  match adjustment {
    Some(factor) => format!(
      "Working covariance unchanged. Unit sandwich covariance uses G/(G-1) = {}. Normal 95% intervals and chi-square slope tests.",
      inference_number(factor)
    ),
    None => raw.to_owned(),
  }
}

fn nls_expression(model: &tabdat_domain::NlsModel, node: &tabdat_domain::NlsExpression) -> String {
  use tabdat_domain::NlsExpression::*;
  match node {
    Constant(v) => v.to_string(),
    Predictor(i) => model.predictor_names[*i].escape_debug().to_string(),
    Parameter(i) => model.parameter_names[*i].escape_debug().to_string(),
    Negate(a) => format!("(-{})", nls_expression(model, a)),
    Exp(a) => format!("exp({})", nls_expression(model, a)),
    Add(a, b) | Subtract(a, b) | Multiply(a, b) | Divide(a, b) => {
      let operator = match node {
        Add(..) => "+",
        Subtract(..) => "-",
        Multiply(..) => "*",
        Divide(..) => "/",
        _ => unreachable!(),
      };
      format!(
        "({} {operator} {})",
        nls_expression(model, a),
        nls_expression(model, b)
      )
    }
  }
}

fn nls_report(r: &tabdat_domain::NlsResult) -> String {
  let mut output = if let Some(g) = &r.gaussian {
    format!(
      "Nonlinear Gaussian working likelihood (regular local solution)\nOutcome = {}. Mean = {}. No automatic intercept.\nN = {}. Candidate rows = {}. Dropped = {}. Residual df = {}.\nRSS = {}. RMSE with N-P denominator = {}. Centered R-squared = {}.\nLog likelihood = {}. ML scale uses RSS/N.\nCovariance = {}. Multiplier = {}.\nAsymptotic normal z for mean parameters. The symmetric delta-method 95% scale interval may extend below zero. No test at sigma=0.\nParameter\tEstimate\tStd. error\tz\tP(two-sided)\tCI lower\tCI upper\n",
      r.model.outcome.escape_debug(),
      nls_expression(&r.model, &r.model.expression),
      r.observation_count,
      r.sample.total_observations,
      r.sample.dropped_observations,
      r.residual_degrees_of_freedom,
      inference_number(r.residual_sum_of_squares),
      inference_number(r.root_mean_squared_error),
      optional_number(r.centered_r_squared),
      inference_number(g.log_likelihood),
      if r.robust {
        "independent-row joint score sandwich N/(N-1), observed information"
      } else {
        "joint observed information, independent homoskedastic Gaussian errors"
      },
      r.covariance_correction
    )
  } else {
    format!(
      "Nonlinear least squares (regular local solution, not a global optimum guarantee)\nOutcome: {}; mean = {}\nExplicit parameters: {}; no automatic intercept.\nN = {}; candidate rows = {}; excluded joint missing/nonfinite = {}; residual df = {}\nRSS = {}; residual variance = {}; RMSE = {}; centred R-squared = {}\nCovariance: {}; multiplier = {}. Independent rows and correctly specified conditional mean.\nApproximate Student t({}), two-sided95% intervals; zero SE has unavailable inference.\nParameter\tEstimate\tStd. error\tt\tP(two-sided)\tCI lower\tCI upper\n",
      r.model.outcome.escape_debug(),
      nls_expression(&r.model, &r.model.expression),
      r.model
        .parameter_names
        .iter()
        .map(|n| n.escape_debug().to_string())
        .collect::<Vec<_>>()
        .join(", "),
      r.observation_count,
      r.sample.total_observations,
      r.sample.dropped_observations,
      r.residual_degrees_of_freedom,
      inference_number(r.residual_sum_of_squares),
      inference_number(r.residual_variance),
      inference_number(r.root_mean_squared_error),
      optional_number(r.centered_r_squared),
      if r.robust {
        "HC1 Gauss-Newton sandwich N/(N-P)"
      } else {
        "working homoskedastic RSS/(N-P) inverse Gauss-Newton information"
      },
      r.covariance_correction,
      r.residual_degrees_of_freedom
    )
  };
  for c in r
    .coefficients
    .iter()
    .chain(r.gaussian.as_ref().map(|g| &g.sigma))
  {
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}",
      c.name.escape_debug(),
      inference_number(c.value),
      inference_number(c.standard_error),
      optional_number(c.statistic),
      optional_number(c.p_value),
      optional_number(c.confidence_lower),
      optional_number(c.confidence_upper)
    )
    .unwrap();
  }
  if let Some(g) = &r.gaussian {
    writeln!(output, "Descriptive sigma/SE = {}. No likelihood-ratio test.\nAccepted Gauss-Newton steps = {}. Normalized score = {}. Relative full step = {}. Work = {}.\nPredictions use the mean parameters and current predictors. Residuals also require the current outcome.",optional_number(g.sigma_over_standard_error),r.iterations,r.normalized_score,r.relative_full_gauss_newton_step,r.evaluation_work).unwrap();
  } else {
    writeln!(output, "Accepted Gauss-Newton steps = {}; normalized score = {}; relative full undamped step = {}; work = {}\nFull-rank Jacobian and positive observed-loss curvature checked; nonrepresentable arithmetic fails closed.\nNo likelihood, LR, omnibus F, weights, clusters or prediction intervals. Default/xb/mean predicts the nonlinear formula mean using current X; residuals additionally require current y. NA = unavailable.",
    r.iterations, r.normalized_score, r.relative_full_gauss_newton_step, r.evaluation_work).unwrap();
  }
  output
}

fn binary_inference_note(robust: bool, clustered: bool) -> &'static str {
  if clustered {
    "Independent clusters; asymptotic standard-normal coefficient inference, not G-1 Student t. LR p-value unavailable under robust inference."
  } else if robust {
    "Independent observations; asymptotic standard-normal coefficient inference. LR p-value unavailable under robust inference."
  } else {
    "Independent Bernoulli model; asymptotic standard-normal coefficient inference, no N-K correction."
  }
}

fn binary_wald_note(test: Option<&tabdat_domain::BinaryOmnibusWald>) -> String {
  let Some(test) = test else {
    return String::new();
  };
  if let (Some(statistic), Some(p_value)) = (test.statistic, test.p_value) {
    format!(
      "\nOmnibus Wald chi2({}) = {statistic}; p-value = {p_value}\nH0: all non-intercept coefficients = 0; selected covariance, asymptotic chi-square (not F).",
      test.degrees_of_freedom
    )
  } else {
    format!(
      "\nOmnibus Wald unavailable: {}; requested df = {}. H0: all non-intercept coefficients = 0. No reduced-rank test supplied.",
      test.unavailable_reason.as_deref().unwrap_or("unavailable"),
      test.degrees_of_freedom
    )
  }
}

fn binary_covariance_note(
  robust: bool,
  cluster: Option<&tabdat_domain::BinaryCluster>,
  model_based: &str,
) -> String {
  if let Some(cluster) = cluster {
    format!(
      "one-way clustered score sandwich on {}; G = {}; G/(G-1) correction; independent clusters, normal approximation may be unreliable with few clusters",
      cluster.variable.escape_debug(),
      cluster.group_count
    )
  } else if robust {
    "robust score sandwich, N/(N-1) correction".to_owned()
  } else {
    model_based.to_owned()
  }
}

fn cell(value: &CellValue) -> String {
  match value {
    CellValue::Null => "NA".to_owned(),
    CellValue::Boolean(value) => value.to_string(),
    CellValue::SignedInteger(value) => value.to_string(),
    CellValue::UnsignedInteger(value) => value.to_string(),
    CellValue::Float(value) => value.to_string(),
    CellValue::Text(value) => format!("{value:?}"),
    CellValue::Bytes(value) => {
      let mut text = String::from("0x");
      for byte in value {
        write!(text, "{byte:02x}").unwrap();
      }
      text
    }
    CellValue::Decimal { scale, value, .. } => {
      let mut digits = value.unsigned_abs().to_string();
      let scale = usize::from(*scale);
      if scale > 0 {
        if digits.len() <= scale {
          digits = format!("{}{}", "0".repeat(scale + 1 - digits.len()), digits);
        }
        digits.insert(digits.len() - scale, '.');
      }
      if *value < 0 {
        format!("-{digits}")
      } else {
        digits
      }
    }
  }
}

fn ph_table(
  coefficients: &[tabdat_stats::NormalEstimate],
  ratios: Option<&[tabdat_stats::HazardRatio]>,
  scale: RatioScale,
) -> String {
  if let Some(rows) = ratios {
    return crate::parametric::ratio_table(rows, scale);
  }
  let label = if matches!(scale, RatioScale::ConditionalOdds) {
    "Log odds coefficient"
  } else {
    "PH coefficient"
  };
  let mut table =
    format!("Variable\t{label}\tStd. error\tz\tP(two-sided)\tCI lower (95%)\tCI upper (95%)\n");
  for c in coefficients {
    writeln!(
      table,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}",
      c.name.escape_debug(),
      c.value,
      c.standard_error,
      optional_number(c.statistic),
      optional_number(c.p_value),
      optional_number(c.confidence_lower),
      optional_number(c.confidence_upper)
    )
    .unwrap();
  }
  table
}

fn optional_number(value: Option<f64>) -> String {
  value
    .map(|value| value.to_string())
    .unwrap_or_else(|| "NA".to_owned())
}

fn poisson_covariance_note(
  robust: bool,
  cluster: Option<&tabdat_domain::PoissonCluster>,
) -> &'static str {
  if cluster.is_some() {
    "one-way cluster score sandwich, G/(G-1), not OLS HC1"
  } else if robust {
    "independent-row score sandwich, N/(N-1), not OLS HC1"
  } else {
    "model-based inverse Poisson Fisher information, no N-K scaling"
  }
}

fn count_cluster_note(cluster: Option<&tabdat_domain::BinaryCluster>) -> String {
  cluster.map_or_else(String::new, |c| format!("Cluster variable: \"{}\"; retained independent clusters G = {}; finite-sample multiplier = {}\nAllows within-cluster dependence, assumes independence ACROSS clusters. Normal inference, NOT G-1 Student t or a few-cluster correction.\n",c.variable.escape_debug(),c.group_count,c.group_count as f64/(c.group_count-1) as f64))
}

fn normal_estimates(estimates: &[tabdat_stats::NormalEstimate]) -> String {
  let mut output = String::from(
    "Variable\tEstimate\tStd. error\tz\tP(two-sided)\tCI lower (95%)\tCI upper (95%)\n",
  );
  for c in estimates {
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}",
      c.name.escape_debug(),
      c.value,
      c.standard_error,
      optional_number(c.statistic),
      optional_number(c.p_value),
      optional_number(c.confidence_lower),
      optional_number(c.confidence_upper)
    )
    .unwrap();
  }
  output.push_str(
    "NA = unavailable or undefined; zero SE does not imply an exact confidence interval.\n",
  );
  output
}

fn poisson_report(r: &tabdat_domain::PoissonResult) -> String {
  let mut output = format!(
    "Poisson log-link regression ({})\nOutcome: {}; N = {}; count total (float64) = {}; zeros = {}\n",
    poisson_covariance_note(r.robust, r.cluster.as_ref()),
    r.outcome.escape_debug(),
    r.observation_count,
    r.count_sum,
    r.zero_count
  );
  writeln!(
    output,
    "Candidate rows = {}; excluded missing/nonfinite = {}",
    r.sample
      .as_ref()
      .map_or(r.observation_count, |s| s.total_observations),
    r.sample.as_ref().map_or(0, |s| s.dropped_observations)
  )
  .unwrap();
  writeln!(output,"Converged in {} outer Newton iterations; max absolute unit-column-norm score = {}; full Newton step = {}",
    r.iterations,r.max_abs_scaled_score,r.max_abs_scaled_newton_step).unwrap();
  writeln!(
    output,
    "Log likelihood = {}; null log likelihood = {}; null model: {}",
    r.log_likelihood,
    r.null_log_likelihood,
    if r.exposure_variable.is_some() {
      if r.include_intercept {
        "intercept-only with same fixed log exposure"
      } else {
        "all coefficients zero with same fixed log exposure"
      }
    } else if r.offset_variable.is_some() {
      if r.include_intercept {
        "intercept-only with same fixed offset"
      } else {
        "all coefficients zero with same fixed offset"
      }
    } else if r.include_intercept {
      "intercept-only estimated mean"
    } else {
      "unit mean (all coefficients zero), not a fitted intercept"
    }
  )
  .unwrap();
  writeln!(
    output,
    "{}({}) = {}; p-value = {}",
    if r.likelihood_ratio_p_value.is_some() {
      "LR chi2"
    } else {
      "descriptive LR difference"
    },
    r.likelihood_ratio_df,
    r.likelihood_ratio,
    optional_number(r.likelihood_ratio_p_value)
  )
  .unwrap();
  output.push_str(&binary_wald_note(r.omnibus_wald.as_ref()));
  writeln!(
    output,
    "\nMcFadden pseudo R2 = {}; residual deviance = {}",
    r.mcfadden_r_squared, r.residual_deviance
  )
  .unwrap();
  writeln!(
    output,
    "Pearson chi-square = {}; residual df (N-K) = {}; Pearson dispersion = {}",
    r.pearson_chi_square, r.df_residual, r.pearson_dispersion
  )
  .unwrap();
  if r.cluster.is_some() {
    output.push_str("Dispersion is descriptive, not a panel/specification test. Conditional mean = exp(xb), not an event probability.\nNormal 95% coefficient inference using selected cluster covariance; no Pearson-dispersion rescaling.\n");
    output.push_str(&count_cluster_note(r.cluster.as_ref()));
    output.push_str("LR p-value unavailable under clustered QMLE inference.\n");
  } else {
    output.push_str("Dispersion is descriptive, not a panel/specification test. Conditional mean = exp(xb), not an event probability.\nNormal 95% coefficient inference; model-based Poisson assumes variance=mean. Robust corrects variance misspecification under independent rows, NOT repeated-person/panel dependence.\n");
    if r.robust {
      output.push_str("LR p-value unavailable under robust QMLE inference.\n");
    }
  }
  if let Some(variable) = &r.offset_variable {
    writeln!(output, "Fixed offset: {} (coefficient 1, not estimated); xb = X beta + offset. Predictions use current offset values; effects hold retained offsets fixed.", variable.escape_debug()).unwrap();
  }
  if let Some(variable) = &r.exposure_variable {
    writeln!(output, "Fixed exposure: {} (log coefficient 1, not estimated); xb = X beta + ln(exposure). Predictions use current positive exposure values; effects hold retained log exposure fixed.", variable.escape_debug()).unwrap();
  }
  output.push_str(&normal_estimates(&r.coefficients));
  output
}

fn nb2_covariance_note(robust: bool, cluster: Option<&tabdat_domain::Nb2Cluster>) -> &'static str {
  if cluster.is_some() {
    "one-way FULL joint score sandwich, G/(G-1), inverse JOINT observed information bread"
  } else if robust {
    "independent-row full joint score sandwich, N/(N-1), not OLS HC1"
  } else {
    "model-based inverse JOINT observed information (beta and lnalpha)"
  }
}
fn bayes_mcmc_report(r: &tabdat_stats::BayesMcmcResult) -> String {
  use tabdat_stats::BayesPrior;
  let mut out = format!(
    "Bayesian {} for {} ({})\nN = {}, dropped = {}, chains = {}, retained per chain = {}, burn-in = {}, thin = {}, seed = {}\n",
    r.command_name,
    r.outcome.escape_debug(),
    r.sampler,
    r.observation_count,
    r.sample.as_ref().map_or(0, |s| s.dropped_observations),
    r.chains,
    r.draws,
    r.burnin,
    r.thin,
    r.seed
  );
  if let Some(sur) = &r.sur {
    writeln!(out,"Paired Gaussian responses. Intercept priors apply at zero predictors.\nPrecision prior Wishart({}, I). Common coefficient variance = {}.",sur.precision_df,sur.prior_variance).unwrap();
    for eq in &sur.equations {
      writeln!(
        out,
        "Equation {} with predictor {}",
        eq.outcome.escape_debug(),
        eq.predictors[0].escape_debug()
      )
      .unwrap();
    }
    out.push_str("sigma11 and sigma22 are variances. sigma12 is the covariance.\n");
  } else if r.include_intercept {
    out.push_str("Intercept prior at mean predictors. Reported intercept at zero predictors.\n");
  }
  for spec in &r.priors {
    let prior = match spec.prior {
      BayesPrior::Normal { mean, sd } => format!("Normal({mean}, {sd})"),
      BayesPrior::Uniform { lower, upper } => format!("Uniform({lower}, {upper})"),
    };
    writeln!(
      out,
      "Prior on {} = {} ({})",
      spec.name.escape_debug(),
      prior,
      if spec.supplied {
        "specified"
      } else {
        "default"
      }
    )
    .unwrap();
  }
  if let Some(scale) = r.sigma_prior_scale {
    writeln!(out, "Prior on sigma = half-Student-t(4), scale = {scale}").unwrap();
  }
  out.push_str("Equal-tail 95% credible intervals. MCSE is for the posterior mean.\n");
  out.push_str("Variable\tMean\tSD\tMCSE\tLower\tUpper\tR-hat\tBulk ESS\tTail ESS\n");
  let fmt = |v: Option<f64>| {
    v.map_or_else(
      || "NA".to_owned(),
      |x| {
        if x != 0. && !(0.0001..1e6).contains(&x.abs()) {
          format!("{x:.5e}")
        } else {
          format!("{x:.6}")
        }
      },
    )
  };
  for (b, d) in r.estimates.iter().zip(&r.diagnostics) {
    writeln!(
      out,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
      b.name.escape_debug(),
      fmt(Some(b.mean)),
      fmt(Some(b.sd)),
      fmt(b.mcse),
      fmt(Some(b.ci_lower)),
      fmt(Some(b.ci_upper)),
      fmt(d.r_hat),
      fmt(d.ess_bulk),
      fmt(d.ess_tail)
    )
    .unwrap();
  }
  if r.chains == 1 {
    out.push_str("Warning. R-hat is unavailable with one chain. Run multiple chains.\n");
  }
  if r.diagnostics.iter().any(|d| {
    (r.chains > 1 && d.r_hat.is_none_or(|v| v >= 1.01))
      || [d.ess_bulk, d.ess_tail]
        .iter()
        .any(|e| e.is_none_or(|v| v < 100. * r.chains as f64))
  }) {
    out.push_str("Warning. Check R-hat and effective sample sizes before interpreting this run.\n");
  }
  out
}

fn regularized_report(r: &tabdat_stats::RegularizedResult) -> String {
  // Keep the table aligned while retaining small nonzero slopes and p-values.
  let display = |v: f64| {
    if v != 0. && !(1e-4..1e4).contains(&v.abs()) {
      format!("{v:.4e}")
    } else {
      format!("{v:.6}")
    }
  };
  let field = |v: Option<f64>| v.map(display).unwrap_or_else(|| "NA".into());
  let mut out = format!(
    "{} linear for {}\nN = {}, dropped = {}, unpenalized intercept = {}\nalpha = {}",
    r.estimator.name(),
    r.outcome.escape_debug(),
    r.observation_count,
    r.sample.as_ref().map_or(0, |s| s.dropped_observations),
    r.include_intercept,
    r.alpha
  );
  if let Some(ratio) = r.l1_ratio {
    write!(out, ", l1_ratio = {ratio}").unwrap();
  }
  writeln!(out,"\nNormalized penalized objective = {:.9}\nWeights on |b| and |b|²/2 in input units   L1 = {}   L2 = {}",
    r.penalized_objective,r.l1_penalty,r.l2_penalty).unwrap();
  if let (Some(sweeps), Some(kkt)) = (r.sweeps, r.kkt_error) {
    writeln!(
      out,
      "Coordinate sweeps = {sweeps}, relative KKT error = {kkt:.3e}"
    )
    .unwrap();
  } else {
    out.push_str("Ridge solution by Jacobi SVD\n");
  }
  writeln!(
    out,
    "Slopes above {} in absolute value = {} of {}",
    r.selection_threshold,
    r.selected_predictors.len(),
    r.predictors.len()
  )
  .unwrap();
  if let (Some(df), Some(covariance)) = (r.residual_df, r.covariance.as_deref()) {
    writeln!(
      out,
      "Selected OLS refit   {}   residual df = {df}   root MSE = {}",
      if covariance == "robust" {
        "HC1"
      } else {
        "classical"
      },
      field(r.root_mse)
    )
    .unwrap();
    out.push_str("Inference treats selected predictors as fixed.\nStandard errors and p-values ignore selection uncertainty.\n");
    writeln!(
      out,
      "{:<20} {:>14} {:>14} {:>12} {:>12}",
      "Variable", "Coefficient", "Std. error", "t", "P>|t|"
    )
    .unwrap();
    for c in &r.coefficients {
      writeln!(
        out,
        "{:<20} {:>14} {:>14} {:>12} {:>12}",
        c.name.escape_debug().to_string(),
        display(c.value),
        field(c.standard_error),
        field(c.statistic),
        field(c.p_value)
      )
      .unwrap();
    }
  } else {
    writeln!(out, "{:<20} {:>14}", "Variable", "Coefficient").unwrap();
    for c in &r.coefficients {
      writeln!(
        out,
        "{:<20} {:>14}",
        c.name.escape_debug().to_string(),
        display(c.value)
      )
      .unwrap();
    }
  }
  if r.residual_df.is_some() && !r.include_intercept {
    out.push_str("Uncentered R-squared for the no-intercept OLS refit\n");
  }
  writeln!(
    out,
    "Residual SS = {}   R-squared = {}",
    display(r.rss),
    field(r.r_squared)
  )
  .unwrap();
  out
}

fn bayesian_ridge_report(r: &tabdat_stats::BayesianRidgeResult) -> String {
  let mut out = format!(
    "Bayesian ridge (empirical Bayes) for {}\nN = {}, dropped = {}, unpenalized intercept = {}\n",
    r.outcome.escape_debug(),
    r.observation_count,
    r.sample.as_ref().map_or(0, |s| s.dropped_observations),
    r.include_intercept
  );
  writeln!(
    out,
    "Iterations = {} of {}, slope tolerance = {}, last L1 change = {}",
    r.n_iter,
    r.max_iterations,
    r.tolerance,
    optional_number(r.last_slope_change)
  )
  .unwrap();
  if !r.converged {
    out.push_str("Warning. Iteration limit reached before convergence. Estimates and intervals use the last precisions.\n");
  }
  writeln!(
    out,
    "Noise precision (alpha) = {}, prior precision (lambda) = {}",
    r.alpha, r.lambda_
  )
  .unwrap();
  writeln!(
    out,
    "Effective slope parameters = {}, RSS = {}, R-squared = {}",
    r.effective_slope_parameters,
    r.residual_sum_of_squares,
    optional_number(r.r_squared)
  )
  .unwrap();
  if r.include_intercept {
    writeln!(
      out,
      "Plug-in intercept = {} (fixed for uncertainty)",
      r.coefficients[0].value
    )
    .unwrap();
  }
  out.push_str(
    "Slope posterior conditional on fitted precisions. Equal-tail 95% credible intervals.\n",
  );
  out.push_str("Variable\tMean\tSD\tLower\tUpper\n");
  for b in &r.posterior {
    writeln!(
      out,
      "{}\t{}\t{}\t{}\t{}",
      b.name.escape_debug(),
      b.mean,
      b.sd,
      b.lower,
      b.upper
    )
    .unwrap();
  }
  out
}

fn dml_report(r: &tabdat_stats::DmlResult) -> String {
  let mut out = format!(
    "Partial-linear DML for {} with treatment {}\nN = {} ({} treated, {} controls), dropped {} rows\n{} folds, seed {}, Lasso alpha = {}, nuisance intercept = {}\nControls  {}\n",
    r.outcome.escape_debug(),
    r.treatment_variable.escape_debug(),
    r.observation_count,
    r.count_treated,
    r.count_control,
    r.sample.as_ref().map_or(0, |s| s.dropped_observations),
    r.folds,
    r.seed,
    r.alpha,
    r.include_intercept,
    r.controls.join(", ").escape_debug(),
  );
  let b = &r.coefficients[0];
  writeln!(
    out,
    "Pooled residual regression ({}, Student t df = {})",
    if r.robust { "HC1" } else { "classical" },
    r.df_residual
  )
  .unwrap();
  out
    .push_str("Parameter\tEstimate\tStd. error\tt\tP(two-sided)\tCI lower (95%)\tCI upper (95%)\n");
  writeln!(
    out,
    "ATE\t{}\t{}\t{}\t{}\t{}\t{}",
    b.value,
    optional_number(b.standard_error),
    optional_number(b.statistic),
    optional_number(b.p_value),
    optional_number(r.lci),
    optional_number(r.uci)
  )
  .unwrap();
  writeln!(
    out,
    "Held-out RMSE  outcome = {:.6}, treatment = {:.6}",
    r.outcome_rmse, r.treatment_rmse
  )
  .unwrap();
  writeln!(
    out,
    "Raw treatment fits [{:.6}, {:.6}], {} outside [0,1]",
    r.raw_min, r.raw_max, r.outside
  )
  .unwrap();
  if r.one_arm_training_folds != 0 || r.clipped_min <= 1e-4 || r.clipped_max >= 1. - 1e-4 {
    out.push_str("Warning. Inspect treatment fits and single-group folds with estat dml.\n");
  }
  out.push_str(
    "ATE interpretation assumes a constant additive effect, conditional exogeneity and overlap.\n",
  );
  out
}

fn drdid_report(r: &tabdat_stats::DrDidResult) -> String {
  let mut output = format!(
    "Two-period panel DID ({}) for {}\n{} paired units ({} treated and {} controls), {} rows used, {} rows excluded\n",
    format!("{:?}", r.method).to_ascii_uppercase(),
    r.outcome.escape_debug(),
    r.group_count,
    r.treated_units,
    r.control_units,
    r.observation_count,
    r.sample.dropped_observations,
  );
  if !r.covariates.is_empty() {
    writeln!(
      output,
      "Baseline controls  {}",
      r.covariates.join(", ").escape_debug()
    )
    .unwrap();
  }
  if r.dropped_covariate_units > 0 {
    writeln!(
      output,
      "Dropped {} units with missing baseline covariates",
      r.dropped_covariate_units
    )
    .unwrap();
  }
  if let Some(boot) = &r.bootstrap {
    writeln!(output,"Paired bootstrap ({} refits, seed {}), IQR scale, normal z, absolute-deviation CI\nUnit influence SE = {}, refit SD = {}",
      boot.replications,boot.seed,r.analytic.standard_error,boot.standard_deviation).unwrap();
  } else {
    output.push_str("Unit influence SE with normal inference\n");
  }
  output.push_str(&normal_estimates(&r.coefficients));
  if let Some(p) = &r.overlap {
    writeln!(
      output,
      "Effective controls = {:.2}, largest weight share = {:.2}%, {} trimmed at PS >= 0.995",
      p.effective_controls,
      100. * p.largest_control_share,
      p.trimmed_controls
    )
    .unwrap();
    if p.extreme_scores || p.trimmed_controls != 0 {
      output.push_str(
        "Warning. Check overlap and sensitivity to extreme propensities with estat drdid.\n",
      );
    }
  }
  output.push_str(
    "Causal interpretation requires conditional parallel trends, overlap and no anticipation.\n",
  );
  output
}

fn did_report(r: &tabdat_stats::DidResult) -> String {
  use tabdat_stats::CovarianceType;
  let covariance = match &r.covariance.covariance_type {
    CovarianceType::NonRobust => "nonrobust (classical)".to_owned(),
    CovarianceType::RobustHc1 => {
      "robust (row HC1, no allowance for within-unit dependence)".to_owned()
    }
    CovarianceType::Cluster(id) => format!(
      "cluster({}) (unit CR1, assumes many independent units)",
      id.escape_debug()
    ),
  };
  let controls = if r.controls.is_empty() {
    String::new()
  } else {
    format!(
      " on {}",
      r.controls
        .iter()
        .map(|v| v.escape_debug().to_string())
        .collect::<Vec<_>>()
        .join(" ")
    )
  };
  let mut text = format!(
    "Model: did {}{} (treat={}, post={})\nEstimator: did_twfe (unit and time fixed effects)\nCovariance: {}\nCandidates = {}, complete = {}, used = {}, groups = {} ({} treated), periods = {} ({} pre)\nResidual df = {}, Student t df = {}\nRaw difference in changes = {}\n",
    r.outcome.escape_debug(),
    controls,
    r.treatment_variable.escape_debug(),
    r.post_variable.escape_debug(),
    covariance,
    r.sample.total_observations,
    r.complete_observations,
    r.observation_count,
    r.group_count,
    r.treated_units,
    r.period_count,
    r.pre_period_count,
    r.df_residual,
    r.inference_degrees_of_freedom,
    r.raw_diff_in_diff
  );
  text
    .push_str("Variable\tEstimate\tStd. error\tt\tP(two-sided)\tCI lower (95%)\tCI upper (95%)\n");
  for b in &r.coefficients {
    writeln!(
      text,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}",
      b.name.escape_debug(),
      b.value,
      b.standard_error,
      optional_number(b.statistic),
      optional_number(b.p_value),
      optional_number(b.confidence_lower),
      optional_number(b.confidence_upper)
    )
    .unwrap();
  }
  text.push_str("Causal interpretation requires parallel untreated trends and no anticipation.\n");
  text
}

fn panel_logit_report(r: &tabdat_stats::PanelLogitResult) -> String {
  let covariance = if r.robust {
    "Unit score sandwich, G/(G-1), many independent units required"
  } else {
    "Inverse conditional information, independent units"
  };
  format!(
    "Conditional fixed-effects logit for {} by {} (time {})\nCandidates = {}, complete = {}, informative N = {}, events = {}\nComplete units = {}, informative G = {}, all-zero = {}, all-one = {}\nConditional log likelihood = {:.8}, null = {:.8}, iterations = {}\n{}\nUnit intercepts conditioned out. Asymptotic normal inference, 95% intervals.\n{}",
    r.outcome.escape_debug(),
    r.id_variable.escape_debug(),
    r.time_variable.escape_debug(),
    r.sample.total_observations,
    r.complete_observations,
    r.observation_count,
    r.event_count,
    r.complete_groups,
    r.group_count,
    r.all_zero_groups,
    r.all_one_groups,
    r.log_likelihood,
    r.null_log_likelihood,
    r.iterations,
    covariance,
    normal_estimates(&r.coefficients)
  )
}

fn iv_probit_report(f: &tabdat_stats::IvProbitResult) -> String {
  let mut out = format!(
    "IV probit for {} (exactly identified joint Gaussian ML)\nN = {}, events = {}, dropped = {}, intercept = {}\nEndogenous = {}, excluded instrument = {}\nJoint log likelihood = {:.8}, conditional Brier score = {:.8}\nNormal inference, {}\nStructural equation\n{}",
    f.outcome.escape_debug(),
    f.observation_count,
    f.event_count,
    f.sample.as_ref().map_or(0, |s| s.dropped_observations),
    f.include_intercept,
    f.endogenous.escape_debug(),
    f.instrument.escape_debug(),
    f.log_likelihood,
    f.brier_score,
    binary_covariance_note(
      f.robust,
      f.cluster.as_ref(),
      "inverse joint observed information"
    ),
    logit_estimates(&f.coefficients)
  );
  writeln!(
    out,
    "\nFirst stage\n{}",
    logit_estimates(&f.first_stage_coefficients)
  )
  .unwrap();
  writeln!(
    out,
    "sigma = {:.8}, rho = {:.8}\n{}",
    f.sigma,
    f.rho,
    logit_estimates(&[f.log_sigma.clone(), f.atanh_rho.clone()])
  )
  .unwrap();
  for (label, test) in [
    ("Excluded instrument", &f.excluded_instrument_test),
    ("Exogeneity", &f.exogeneity_test),
  ] {
    writeln!(
      out,
      "{label} Wald chi2(1) = {:.6}, p = {:.6e}",
      test.statistic, test.p_value
    )
    .unwrap();
  }
  out.push_str("Weak instruments can invalidate this inference. Use pr for structural and prcond for conditional probabilities.");
  out
}

fn fractional_report(f: &tabdat_stats::FractionalResult) -> String {
  let link = match f.model {
    tabdat_stats::BinaryModel::Logit => "logit",
    tabdat_stats::BinaryModel::Probit => "probit",
  };
  format!(
    "Fractional {link} for {} (equal rows)\nN = {}, dropped = {}, intercept = {}\nMean share = {:.8}, zeros = {}, ones = {}\nBernoulli quasi-log likelihood = {:.8}, null = {:.8}\nMean squared error = {:.8}, steps = {}\nObserved information bread, {}\nAsymptotic normal inference{}\n{}",
    f.outcome.escape_debug(),
    f.observation_count,
    f.sample.as_ref().map_or(0, |s| s.dropped_observations),
    f.include_intercept,
    f.response_mean,
    f.zero_count,
    f.one_count,
    f.quasi_log_likelihood,
    f.null_quasi_log_likelihood,
    f.mean_squared_error,
    f.iterations,
    binary_covariance_note(true, f.cluster.as_ref(), ""),
    binary_wald_note(Some(&f.omnibus_wald)),
    logit_estimates(&f.coefficients)
  )
}

fn eiv_logit_report(f: &tabdat_stats::EivLogitResult) -> String {
  let cov = if f.robust {
    "Row score sandwich, N/(N-1)"
  } else {
    "Inverse observed information"
  };
  let mut out = format!(
    "Measurement-error logit for {}\nN = {}, events = {}, dropped = {}\nUniform(0,1) latent predictor, observed proxy {}\nGaussian error, variance ratio = {}, SD = {:.8}\nConditional log likelihood = {:.8}, null = {:.8}\nBrier score = {:.8}, steps = {}, max mean score = {:.3e}\n",
    f.outcome.escape_debug(),
    f.observation_count,
    f.event_count,
    f.sample.as_ref().map_or(0, |s| s.dropped_observations),
    f.proxy.escape_debug(),
    f.ratio,
    f.measurement_sd,
    f.log_likelihood,
    f.null_log_likelihood,
    f.brier_score,
    f.iterations,
    f.max_mean_score
  );
  if let Some(limit) = f.threshold_log_likelihood {
    writeln!(
      out,
      "Infinite-slope limit = {limit:.8}, integration checked at {} nodes",
      f.check_nodes
    )
    .unwrap();
  }
  writeln!(out, "{cov}, normal inference at fixed measurement law").unwrap();
  out.push_str(&logit_estimates(&f.coefficients));
  out
}

fn control_function_report(r: &tabdat_stats::ControlFunctionResult) -> String {
  let mut text = format!(
    "Linear control function for {}, endogenous = {}, excluded instruments = {}\nN = {}, candidates = {}, dropped = {}, intercept = {}\nFirst-stage R2 = {}, augmented R2 = {}\n",
    r.outcome.escape_debug(),
    r.endogenous.escape_debug(),
    r.instruments
      .iter()
      .map(|v| v.escape_debug().to_string())
      .collect::<Vec<_>>()
      .join(", "),
    r.observation_count,
    r.sample
      .as_ref()
      .map_or(r.observation_count, |s| s.total_observations),
    r.sample.as_ref().map_or(0, |s| s.dropped_observations),
    r.include_intercept,
    optional_number(r.first_stage_r_squared),
    optional_number(r.r_squared)
  );
  if let Some(c) = &r.cluster {
    writeln!(
      text,
      "Stacked cluster sandwich by {}, G = {}, G/(G-1). Assumes many independent clusters.",
      c.variable.escape_debug(),
      c.group_count
    )
    .unwrap();
  } else if r.robust {
    writeln!(text, "Stacked independent-row sandwich, N/(N-1).").unwrap();
  } else {
    writeln!(text, "Stacked system homoskedastic covariance, unadjusted.").unwrap();
  }
  writeln!(text,"Asymptotic normal inference assumes valid instruments and strong identification.\nThe last term is the estimated first-stage residual.").unwrap();
  text.push_str(&normal_estimates(&r.coefficients));
  text
}

fn two_part_count_report(r: &tabdat_stats::TwoPartCountResult) -> String {
  use tabdat_stats::TwoPartCountLaw::{Nb2, Poisson};
  let model = match (r.is_hurdle(), r.law) {
    (true, Poisson) => "Hurdle Poisson with logit participation",
    (true, Nb2) => "Hurdle NB2 with logit participation",
    (false, Poisson) => "Zero-inflated Poisson (ZIP) with logit structural zeros",
    (false, Nb2) => "Zero-inflated negative binomial (ZINB2) with logit structural zeros",
  };
  let mut text = format!(
    "{model}\nOutcome = {}, N = {}, candidates = {}, dropped = {}\n",
    r.outcome.escape_debug(),
    r.observation_count,
    r.sample
      .as_ref()
      .map_or(r.observation_count, |s| s.total_observations),
    r.sample.as_ref().map_or(0, |s| s.dropped_observations)
  );
  if let Some(c) = &r.cluster {
    writeln!(
      text,
      "Joint cluster sandwich by {}, G = {}, G/(G-1). Assumes many independent clusters.",
      c.variable.escape_debug(),
      c.group_count
    )
    .unwrap();
  } else if r.robust {
    writeln!(text, "Independent-row joint score sandwich, N/(N-1).").unwrap();
  } else {
    writeln!(text, "Model-based inverse joint observed information.").unwrap();
  }
  writeln!(text, "Interior local ML, {} of 2 starts converged. Selected iterations = {}, max scaled score = {:.4e}, Newton step = {:.4e}.",
    r.converged_starts,r.iterations,r.max_abs_scaled_score,r.max_abs_scaled_newton_step).unwrap();
  writeln!(
    text,
    "Log likelihood = {}, AIC = {}, BIC = {}",
    r.log_likelihood, r.aic, r.bic
  )
  .unwrap();
  writeln!(
    text,
    "Observed zeros = {}, expected zeros = {}, Pearson chi2 = {} (descriptive)",
    r.observed_zeros, r.expected_zeros, r.pearson_chi2
  )
  .unwrap();
  writeln!(
    text,
    "Two-intercept null log likelihood = {}, pseudo R2 = {}",
    optional_number(r.log_likelihood_null),
    optional_number(r.pseudo_r_squared)
  )
  .unwrap();
  if r.log_likelihood_null.is_none() {
    writeln!(
      text,
      "Null comparison requires intercepts and an identified interior null fit."
    )
    .unwrap();
  }
  if let Some(alpha) = r.alpha {
    writeln!(
      text,
      "NB2 alpha = {alpha}, size = 1/alpha. lnalpha is the log dispersion."
    )
    .unwrap();
  }
  if r.is_hurdle() {
    writeln!(text,"Positive counts = {}. Count coefficients model log means before zero truncation. Positive coefficients model log odds of Y > 0.",r.observation_count-r.observed_zeros).unwrap();
  } else {
    writeln!(text,"Count coefficients model log component means. Inflation coefficients model structural-zero log odds.").unwrap();
  }
  writeln!(text, "Asymptotic normal inference, 95% intervals.").unwrap();
  text.push_str(&normal_estimates(&r.coefficients));
  text
}

fn nb2_report(r: &tabdat_domain::Nb2Result) -> String {
  let mut output = format!(
    "Negative binomial NB2 log-link regression ({})\nOutcome: {}; N = {}; count total (float64) = {}; zeros = {}\nVariance = mu + alpha*mu^2; size = 1/alpha, alpha = exp(lnalpha)\n",
    nb2_covariance_note(r.robust, r.cluster.as_ref()),
    r.outcome.escape_debug(),
    r.observation_count,
    r.count_sum,
    r.zero_count
  );
  writeln!(
    output,
    "Candidate rows = {}; excluded missing/nonfinite = {}",
    r.sample
      .as_ref()
      .map_or(r.observation_count, |s| s.total_observations),
    r.sample.as_ref().map_or(0, |s| s.dropped_observations)
  )
  .unwrap();
  writeln!(output,"Converged in {} full-model outer iterations; max absolute scaled score = {}; full UNDAMPED Newton step = {}",r.iterations,r.max_abs_scaled_score,r.max_abs_scaled_newton_step).unwrap();
  writeln!(
    output,
    "Log likelihood = {}; NB null log likelihood = {}; null alpha = {}",
    r.log_likelihood, r.null_log_likelihood, r.null_alpha
  )
  .unwrap();
  writeln!(
    output,
    "Null: {}, with nuisance dispersion reestimated",
    if r.exposure_variable.is_some() {
      if r.include_intercept {
        "intercept-only with same fixed log exposure"
      } else {
        "all beta zero with same fixed log exposure"
      }
    } else if r.offset_variable.is_some() {
      if r.include_intercept {
        "intercept-only with same fixed offset"
      } else {
        "all beta zero with same fixed offset"
      }
    } else if r.include_intercept {
      "intercept-only estimated mean"
    } else {
      "unit mean (all beta zero), not a fitted intercept"
    }
  )
  .unwrap();
  writeln!(
    output,
    "{}({}) = {}; p-value = {}",
    if r.likelihood_ratio_p_value.is_some() {
      "LR chi2"
    } else {
      "descriptive LR difference"
    },
    r.likelihood_ratio_df,
    r.likelihood_ratio,
    optional_number(r.likelihood_ratio_p_value)
  )
  .unwrap();
  output.push_str(&binary_wald_note(r.omnibus_wald.as_ref()));
  writeln!(
    output,
    "\nMcFadden pseudo R2 = {}; NB deviance at fitted alpha = {}",
    r.mcfadden_r_squared, r.residual_deviance
  )
  .unwrap();
  writeln!(
    output,
    "Pearson chi-square = {}; residual df (N-mean parameters-1) = {}; Pearson dispersion = {}",
    r.pearson_chi_square, r.df_residual, r.pearson_dispersion
  )
  .unwrap();
  output.push_str("Normal 95% coefficient inference; dispersion diagnostics are descriptive, not panel/specification tests.\n");
  if r.cluster.is_some() {
    output.push_str(&count_cluster_note(r.cluster.as_ref()));
    output.push_str("Group FULL joint beta/lnalpha scores before outer products; selected V includes cross curvature, not conditional/Fisher or Pearson rescaling.\nLR p-value unavailable under clustered inference.\n");
  } else {
    output.push_str("Robust assumes independent rows, NOT repeated-person/panel dependence; it does not rescale V by Pearson dispersion.\n");
    if r.robust {
      output.push_str("LR p-value unavailable under robust inference.\n");
    }
  }
  if let Some(variable) = &r.offset_variable {
    writeln!(output, "Fixed offset: {} (coefficient 1, not estimated); xb = X beta + offset. Predictions use current offset values; effects hold retained offsets fixed.", variable.escape_debug()).unwrap();
  }
  if let Some(variable) = &r.exposure_variable {
    writeln!(output, "Fixed exposure: {} (log coefficient 1, not estimated); xb = X beta + ln(exposure). Predictions use current positive exposure values; effects hold retained log exposure fixed.", variable.escape_debug()).unwrap();
  }
  output.push_str(&normal_estimates(&r.coefficients));
  let d = &r.dispersion;
  writeln!(output,"Dispersion\tEstimate\tStd. error\tCI lower (95%)\tCI upper (95%)\nlnalpha\t{}\t{}\t{}\t{}\nalpha\t{}\t{}\t{}\t{}",d.log_alpha,d.log_alpha_standard_error,optional_number(d.log_alpha_confidence_lower),optional_number(d.log_alpha_confidence_upper),d.alpha,d.alpha_standard_error,optional_number(d.alpha_confidence_lower),optional_number(d.alpha_confidence_upper)).unwrap();
  if let Some(test) = &r.dispersion_test {
    writeln!(
      output,
      "Poisson-boundary LR statistic (H0 alpha=0 vs H1 alpha>0) = {}; p-value = {}; reference = {}",
      test.statistic,
      optional_number(test.p_value),
      test
        .reference_distribution
        .as_deref()
        .unwrap_or("unavailable")
    )
    .unwrap();
    if let Some(reason) = &test.unavailable_reason {
      writeln!(output, "Boundary LR p-value unavailable: {reason}.").unwrap();
    }
  }
  output.push_str("Alpha SE is delta-method; alpha CI exponentiates the log-alpha interval. The Poisson-boundary LR compares NB2 and Poisson likelihoods on the same sample/design/offset; only model-based inference reports the asymptotic 50:50 chi-square(0)/chi-square(1) mixture p-value. No normal-Wald alpha=0 test is implied.\nNumerical bounds: exact loaded counts 0..100000, lnalpha strictly (-12,12); Poisson-limit/boundary or nonconverged fits fail, not clip alpha.\n");
  output
}

fn survival_roles(d: &tabdat_domain::SurvivalDeclaration) -> String {
  let event = d.failure_variable.as_ref().map_or_else(
    || "all exits".into(),
    |n| format!("{} = 1", n.escape_debug()),
  );
  let entry = d
    .entry_variable
    .as_ref()
    .map_or_else(|| "0".into(), |n| n.escape_debug().to_string());
  let id = d.id_variable.as_ref().map_or_else(
    || "one subject per row".into(),
    |n| format!("subject {}", n.escape_debug()),
  );
  format!(
    "Survival intervals ({entry}, {}]   Failure {event}   {id}",
    d.time_variable.escape_debug()
  )
}

fn survey_roles(design: &tabdat_domain::SurveySpecification) -> String {
  let strata = design
    .strata
    .as_ref()
    .map_or_else(|| "one stratum".to_owned(), |s| format!("strata {s:?}"));
  let fpc = design
    .fpc
    .as_ref()
    .map_or_else(String::new, |f| format!(", fpc {f:?}"));
  format!(
    "Survey design — PSU {:?}, probability weight {:?}, {strata}{fpc}",
    design.psu, design.weight
  )
}

// Keep the survey table readable in a narrow terminal, including tiny
// nonzero standard errors and population totals with many integer digits.
fn survey_number(value: f64) -> String {
  let magnitude = value.abs();
  if value != 0. && !(1e-5..1e11).contains(&magnitude) {
    format!("{value:.7e}")
  } else if magnitude >= 1e5 {
    format!("{value:.2}")
  } else {
    format!("{value:.8}")
  }
}

fn survey_summary(summary: &tabdat_stats::SurveySummary) -> String {
  format!(
    "{} observations, sum of weights {}, {} strata, {} PSUs, design df {}",
    summary.observation_count,
    summary.population_size,
    summary.strata,
    summary.psus,
    summary.design_df
  )
}

fn survey_regression_report(result: &tabdat_domain::SurveyRegressionResult) -> String {
  let fit = &result.fit;
  use tabdat_domain::SurveyGlm;
  let title = match fit.glm.as_ref().map(|g| g.model) {
    Some(SurveyGlm::Logistic) => "logistic regression",
    Some(SurveyGlm::Logit) => "logit regression",
    Some(SurveyGlm::Probit) => "probit regression",
    Some(SurveyGlm::Poisson) => "Poisson regression",
    None => "linear regression",
  };
  let mut out = format!(
    "Survey {title} of {}\n{}\n{}\n{} rows excluded. Taylor linearization with replacement.\n",
    result.outcome.escape_debug(),
    survey_roles(&result.design),
    survey_summary(&fit.summary),
    result.sample.dropped_observations
  );
  if let Some(indicator) = &result.subpopulation {
    writeln!(
      out,
      "Subpopulation {indicator:?} = 1, {} observations in {} PSUs, sum of weights {}",
      fit.domain_count, fit.domain_psus, fit.domain_size
    )
    .unwrap();
  }
  let number = |value: f64| {
    if value != 0. && !(1e-4..1e4).contains(&value.abs()) {
      format!("{value:.4e}")
    } else {
      format!("{value:.6}")
    }
  };
  let optional = |v: Option<f64>| v.map(number).unwrap_or_else(|| ".".to_string());
  let odds = fit.glm.as_ref().and_then(|g| g.odds_ratios.as_ref());
  if let Some(glm) = &fit.glm {
    writeln!(
      out,
      "Fisher scoring converged in {} updates. Weighted mean log score = {}",
      glm.iterations,
      number(glm.mean_log_score)
    )
    .unwrap();
    if let Some(count) = &glm.count {
      writeln!(
        out,
        "Weighted mean deviance = {}, mean squared Pearson residual = {}",
        number(count.mean_deviance),
        number(count.mean_squared_pearson)
      )
      .unwrap();
    }
    if let Some(wald) = &glm.slope_test {
      writeln!(
        out,
        "All slopes zero, adjusted Wald F({}, {}) = {}, p = {}",
        wald.test.df_num,
        wald.test.df_denom,
        number(wald.test.f_statistic),
        number(wald.p_value)
      )
      .unwrap();
    } else {
      out.push_str(
        "Joint slope test unavailable. Check design degrees of freedom and covariance rank.\n",
      );
    }
    if odds.is_some() {
      out.push_str("The intercept gives baseline odds. Tests and lincom use log odds.\n");
    }
  } else {
    writeln!(out, "Weighted R-squared = {}", optional(fit.r_squared)).unwrap();
  }
  let names = fit
    .coefficients
    .iter()
    .map(|b| b.name.escape_debug().to_string())
    .collect::<Vec<_>>();
  let width = names
    .iter()
    .map(|s| s.chars().count())
    .max()
    .unwrap_or(9)
    .max(9);
  writeln!(
    out,
    "{:<width$} {:>11} {:>11} {:>8} {:>9} {:>11} {:>11}",
    "Variable",
    if odds.is_some() {
      "Odds ratio"
    } else {
      "Estimate"
    },
    "SE",
    "t",
    "P>|t|",
    "Lower 95%",
    "Upper 95%"
  )
  .unwrap();
  for (i, b) in fit.coefficients.iter().enumerate() {
    let (estimate, se, lower, upper) = if let Some(ratios) = odds {
      let o = &ratios[i];
      (o.value, Some(o.standard_error), o.lower, o.upper)
    } else {
      (b.value, b.standard_error, fit.lower[i], fit.upper[i])
    };
    let t = b
      .statistic
      .map(|v| {
        if v.abs() < 1e4 {
          format!("{v:.3}")
        } else {
          format!("{v:.1e}")
        }
      })
      .unwrap_or_else(|| ".".into());
    let p = b
      .p_value
      .map(|v| {
        if v < 1e-5 {
          "<0.00001".into()
        } else {
          format!("{v:.5}")
        }
      })
      .unwrap_or_else(|| ".".into());
    writeln!(
      out,
      "{:<width$} {:>11} {:>11} {:>8} {:>9} {:>11} {:>11}",
      names[i],
      number(estimate),
      optional(se),
      t,
      p,
      number(lower),
      number(upper)
    )
    .unwrap();
  }
  out.push_str("Pointwise t intervals use PSUs minus strata. Joint tests use adjusted Wald F.\n");
  out
}

fn survey_report(result: &tabdat_domain::SvyResult) -> String {
  let fit = &result.estimates;
  let stat = match fit.statistic {
    tabdat_domain::SurveyStatistic::Mean => "Mean",
    tabdat_domain::SurveyStatistic::Total => "Total",
  };
  let mut output = format!(
    "{}\n{}\n{} rows excluded. Taylor linearization with replacement.\n",
    survey_roles(&result.design),
    survey_summary(&fit.summary),
    result.sample.dropped_observations
  );
  if let Some(subpop) = &result.subpopulation {
    writeln!(
      output,
      "Subpopulation {subpop:?} = 1, {} observations in {} PSUs, sum of weights {}",
      fit.domain_count, fit.domain_psus, fit.domain_size
    )
    .unwrap();
  }
  let names = result
    .variables
    .iter()
    .map(|v| v.escape_debug().to_string())
    .collect::<Vec<_>>();
  let width = names
    .iter()
    .map(|v| v.chars().count())
    .max()
    .unwrap_or(0)
    .max(8);
  writeln!(
    output,
    "{:<width$} {stat:>15} {:>15} {:>15} {:>15}",
    "Variable", "SE", "Lower 95%", "Upper 95%"
  )
  .unwrap();
  for (i, name) in names.iter().enumerate() {
    writeln!(
      output,
      "{:<width$} {:>15} {:>15} {:>15} {:>15}",
      name,
      survey_number(fit.estimates[i]),
      survey_number(fit.standard_errors[i]),
      survey_number(fit.lower[i]),
      survey_number(fit.upper[i])
    )
    .unwrap();
  }
  output
    .push_str("Pointwise t intervals use PSUs minus strata. The retained model is unchanged.\n");
  output
}

fn render_hettest(result: &tabdat_domain::HetTestResult) -> String {
  use tabdat_domain::HetMethod;
  let t = &result.test;
  let method = match t.method {
    HetMethod::Normal => "Breusch-Pagan / Cook-Weisberg (normal errors)",
    HetMethod::Iid => "Koenker N*R^2 (IID errors)",
    HetMethod::Fstat => "Auxiliary F (IID errors)",
  };
  let target = if result.rhs {
    result
      .directions
      .iter()
      .map(|v| v.escape_debug().to_string())
      .collect::<Vec<_>>()
      .join(", ")
  } else {
    format!("fitted values of {}", result.outcome.escape_debug())
  };
  let label = if let Some(denom) = t.df_denominator {
    format!("F({}, {denom})", t.df_numerator)
  } else {
    format!("chi2({})", t.df_numerator)
  };
  format!(
    "Test of constant variance  {method}\nRetained OLS  N = {}  directions = {target}\n{label} = {:.6}  p = {:.6e}\n",
    t.observation_count, t.statistic, t.p_value
  )
}

fn render_sktest(result: &tabdat_domain::SkTestResult) -> String {
  let method = if result.adjusted {
    "Royston adjusted"
  } else {
    "unadjusted"
  };
  let mut out = format!(
    "Skewness and kurtosis tests for normality  {method}\nEligible = {} of {}  finite observations per variable\n",
    result.eligible_rows, result.total_rows
  );
  let width = result
    .rows
    .iter()
    .map(|r| r.variable.escape_debug().count())
    .max()
    .unwrap_or(0)
    .max(8);
  writeln!(
    out,
    "{:width$}  {:>7}  {:>11}  {:>11}  {:>12}  {:>11}",
    "Variable", "N", "p(skew)", "p(kurt)", "chi2(2)", "p(joint)"
  )
  .unwrap();
  for r in &result.rows {
    let t = &r.test;
    let name = r.variable.escape_debug().to_string();
    writeln!(
      out,
      "{name:width$}  {:>7}  {:>11.4e}  {:>11.4e}  {:>12.5}  {:>11.4e}",
      t.observation_count, t.skewness_p, t.kurtosis_p, t.chi_squared, t.p_value
    )
    .unwrap();
    if t.p_value == 0. {
      writeln!(out, "  log p(joint) = {:.8e}", t.log_p_value).unwrap();
    }
  }
  out
}

fn render_condition(result: &tabdat_domain::ConditionResult) -> String {
  use tabdat_domain::ConditionSource;
  let d = &result.diagnostics;
  let source = match result.source {
    ConditionSource::Current => "current",
    ConditionSource::Retained => "retained",
  };
  let mut out = format!("Condition indices  {source} design");
  if let Some(estimator) = &result.estimator {
    write!(out, "  {}", estimator.escape_debug()).unwrap();
    if estimator == "2sls" {
      out.push_str(" structural X");
    }
  }
  if let Some(name) = &result.weight_variable {
    write!(out, "  weight source = {}", name.escape_debug()).unwrap();
  }
  writeln!(
    out,
    "\nN = {} of {}  rank = {} of {}  intercept = {}",
    d.observation_count,
    result.total_observations,
    d.rank,
    result.parameter_names.len(),
    if result.include_intercept {
      "yes"
    } else {
      "no"
    }
  )
  .unwrap();
  let names = result
    .parameter_names
    .iter()
    .map(|name| name.escape_debug().to_string())
    .collect::<Vec<_>>();
  writeln!(out, "Uncentered unit-length columns  {}", names.join(", ")).unwrap();
  out.push_str("  #     Eigenvalue      Index     Variance proportions >= 0.5\n");
  for (i, (&lambda, index)) in d.eigenvalues.iter().zip(&d.condition_indices).enumerate() {
    let index = match index {
      Some(x) if *x >= 100000.0 => format!("{x:.5e}"),
      Some(x) => format!("{x:.5}"),
      None => ".".into(),
    };
    write!(out, "{:3}  {lambda:13.6e}  {index:>11}", i + 1).unwrap();
    if let Some(proportions) = &d.variance_proportions {
      for (name, row) in names.iter().zip(proportions) {
        if row[i] >= 0.5 {
          write!(out, "   {name} {:.3}", row[i]).unwrap();
        }
      }
    }
    out.push('\n');
  }
  match d.condition_number {
    Some(x) => writeln!(out, "Condition number = {x:.6}").unwrap(),
    None => out.push_str("Condition number undefined at numerical rank deficiency.\n"),
  }
  if d.variance_proportions.is_none() {
    out.push_str("Variance proportions unavailable for deficient or tied components.\n");
  }
  out
}

fn render_correlate(result: &tabdat_domain::CorrelateResult) -> String {
  let name = if result.covariance {
    "Sample covariance"
  } else {
    "Pearson correlation"
  };
  let mut out = format!(
    "{name}  N = {}  df = {}  eligible = {} of {}  incomplete = {}\n",
    result.observation_count,
    result.degrees_of_freedom,
    result.eligible_rows,
    result.total_rows,
    result.excluded_incomplete
  );
  let labels = result
    .variables
    .iter()
    .map(|x| x.escape_debug().to_string())
    .collect::<Vec<_>>();
  let width = labels
    .iter()
    .map(|s| s.chars().count())
    .max()
    .unwrap_or(0)
    .max(8);
  for start in (0..labels.len()).step_by(5) {
    let end = (start + 5).min(labels.len());
    write!(out, "{:width$}", "").unwrap();
    for label in &labels[start..end] {
      write!(out, " {label:>width$}").unwrap();
    }
    out.push('\n');
    for (i, label) in labels.iter().enumerate().skip(start) {
      write!(out, "{label:width$}").unwrap();
      for value in &result.matrix[i][start..end.min(i + 1)] {
        let value = match value {
          None => ".".into(),
          Some(x) if *x != 0.0 && (x.abs() < 5e-5 || x.abs() >= 10000.0) => format!("{x:.3e}"),
          Some(x) => format!("{x:.4}"),
        };
        write!(out, " {value:>width$}").unwrap();
      }
      out.push('\n');
    }
  }
  out
}

fn table(columns: &[String], rows: &[Vec<CellValue>]) -> String {
  let mut output = columns
    .iter()
    .map(|name| name.escape_debug().to_string())
    .collect::<Vec<_>>()
    .join("\t");
  output.push('\n');
  for row in rows {
    writeln!(
      output,
      "{}",
      row.iter().map(cell).collect::<Vec<_>>().join("\t")
    )
    .unwrap();
  }
  writeln!(output, "({} rows shown)", rows.len()).unwrap();
  output
}

fn dataset_outcome(action: &str, dataset: &DatasetInfo) -> String {
  format!(
    "{action}: {} rows, {} columns\n",
    dataset.row_count,
    dataset.columns.len()
  )
}

fn write_ar_intervals(output: &mut String, intervals: &[tabdat_stats::ArConfidenceInterval]) {
  if intervals.is_empty() {
    output.push_str("Empty set\n");
  }
  for (index, interval) in intervals.iter().enumerate() {
    if index > 0 {
      output.push_str(" union ");
    }
    write!(
      output,
      "{}{}, {}{}",
      if interval.lower.is_some() { "[" } else { "(" },
      interval
        .lower
        .map(inference_number)
        .unwrap_or_else(|| "-inf".into()),
      interval
        .upper
        .map(inference_number)
        .unwrap_or_else(|| "+inf".into()),
      if interval.upper.is_some() { "]" } else { ")" }
    )
    .unwrap();
  }
}

fn inference_number(value: f64) -> String {
  if value.is_nan() {
    "NA".to_owned()
  } else {
    value.to_string()
  }
}

fn append_bootstrap_ratios(
  text: &mut String,
  coefficients: &[tabdat_stats::BootstrapCoefficient],
  slopes: usize,
) {
  text.push_str("Original estimate / bootstrap SE (descriptive ratios only)\n");
  for (_, name, ratio) in crate::bootstrap_ratios::ratios(coefficients, slopes) {
    writeln!(
      text,
      "{}\t{}",
      name.escape_debug(),
      optional_inference(ratio)
    )
    .unwrap();
  }
}

fn optional_inference(value: Option<f64>) -> String {
  value
    .map(inference_number)
    .unwrap_or_else(|| "NA".to_owned())
}

fn logit_number(value: f64) -> String {
  if value != 0.0 && value.abs() < 1e-6 {
    format!("{value:.6e}")
  } else {
    inference_number(value)
  }
}

fn logit_estimates(estimates: &[tabdat_domain::LogitEstimate]) -> String {
  let mut output = String::from(
    "Variable\tEstimate\tStd. error\tz\tP(two-sided)\tCI lower (95%)\tCI upper (95%)\n",
  );
  for c in estimates {
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}",
      c.name.escape_debug(),
      logit_number(c.value),
      logit_number(c.standard_error),
      logit_number(c.statistic),
      logit_number(c.p_value),
      logit_number(c.confidence_lower),
      logit_number(c.confidence_upper)
    )
    .unwrap();
  }
  output
}

fn tobit_estimates(estimates: &[tabdat_domain::TobitEstimate]) -> String {
  // Presentation-only conversion: both rows use the same normal-inference layout.
  let rows = estimates
    .iter()
    .map(|c| tabdat_domain::LogitEstimate {
      name: c.name.clone(),
      value: c.value,
      standard_error: c.standard_error,
      statistic: c.statistic,
      p_value: c.p_value,
      confidence_lower: c.confidence_lower,
      confidence_upper: c.confidence_upper,
    })
    .collect::<Vec<_>>();
  logit_estimates(&rows)
}

fn multinomial_estimates(estimates: &[tabdat_domain::MultinomialEstimate]) -> String {
  let mut output = String::from(
    "Category\tVariable\tEstimate\tStd. error\tz\tP(two-sided)\tCI lower (95%)\tCI upper (95%)\n",
  );
  for row in estimates {
    let c = &row.estimate;
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
      row.category,
      c.name.escape_debug(),
      logit_number(c.value),
      logit_number(c.standard_error),
      logit_number(c.statistic),
      logit_number(c.p_value),
      logit_number(c.confidence_lower),
      logit_number(c.confidence_upper)
    )
    .unwrap();
  }
  output
}

fn random_effects(state: &tabdat_domain::RandomEffectsState) -> String {
  let r = &state.result;
  let fit = &r.gls;
  let clustered = matches!(
    fit.covariance.covariance_type,
    tabdat_domain::CovarianceType::Cluster(_)
  );
  let unbalanced = r.group_size == 0;
  let group_size = if unbalanced {
    let (lo, hi) = r.group_size_range().unwrap_or((0, 0));
    format!("{lo}..{hi}")
  } else {
    r.group_size.to_string()
  };
  let theta_label = if unbalanced {
    "theta@minimum T"
  } else {
    "theta"
  };
  let boundary = r.ml.as_ref().is_some_and(|ml| ml.unit_variance_boundary());
  let covariance = if boundary {
    "Constrained observed-information covariance (unit variance fixed at zero); normal coefficient inference"
  } else if r.ml.is_some() && clustered {
    "Full joint ML unit-score sandwich with observed-information bread; normal inference"
  } else if r.ml.is_some() {
    "Joint observed-information covariance; normal inference"
  } else if clustered {
    "Unit-cluster covariance: grouped transformed scores; normal inference"
  } else {
    "Model-based covariance: transformed RSS/(N-K); normal inference"
  };
  let mut output = format!(
    "{} one-way random-effects {}: {}\n{}; entity = {}; time = {}; N = {}; groups = {}; T = {}\n{covariance}\nsigma_e squared = {}; sigma_u squared = {}; raw sigma_u squared = {}; {theta_label} = {}; rho = {}\nSlope Wald chi-square({}) = {}; p = {}\n",
    if unbalanced { "Unbalanced" } else { "Balanced" },
    if r.ml.is_some() { "ML" } else { "GLS" },
    r.outcome.escape_debug(),
    if boundary {
      "Gaussian marginal maximum likelihood (zero unit variance boundary)"
    } else if r.ml.is_some() {
      "Gaussian marginal maximum likelihood (interior unit variance)"
    } else if r.component_method == tabdat_stats::RandomEffectsComponentMethod::EqualGroupBetween {
      "Equal-group between MSE with mean inverse-size correction"
    } else {
      "Swamy-Arora"
    },
    r.entity_variable.escape_debug(),
    state.time_variable.escape_debug(),
    fit.fit_statistics.observation_count,
    r.group_count,
    group_size,
    inference_number(r.sigma_e_squared),
    inference_number(r.sigma_u_squared),
    inference_number(r.raw_sigma_u_squared),
    inference_number(r.theta),
    inference_number(r.rho),
    r.predictor_names.len(),
    optional_inference(r.wald_statistic),
    optional_inference(r.wald_p_value)
  );
  if unbalanced {
    let (lo, hi) = r.theta_range().unwrap_or((f64::NAN, f64::NAN));
    if r.ml.is_some() {
      writeln!(output, "Unequal retained counts: theta range = {}..{}; eta uses minimum T. Interior information parameters are beta, log(sigma_e squared), log(sigma_u squared).",inference_number(lo),inference_number(hi)).unwrap();
    } else if r.component_method == tabdat_stats::RandomEffectsComponentMethod::EqualGroupBetween {
      writeln!(output, "Unequal retained counts: equal-group-between unit-specific theta ranges from {} to {}; singleton units are allowed when identified.",inference_number(lo),inference_number(hi)).unwrap();
    } else {
      writeln!(output, "Unequal retained counts: unit-specific Swamy-Arora theta ranges from {} to {}; singleton units are allowed when identified.",inference_number(lo),inference_number(hi)).unwrap();
    }
  }
  if let Some(ml) = &r.ml {
    if ml.cluster.is_some() {
      writeln!(output, "Working marginal log likelihood = {}; intercept-only null = {}; descriptive slope LR = {}; reference withheld",
        inference_number(ml.log_likelihood), inference_number(ml.null_log_likelihood), inference_number(ml.likelihood_ratio)).unwrap();
    } else {
      writeln!(output, "Marginal log likelihood = {}; intercept-only null = {}; slope LR chi-square({}) = {}; p = {}",
        inference_number(ml.log_likelihood), inference_number(ml.null_log_likelihood),
        ml.likelihood_ratio_df, inference_number(ml.likelihood_ratio), optional_inference(ml.likelihood_ratio_p_value)).unwrap();
    }
    if let Some(unit_variance_test) = &ml.unit_variance_test {
      writeln!(
        output,
        "Unit-variance LR test: H0 sigma_u squared = 0; LR = {}; p = {} (asymptotic 50:50 chi-square(0,1) mixture)",
        inference_number(unit_variance_test.statistic),
        inference_number(unit_variance_test.p_value),
      )
      .unwrap();
    }
    if let Some(reason) = &ml.unit_variance_test_unavailable_reason {
      writeln!(
        output,
        "Unit-variance LR reference unavailable: {}",
        reason.escape_debug()
      )
      .unwrap();
    }
    match r.variance_component_inference() {
      Ok(Some(inference)) => {
        output.push_str(if ml.cluster.is_some() {
          "Working variance-component inference: full joint unit-score sandwich; delta-method SEs; exponentiated log-Wald 95% intervals\n"
        } else {
          "Variance-component inference: joint observed information; delta-method SEs; exponentiated log-Wald 95% intervals\n"
        });
        let residual = inference.sigma_e_squared;
        writeln!(
          output,
          "sigma_e squared SE = {}; 95% CI = [{}, {}]",
          inference_number(residual.standard_error),
          inference_number(residual.confidence_interval[0]),
          inference_number(residual.confidence_interval[1]),
        )
        .unwrap();
        if let Some(unit) = inference.sigma_u_squared {
          writeln!(
            output,
            "sigma_u squared SE = {}; 95% CI = [{}, {}]",
            inference_number(unit.standard_error),
            inference_number(unit.confidence_interval[0]),
            inference_number(unit.confidence_interval[1]),
          )
          .unwrap();
        } else if let Some(reason) = inference.sigma_u_squared_unavailable_reason {
          writeln!(
            output,
            "sigma_u squared uncertainty unavailable: {}",
            reason.escape_debug()
          )
          .unwrap();
        }
      }
      Ok(None) => {}
      Err(error) => {
        writeln!(
          output,
          "Variance-component inference unavailable: {}",
          error.to_string().escape_debug()
        )
        .unwrap();
      }
    }
    if let Some(reason) = &ml.likelihood_ratio_unavailable_reason {
      writeln!(
        output,
        "Slope LR reference unavailable: {}",
        reason.escape_debug()
      )
      .unwrap();
    }
    if boundary {
      output.push_str("Boundary selected: theta = rho = 0; information parameters are beta and log(sigma_e squared). No regular normal-Wald unit-variance SE.\n");
    }
    output.push_str("Profile eta search [0,24], grid 0.5 and polished stationary maxima; no global-optimality guarantee for arbitrary designs.\n");
  }
  if clustered {
    let n = fit.fit_statistics.observation_count;
    let g = r.group_count;
    let k = fit.parameter_names.len();
    if let Some(cluster) = r.ml.as_ref().and_then(|ml| ml.cluster.as_ref()) {
      writeln!(output, "Unit-score multiplier G/(G-1) = {}; full joint beta/log-variance scores, independent units, many-group asymptotics; no few-cluster guarantee",
        inference_number(cluster.finite_sample_multiplier)).unwrap();
    } else {
      writeln!(
        output,
        "Unit-cluster multiplier G/(G-1)*(N-1)/(N-K) = {} (plm Arellano sss; independent units)",
        inference_number(g as f64 / (g - 1) as f64 * (n - 1) as f64 / (n - k) as f64)
      )
      .unwrap();
    }
  }
  if let Some(reason) = &r.wald_unavailable_reason {
    writeln!(output, "Slope Wald unavailable: {}", reason.escape_debug()).unwrap();
  }
  if let Some(s) = &fit.sample {
    writeln!(
      output,
      "Candidate rows = {}; excluded = {}",
      s.total_observations, s.dropped_observations
    )
    .unwrap();
  }
  output.push_str(
    "Parameter\tCoefficient\tStd. error\tz\tP(two-sided)\tCI lower (95%)\tCI upper (95%)\n",
  );
  for (c, ci) in fit.coefficients.iter().zip(&r.confidence_intervals) {
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}",
      c.name.escape_debug(),
      inference_number(c.value),
      optional_inference(c.standard_error),
      optional_inference(c.statistic),
      optional_inference(c.p_value),
      inference_number(ci[0]),
      inference_number(ci[1])
    )
    .unwrap();
  }
  output.push_str("Assumes exogenous unit effects and independent units. Predictions are population xb/residuals. No within/between/overall R-squared.\n");
  if r.ml.is_none() {
    output.push_str("No panel likelihood.\n");
  }
  output
}

fn between_effects(state: &tabdat_domain::BetweenEffectsState) -> String {
  let r = &state.result;
  let fit = &r.regression;
  let s = &fit.fit_statistics;
  let g = r.units.len();
  let n = r.source_sample.retained_indices.len();
  let sizes = || r.units.iter().map(|u| u.observation_count);
  let covariance = if matches!(
    fit.covariance.covariance_type,
    tabdat_stats::CovarianceType::RobustHc1
  ) {
    "HC1 on unit means, G/(G-p-1)"
  } else {
    "Classical on unit means"
  };
  let mut out = format!(
    "Between regression of {} on equally weighted unit means\nUnit = {}    Time = {}\nSource rows = {n} of {}    Mean rows (G) = {g}    Rows per unit (min/avg/max) = {}/{:.3}/{}\n",
    r.outcome.escape_debug(),
    r.entity_variable.escape_debug(),
    state.time_variable.escape_debug(),
    r.source_sample.total_observations,
    sizes().min().unwrap_or(0),
    n as f64 / g as f64,
    sizes().max().unwrap_or(0)
  );
  writeln!(
    out,
    "{covariance}    Student t({})    F({},{}) = {}    p = {}",
    s.degrees_of_freedom,
    r.predictor_names.len(),
    s.degrees_of_freedom,
    optional_number(s.f_statistic),
    optional_number(r.slope_test_p_value)
  )
  .unwrap();
  writeln!(
    out,
    "Between R-squared = {}    Within squared correlation = {}    Overall squared correlation = {}",
    optional_number(s.r_squared),
    optional_number(r.within_correlation_squared),
    optional_number(r.overall_correlation_squared)
  )
  .unwrap();
  writeln!(
    out,
    "Mean-row RSS = {}    Root MSE = {}    Gaussian profile log likelihood = {}",
    optional_number(s.residual_sum_of_squares),
    optional_number(s.root_mse),
    optional_number(s.log_likelihood)
  )
  .unwrap();
  out.push_str("Parameter\tEstimate\tSE\tt\tP>|t|\t95% lower\t95% upper\n");
  for (c, ci) in fit.coefficients.iter().zip(&r.confidence_intervals_95) {
    writeln!(
      out,
      "{}\t{}\t{}\t{}\t{}\t{}\t{}",
      c.name.escape_debug(),
      c.value,
      optional_number(c.standard_error),
      optional_number(c.statistic),
      optional_number(c.p_value),
      optional_number(ci.map(|bounds| bounds[0])),
      optional_number(ci.map(|bounds| bounds[1]))
    )
    .unwrap();
  }
  out.push_str("Inference assumes independent units. predict uses current rows. JSON retains fitted unit means.\n");
  out
}

fn fixed_effects(state: &tabdat_domain::FixedEffectsState) -> String {
  let result = &state.result;
  let fit = &result.within;
  let stats = &fit.fit_statistics;
  let g = result.effects.len();
  let p = fit.parameter_names.len();
  let n = stats.observation_count;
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
    format!("cluster({})", result.entity_variable.escape_debug())
  } else {
    "nonrobust".into()
  };
  let mut output = format!(
    "Within fixed-effects regression: {} ~ {}\nEntity = {}; time = {}; N = {n}; groups = {g}; slopes = {p}\nAbsorbed unit intercepts = {g}; residual DF (N-G-p) = {}\nCovariance = {covariance}; slope Student-t / test F denominator DF = {inference_df}\n",
    result.outcome.escape_debug(),
    fit
      .parameter_names
      .iter()
      .map(|name| name.escape_debug().to_string())
      .collect::<Vec<_>>()
      .join(" "),
    result.entity_variable.escape_debug(),
    state.time_variable.escape_debug(),
    stats.degrees_of_freedom
  );
  if clustered {
    writeln!(
      output,
      "Unit-cluster multiplier G/(G-1)*(N-1)/(N-p) = {} (plm Arellano sss; independent units)",
      inference_number(g as f64 / g.saturating_sub(1) as f64 * (n - 1) as f64 / (n - p) as f64)
    )
    .unwrap();
  }
  if let Some(sample) = &fit.sample {
    writeln!(
      output,
      "Candidate rows = {}; excluded = {}",
      sample.total_observations, sample.dropped_observations
    )
    .unwrap();
  }
  writeln!(
    output,
    "Group size min = {}; max = {}; singleton groups = {}",
    result.minimum_group_size, result.maximum_group_size, result.singleton_groups
  )
  .unwrap();
  writeln!(
    output,
    "Within R-squared = {}; conditional level R-squared = {}; root MSE = {}",
    optional_inference(stats.r_squared),
    optional_inference(result.conditional_r_squared),
    optional_inference(stats.root_mse)
  )
  .unwrap();
  if let Some(test) = &result.unit_effects_f_test {
    writeln!(
      output,
      "F test all unit effects = 0 (classical pooled-vs-within): F({}, {}) = {}; p = {}",
      test.df_num,
      test.df_denom,
      inference_number(test.f_statistic),
      inference_number(test.p_value)
    )
    .unwrap();
  } else if let Some(reason) = &result.unit_effects_f_test_unavailable_reason {
    writeln!(
      output,
      "Unit-effects F test unavailable: {}",
      reason.escape_debug()
    )
    .unwrap();
  }
  if let Some(test) = &result.mundlak_test {
    writeln!(
      output,
      "Mundlak cluster-robust unit-effects Wald test (H0: unit-mean coeffs = 0): F({}, {}) = {}; p = {}",
      test.df_num,
      test.df_denom,
      inference_number(test.f_statistic),
      inference_number(test.p_value)
    )
    .unwrap();
  }
  if let Some(model) = &result.normalized_level {
    let mut weights = vec![0.0; model.parameters.len()];
    weights[0] = 1.0;
    if let Ok(inference) = model.linear_combination_with_inference(&weights, 0.0, 95.0) {
      writeln!(output,"Common intercept _cons (classical Student-t, DF = {}; observation-weighted zero-mean unit effects)",inference.degrees_of_freedom).unwrap();
      output.push_str(
        "Parameter\tCoefficient\tStd. error\tStatistic\tP(two-sided)\t95% CI lower\t95% CI upper\n",
      );
      writeln!(
        output,
        "_cons\t{}\t{}\t{}\t{}\t{}\t{}",
        inference_number(inference.estimate),
        inference_number(inference.standard_error),
        optional_inference(inference.statistic),
        inference_number(inference.p_value),
        inference_number(inference.ci_lower),
        inference_number(inference.ci_upper)
      )
      .unwrap();
    }
  } else {
    writeln!(output,"Common intercept (normalization point only) = {}; unit deviations have observation-weighted mean zero",inference_number(result.common_intercept)).unwrap();
  }
  if let Some(reason) = &result.normalized_level_unavailable_reason {
    writeln!(
      output,
      "Common-intercept inference unavailable: {}",
      reason.escape_debug()
    )
    .unwrap();
  }
  output.push_str("Slope\tCoefficient\tStd. error\tStatistic\tP(two-sided)\n");
  for c in &fit.coefficients {
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}",
      c.name.escape_debug(),
      inference_number(c.value),
      optional_inference(c.standard_error),
      optional_inference(c.statistic),
      optional_inference(c.p_value)
    )
    .unwrap();
  }
  output.push_str(
    "No individual unit-intercept coefficient intervals or panel likelihood. Common-intercept inference requires classical homoskedastic errors; unit-cluster inference is withheld. NA = unavailable or undefined.\n",
  );
  output
}

fn regression(result: &tabdat_domain::RegressionResult) -> String {
  let mut output = format!(
    "Regression: {} on {}\nEstimator: {}; covariance: {}; intercept: {}\nN = {}; residual df = {}\n",
    result.outcome.escape_debug(),
    result
      .predictors
      .iter()
      .map(|name| name.escape_debug().to_string())
      .collect::<Vec<_>>()
      .join(" "),
    result.estimator.escape_debug(),
    result.covariance.escape_debug(),
    result.include_intercept,
    result.observation_count,
    result.least_squares.fit_statistics.degrees_of_freedom
  );
  if let Some(sample) = &result.least_squares.sample {
    writeln!(
      output,
      "Candidate rows = {}; excluded = {}",
      sample.total_observations, sample.dropped_observations
    )
    .unwrap();
  }
  writeln!(
    output,
    "R-squared = {}; adjusted R-squared = {}; root MSE = {}",
    optional_inference(result.r_squared),
    optional_inference(result.adjusted_r_squared),
    optional_inference(result.root_mse)
  )
  .unwrap();
  if let Some(log_likelihood) = result.gaussian_working_log_likelihood() {
    writeln!(output,
      "Gaussian working-model log likelihood = {} (ML variance RSS/N; not Bernoulli likelihood or robust/cross-family LR inference)",
      inference_number(log_likelihood)
    ).unwrap();
  }
  let factors = result
    .design_terms
    .iter()
    .filter_map(tabdat_domain::LinearDesignTerm::factor)
    .collect::<Vec<_>>();
  if !factors.is_empty() {
    output.push_str("Factor design: indicator contrasts on the estimation sample\n");
    for (variable, reference, levels) in factors {
      let reference = match reference {
        Some(reference) => reference.escape_debug().to_string(),
        None => "none (noconstant: every level estimated)".to_owned(),
      };
      writeln!(
        output,
        "{}\tlevels = {}\treference = {reference}\tcolumns follow the parameter table below",
        variable.escape_debug(),
        levels
          .iter()
          .map(|level| level.label().escape_debug().to_string())
          .collect::<Vec<_>>()
          .join(" "),
      )
      .unwrap();
    }
  }
  output.push_str("Parameter\tCoefficient\tStd. error\tStatistic\tP(two-sided)\n");
  for coefficient in &result.coefficients {
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}",
      coefficient.name.escape_debug(),
      inference_number(coefficient.value),
      optional_inference(coefficient.standard_error),
      optional_inference(coefficient.statistic),
      optional_inference(coefficient.p_value)
    )
    .unwrap();
  }
  if let Some(first_stage) = &result.first_stage {
    output.push_str(
      "Warning: coefficient p-values use conventional t inference, not weak-IV-robust inference. A separate joint test is available via estat ar (classical F or robust/cluster asymptotic chi-square).\n",
    );
    output.push_str(
      "First stage: conventional excluded-instrument partial F tests (relevance diagnostics only)\n",
    );
    output.push_str("Endogenous\tF(q, df)\tPartial R-squared\tShea partial R-squared\tP-value\n");
    for diagnostic in first_stage {
      writeln!(
        output,
        "{}\tF({}, {}) = {}\t{}\t{}\t{}",
        diagnostic.endogenous.escape_debug(),
        diagnostic.numerator_df,
        diagnostic.denominator_df,
        diagnostic
          .f_statistic
          .map(inference_number)
          .unwrap_or_else(|| "NA".to_owned()),
        optional_inference(diagnostic.partial_r_squared),
        optional_inference(diagnostic.shea_partial_r_squared),
        optional_inference(diagnostic.p_value)
      )
      .unwrap();
    }
  }
  output.push_str("NA = unavailable or undefined.\n");
  output
}

fn ttest_sample_row(output: &mut String, sample: &tabdat_domain::TtestGroupStats, n: &str) {
  writeln!(
    output,
    "{}\t{n}\t{}\t{}\t{}\t{}\t{}",
    sample.name.escape_debug(),
    inference_number(sample.mean),
    inference_number(sample.standard_error),
    inference_number(sample.standard_deviation),
    inference_number(sample.ci_lower),
    inference_number(sample.ci_upper)
  )
  .unwrap();
}

fn ttest(result: &tabdat_domain::TtestResult) -> String {
  let independent = result.by_variable.is_some();
  let mode = if result.is_paired {
    "paired"
  } else if independent {
    if result.is_welch {
      "Welch unequal-variance"
    } else {
      "pooled equal-variance"
    }
  } else {
    "one-sample"
  };
  let mut output = format!(
    "T test: {mode}\nVariable: {}",
    result.varname1.escape_debug()
  );
  if let Some(variable) = &result.varname2 {
    write!(output, "; paired variable: {}", variable.escape_debug()).unwrap();
  }
  if let Some(variable) = &result.by_variable {
    write!(output, "; by: {}", variable.escape_debug()).unwrap();
  }
  output.push('\n');
  output.push_str("Sample\tN\tMean\tStd. error\tStd. dev.\tCI lower (95%)\tCI upper (95%)\n");
  for sample in std::iter::once(&result.group1_stats)
    .chain(result.group2_stats.iter())
    .chain(result.combined_stats.iter())
  {
    ttest_sample_row(&mut output, sample, &sample.observations.to_string());
  }
  // Independent difference counts are legacy residual-df/zero values, not N.
  let difference_n = if independent {
    "NA".to_owned()
  } else {
    result.difference_stats.observations.to_string()
  };
  ttest_sample_row(&mut output, &result.difference_stats, &difference_n);
  if independent {
    writeln!(
      output,
      "Contrast: {} - {}",
      result.group1_stats.name.escape_debug(),
      result
        .group2_stats
        .as_ref()
        .map(|group| group.name.escape_debug().to_string())
        .unwrap_or_else(|| "NA".to_owned())
    )
    .unwrap();
    output.push_str("Difference N is not an observation count; use group N and reference df.\n");
  } else if result.is_paired {
    writeln!(
      output,
      "Contrast: {} - {}",
      result.varname1.escape_debug(),
      result.varname2.as_deref().unwrap_or("NA").escape_debug()
    )
    .unwrap();
  }
  writeln!(
    output,
    "Null {} = {}",
    if independent || result.is_paired {
      "difference"
    } else {
      "mean"
    },
    inference_number(result.null_value)
  )
  .unwrap();
  writeln!(
    output,
    "t reference; df = {}; t = {}",
    inference_number(result.degrees_of_freedom),
    inference_number(result.t_statistic)
  )
  .unwrap();
  writeln!(
    output,
    "P(left-tail) = {}; P(two-sided) = {}; P(right-tail) = {}",
    inference_number(result.p_left),
    inference_number(result.p_two),
    inference_number(result.p_right)
  )
  .unwrap();
  output.push_str("NA = unavailable, undefined, or not an observation count.\n");
  output
}

fn label_key(key: &tabdat_domain::LabelValue) -> String {
  match key {
    tabdat_domain::LabelValue::Integer(value) => format!("integer {value}"),
    tabdat_domain::LabelValue::Number(value) => format!("number {value:?}"),
    tabdat_domain::LabelValue::Text(value) => format!("text {value:?}"),
  }
}

fn label(result: &tabdat_domain::LabelResult) -> String {
  use tabdat_domain::LabelResultAction;
  let action = match result.action {
    LabelResultAction::Variable => "variable",
    LabelResultAction::Define => "define",
    LabelResultAction::Values => "values",
    LabelResultAction::List => "list",
    LabelResultAction::Drop => "drop",
  };
  let mut output = format!("Label {action}: {}\n", result.message.escape_debug());
  let Some(metadata) = &result.metadata else {
    output.push_str("No label metadata.\n");
    return output;
  };
  output.push_str("Variable labels:\n");
  if metadata.variable_labels.is_empty() {
    output.push_str("  (none)\n");
  }
  for (variable, text) in &metadata.variable_labels {
    writeln!(output, "  {variable:?} -> {text:?}").unwrap();
  }
  output.push_str("Attachments:\n");
  if metadata.attachments.is_empty() {
    output.push_str("  (none)\n");
  }
  for (variable, set) in &metadata.attachments {
    writeln!(output, "  {variable:?} -> {set:?}").unwrap();
  }
  output.push_str("Value-label sets:\n");
  if metadata.value_sets.is_empty() {
    output.push_str("  (none)\n");
  }
  for set in &metadata.value_sets {
    writeln!(output, "  {:?}:", set.name).unwrap();
    if set.mappings.is_empty() {
      output.push_str("    (none)\n");
    }
    for (key, text) in &set.mappings {
      writeln!(output, "    {} -> {text:?}", label_key(key)).unwrap();
    }
  }
  output
}

/// Present core workflow guidance or a packaged reference topic without execution.
pub fn render_interactive_help(topic: Option<&str>) -> Result<String, String> {
  match topic {
    None => Ok(concat!(
      "Interactive core workflow\n",
      "  Load local eager CSV/Parquet/Stata: use <path>\n",
      "  Inspect: status, describe, codebook [variables], summarize [variables], missing [variables], tabulate, count, head/tail\n",
      "  Transform: generate, replace, rename, sort/gsort, keep/drop/select, recode, encode/decode, label\n",
      "  Cohorts/layouts: sql ... into <name>, use <name>, join, append, reshape, collapse\n",
      "  Grouped EDA: by <keys>: count; by <keys>: summarize uses native means\n",
      "  Propensity scores: logit, predict ..., pr, psbalance, psmatch\n",
      "  Panel diagnostics: xtdes/xtdescribe, xtsum\n",
      "  Linear analysis: regress, predict, lincom, test\n",
      "  Mean comparisons: ttest x == 0; ttest x == y; ttest x, by(group) [welch]\n",
      "  Scripts/files: run <script.td>, save <file.parquet|file.dta>, export <file.csv>\n",
      "  Help: help [topic] or ?[topic]; example: help summarize\n",
      "  Leave: exit, quit, or EOF\n",
      "Supported forms/options are bounded; reference topics may include parser-only or future syntax.\n",
      "See SPEC.md for current limits. In capable terminals, Tab completes core commands/help topics, local use/run paths, bare use/append/join registered names, and basic bare/backtick EDA variable lists. Open a backtick to complete headers with spaces; embedded-backtick/control names are excluded.\n",
      "Path/variable prefixes are literal and case-sensitive; open a compatible quote for spaced paths. Piped input is not completed.\n",
      "Use sql \"\"\" to start a multiline query. Close with \"\"\" and optional into name. See help sql.\n",
      "Ctrl-C cancels pending input; executing-command cancellation is not supported.\n"
    ).to_owned()),
    Some(topic) => crate::catalog::help_topic_result(topic).map(|topic| format!(
      "Reference topic: supported forms/options are bounded; some syntax is parser-only or future. See SPEC.md.\n\n{}",
      topic.text)),
  }
}

fn render_summary_rows(rows: &[SummaryRow]) -> String {
  let mut output = String::from("Variable\tN\tMean\tStd. dev.\tMin\tMax\n");
  for row in rows {
    writeln!(
      output,
      "{}\t{}\t{}\t{}\t{}\t{}",
      row.variable.escape_debug(),
      row.count,
      optional_number(row.mean),
      optional_number(row.std_dev),
      row
        .minimum
        .as_ref()
        .map(cell)
        .unwrap_or_else(|| "NA".to_owned()),
      row
        .maximum
        .as_ref()
        .map(cell)
        .unwrap_or_else(|| "NA".to_owned()),
    )
    .unwrap();
  }
  output
}

fn render_psmatch_bootstrap(result: &tabdat_domain::PsMatchBootstrapResult) -> String {
  use tabdat_stats::matching::{MatchMethod, bootstrap::Spread};
  let b = &result.bootstrap;
  let predictors = result
    .predictors
    .iter()
    .map(|s| s.escape_debug().to_string())
    .collect::<Vec<_>>()
    .join(" ");
  let n = result.complete_indices.len();
  let mut out = format!(
    "IID pairs matching for {} by {}\nAssignment logit with intercept   {predictors}\nRows {}   complete {n}   excluded {}   comsup {}\nReplications {}   seed {}   {}\n",
    result.outcome.escape_debug(),
    result.treatment.escape_debug(),
    result.candidate_rows,
    result.candidate_rows - n,
    b.common_support,
    b.replications,
    b.seed,
    b.rng
  );
  for c in &b.comparisons {
    let method = match c.method {
      MatchMethod::Nearest => "Nearest".into(),
      MatchMethod::NearestFirst => "Nearest, first minimum".into(),
      MatchMethod::Radius { radius } => format!("Radius < {radius}"),
      MatchMethod::RadiusWithNearestFallback { radius, .. } => {
        format!("Radius < {radius}, nearest fallback")
      }
      MatchMethod::Kernel { bandwidth } => format!("Gaussian kernel h={bandwidth}"),
      MatchMethod::Strata {
        initial_blocks,
        alpha,
      } => format!("Strata K={initial_blocks} alpha={alpha}"),
    };
    let strategy = if c.fixed_scores_and_blocks {
      "fixed scores and blocks"
    } else {
      "refitted logit"
    };
    let m = &c.original;
    let _ = writeln!(
      out,
      "\n{method} ({strategy})\nOriginal matches   treated {}/{}   controls {}/{}   pairs {}",
      m.matched_treated, m.selected_treated, m.matched_controls, m.selected_controls, m.pairs
    );
    let mut row = |name: &str, value: f64, s: &Spread| {
      let ratio = s
        .original_over_sd
        .map(|x| format!("{x:.6}"))
        .unwrap_or_else(|| ".".into());
      let _ = writeln!(
        out,
        "{name}   observed {value:.6}   mean {:.6}   bias {:.6}\n  SD {:.6}   observed/SD {ratio}   p2.5 {:.6}   p97.5 {:.6}",
        s.mean, s.bias, s.sample_sd, s.p025, s.p975
      );
    };
    row("Equal treated", m.equal_treated, &c.equal_treated);
    if let (Some(y), Some(s)) = (m.pair_frequency, &c.pair_frequency) {
      row("Pair frequency", y, s);
    }
  }
  out.push_str("\nDescriptive draws only. SD uses B-1. Type 7 percentiles do not imply coverage.");
  if b
    .comparisons
    .iter()
    .any(|c| matches!(c.method, MatchMethod::Nearest))
  {
    out.push_str("\nThe usual IID bootstrap can fail for nearest-neighbor inference.");
  }
  out
}

fn render_psmatch(result: &tabdat_domain::PsMatchResult) -> String {
  use tabdat_stats::matching::{Contrast, MatchMethod, MatchStatus, NearestTies};
  let b = &result.matching;
  let complete = result.complete_indices.len();
  let method = match b.method {
    MatchMethod::Nearest => "Nearest, equal split across exact ties".to_string(),
    MatchMethod::NearestFirst => "Nearest, first tied control in active row order".to_string(),
    MatchMethod::Radius { radius } => format!("Radius, distance < {radius}"),
    MatchMethod::RadiusWithNearestFallback { radius, ties } => {
      let choice = match ties {
        NearestTies::All => "equal shares for ties",
        NearestTies::First => "first tied control in active row order",
      };
      format!("Radius, distance < {radius}, nearest fallback with {choice}")
    }
    MatchMethod::Kernel { bandwidth } => format!("Gaussian kernel, bandwidth {bandwidth}"),
    MatchMethod::Strata {
      initial_blocks,
      alpha,
    } => format!("Stratification, initial blocks {initial_blocks}, alpha {alpha}"),
  };
  let mut out = format!(
    "Matched outcome {} by {} using {}\n{method}\nRows {}   incomplete {}   outside support {}   comsup {}\nTreated range [{:.9}, {:.9}]   pairs {}\nMatched treated {} of {}   distinct matched controls {} of {}\n",
    result.outcome.escape_debug(),
    result.treatment.escape_debug(),
    result.score.escape_debug(),
    result.candidate_rows,
    result.candidate_rows - complete,
    complete - b.selected_treated - b.selected_controls,
    b.common_support,
    b.treated_minimum,
    b.treated_maximum,
    b.pairs,
    b.matched_treated,
    b.selected_treated,
    b.matched_controls,
    b.selected_controls
  );
  if let Some(fallback) = b.fallback_treated {
    let _ = writeln!(
      out,
      "Treated using nearest fallback {fallback} of {}",
      b.selected_treated
    );
  }
  if matches!(
    b.method,
    MatchMethod::Nearest
      | MatchMethod::NearestFirst
      | MatchMethod::RadiusWithNearestFallback { .. }
  ) {
    let ties = b
      .observations
      .iter()
      .filter(|x| {
        x.treated
          && x.nearest_fallback != Some(false)
          && x.nearest_candidates.unwrap_or(x.partners) > 1
      })
      .count();
    let _ = writeln!(out, "Treated with tied nearest controls {ties}");
  }
  let number = |x: Option<f64>| x.map_or_else(|| "-".into(), |v| format!("{v:.6}"));
  let mut report = |name: &str, c: &Contrast| {
    let _ = writeln!(
      out,
      "{name}\n  Treated mean {:.6}   control mean {:.6}   difference {:.6}\n  Effective controls {:.3}   largest control share {:.6}\n  Fixed-weight SE {}   difference/SE {}",
      c.treated_mean,
      c.control_mean,
      c.difference,
      c.effective_controls,
      c.largest_control_share,
      number(c.fixed_weight_se),
      number(c.difference_over_se)
    );
    if let Some(ai_se) = c.abadie_imbens_se {
      let _ = writeln!(
        out,
        "  Abadie-Imbens SE {:.6}   z {}   p-value {}",
        ai_se,
        number(c.abadie_imbens_z),
        number(c.abadie_imbens_p_value)
      );
    }
  };
  report("Equal weight per matched treated unit", &b.equal_treated);
  if let Some(raw) = &b.pair_frequency {
    report(
      "Control weights by raw pair frequency (separate comparison)",
      raw,
    );
  }
  if let Some(table) = &b.stratification {
    let _ = writeln!(
      out,
      "Full-sample grid {} intervals   {} supported after selection",
      table.final_intervals,
      table
        .blocks
        .iter()
        .filter(|v| v.difference.is_some())
        .count()
    );
    if result.detail {
      out.push_str("Block   Controls   Treated   Difference   Fixed-weight SE\n");
      for cell in &table.blocks {
        let _ = writeln!(
          out,
          "{}   {}   {}   {}   {}",
          cell.index,
          cell.controls,
          cell.treated,
          number(cell.difference),
          number(cell.fixed_weight_se)
        );
      }
    }
  }
  if result.detail {
    out.push_str(
      "Row (one-based)   Arm   Status   Partners   Share   Frequency share   Matched mean\n",
    );
    for (index, unit) in result.complete_indices.iter().zip(&b.observations) {
      let status = match unit.status {
        MatchStatus::Matched if unit.nearest_fallback == Some(true) => "matched (nearest fallback)",
        MatchStatus::Matched => "matched",
        MatchStatus::Unmatched => "unmatched",
        MatchStatus::OutsideSupport => "outside",
      };
      let _ = writeln!(
        out,
        "{}   {}   {}   {}   {:.6e}   {}   {}",
        index + 1,
        if unit.treated { "treated" } else { "control" },
        status,
        unit.partners,
        unit.weight,
        number(unit.frequency_weight),
        number(unit.control_mean)
      );
    }
  }
  if matches!(b.method, MatchMethod::Kernel { .. }) {
    out.push_str("Kernel uncertainty is unavailable in this comparison.\n");
  } else {
    out.push_str("SEs hold scores, selection and weights fixed. A singleton contributing arm leaves SE unavailable.\n");
  }
  out.push_str("Descriptive contrasts only. Causal identification and valid matching inference require further assumptions.\n");
  out
}

fn render_psbalance(result: &tabdat_domain::PsBalanceResult) -> String {
  use tabdat_stats::propensity::TestStatus;
  let b = &result.balance;
  let complete = result.complete_indices.len();
  let n = b.controls + b.treated;
  let mut out = format!(
    "Propensity score balance for {} by {}\nRows {}   incomplete {}   outside support {}   used {} ({} controls, {} treated)\nTreated range [{:.9}, {:.9}]   comsup {}   alpha {}\nIntervals {} -> {}   occupied {}   score mean {:.7}   SD {:.7}\n",
    result.score.escape_debug(),
    result.treatment.escape_debug(),
    result.candidate_rows,
    result.candidate_rows - complete,
    complete - n,
    n,
    b.controls,
    b.treated,
    b.treated_minimum,
    b.treated_maximum,
    b.common_support,
    b.alpha,
    b.initial_blocks,
    b.final_intervals,
    b.blocks.len(),
    b.summary.mean,
    b.summary.standard_deviation
  );
  let _ = writeln!(
    out,
    "Highest occupied interval {}   unavailable tests (score {}, covariates {})",
    b.blocks.last().map_or(0, |block| block.index),
    b.blocks
      .iter()
      .filter(|block| block.score.p_value.is_none())
      .count(),
    b.blocks
      .iter()
      .flat_map(|block| &block.covariates)
      .filter(|test| test.p_value.is_none())
      .count()
  );
  let status = |s| match s {
    TestStatus::Tested => "tested",
    TestStatus::MissingArm => "missing arm",
    TestStatus::Insufficient => "insufficient",
    TestStatus::NoWithinVariation => "no within variation",
  };
  let number = |x: Option<f64>| x.map_or_else(|| "-".into(), |v| format!("{v:.6e}"));
  if result.detail {
    for (&pct, &value) in b.summary.percentiles.iter().zip(&b.summary.type_2) {
      let _ = writeln!(out, "  p{pct:02} (type 2) {value:.8}");
    }
    let _ = writeln!(
      out,
      "  variance {:.8}   skewness {}   kurtosis {}",
      b.summary.variance,
      number(b.summary.skewness),
      number(b.summary.kurtosis)
    );
    for split in &b.splits {
      let _ = writeln!(
        out,
        "  split [{:.8}, {:.8}] at {:.8}   p={:.6e}",
        split.lower, split.upper, split.midpoint, split.p_value
      );
    }
  }
  out.push_str("Block       Lower       Upper   Control   Treated       Score p   Untested   Rejected covariates\n");
  for block in &b.blocks {
    let untested = block
      .covariates
      .iter()
      .filter(|c| c.rejected.is_none())
      .count();
    let rejected = block
      .covariates
      .iter()
      .zip(&result.covariates)
      .filter(|(c, _)| c.rejected == Some(true))
      .map(|(_, name)| name.escape_debug().to_string())
      .collect::<Vec<_>>()
      .join(", ");
    let score_p = block
      .score
      .p_value
      .map_or_else(|| status(block.score.status).into(), |p| format!("{p:.6e}"));
    let _ = writeln!(
      out,
      "{:>5} {:>11.7} {:>11.7} {:>9} {:>9} {:>13} {:>10}   {}",
      block.index,
      block.lower,
      block.upper,
      block.controls,
      block.treated,
      score_p,
      untested,
      if rejected.is_empty() { "-" } else { &rejected }
    );
    if result.detail {
      out.push_str(
        "  Variable   Control mean   Treated mean   Difference   Pooled SE   t   df   p   Status\n",
      );
      for (name, test) in std::iter::once((&result.score, &block.score))
        .chain(result.covariates.iter().zip(&block.covariates))
      {
        let _ = writeln!(
          out,
          "  {}   {}   {}   {}   {}   {}   {}   {}   {}",
          name.escape_debug(),
          number(test.control_mean),
          number(test.treated_mean),
          number(test.difference),
          number(test.standard_error),
          number(test.statistic),
          test.df.map_or_else(|| "-".into(), |v| v.to_string()),
          number(test.p_value),
          if test.rejected == Some(true) {
            "rejected"
          } else {
            status(test.status)
          }
        );
      }
    }
  }
  out.push_str(
    "Pooled two-sided tests, treated minus control. Non-rejection does not establish balance.\n",
  );
  out
}

fn render_xtsum_rows(result: &XtSumResult) -> String {
  let mut output = format!(
    "Panel identifier: {}\nVariable\tComponent\tN/n/T\tMean\tStd. dev.\tMin\tMax\n",
    result.id_variable.escape_debug()
  );
  for row in &result.rows {
    writeln!(
      output,
      "{}\toverall\tN={}\t{}\t{}\t{}\t{}",
      row.variable.escape_debug(),
      row.overall_n,
      optional_number(row.overall_mean),
      optional_number(row.overall_sd),
      optional_number(row.overall_min),
      optional_number(row.overall_max),
    )
    .unwrap();
    writeln!(
      output,
      "\tbetween\tn={}\t\t{}\t{}\t{}",
      row.between_n,
      optional_number(row.between_sd),
      optional_number(row.between_min),
      optional_number(row.between_max),
    )
    .unwrap();
    writeln!(
      output,
      "\twithin\tT-bar={}\t\t{}\t{}\t{}",
      optional_number(row.mean_t),
      optional_number(row.within_sd),
      optional_number(row.within_min),
      optional_number(row.within_max),
    )
    .unwrap();
  }
  output
}

fn render_xtdes_distribution(distribution: &XtDesCountDistribution) -> String {
  format!(
    "min={} p5={} p25={} p50={} p75={} p95={} max={}",
    distribution
      .minimum
      .map_or_else(|| "NA".to_owned(), |value| value.to_string()),
    optional_number(distribution.p5),
    optional_number(distribution.p25),
    optional_number(distribution.p50),
    optional_number(distribution.p75),
    optional_number(distribution.p95),
    distribution
      .maximum
      .map_or_else(|| "NA".to_owned(), |value| value.to_string()),
  )
}

fn render_xtdes(result: &XtDesResult) -> String {
  let mut output = format!(
    "Panel identifier: {}\nPanel range: {} to {}\nTime variable: {}\nObservations={} panels={} periods={}\nTime range: {} to {}\nBalanced on observed time grid: {}\nDuplicate panel-time pairs={} extra rows={} missing panel-periods={}\nT_i (rows): {}\nDistinct periods per panel: {}\nTime values: [{}]\n",
    result.id_variable.escape_debug(),
    result
      .panel_min
      .as_ref()
      .map(cell)
      .unwrap_or_else(|| "NA".to_owned()),
    result
      .panel_max
      .as_ref()
      .map(cell)
      .unwrap_or_else(|| "NA".to_owned()),
    result.time_variable.escape_debug(),
    result.observation_count,
    result.panel_count,
    result.period_count,
    result
      .time_min
      .as_ref()
      .map(cell)
      .unwrap_or_else(|| "NA".to_owned()),
    result
      .time_max
      .as_ref()
      .map(cell)
      .unwrap_or_else(|| "NA".to_owned()),
    result
      .balanced
      .map_or("undefined", |balanced| if balanced { "yes" } else { "no" }),
    result.duplicate_key_pairs,
    result.extra_pair_observations,
    result.missing_panel_periods,
    render_xtdes_distribution(&result.observations_per_panel),
    render_xtdes_distribution(&result.periods_per_panel),
    result
      .time_values
      .iter()
      .map(cell)
      .collect::<Vec<_>>()
      .join(","),
  );
  writeln!(
    output,
    "Participation patterns: {} distinct; returned {}; omitted {}",
    result.distinct_pattern_count,
    result.patterns.len(),
    result.omitted_pattern_count
  )
  .unwrap();
  output.push_str("Pattern counts-by-period\tPanels\tPercent\tCumulative %\tPeriods\tRows/panel\n");
  for pattern in &result.patterns {
    writeln!(
      output,
      "[{}]\t{}\t{}\t{}\t{}\t{}",
      pattern
        .counts_by_period
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(","),
      pattern.panel_count,
      optional_number(Some(pattern.percent)),
      optional_number(Some(pattern.cumulative_percent)),
      pattern.periods_observed,
      pattern.observations_per_panel,
    )
    .unwrap();
  }
  output
}

fn line_plot(result: &tabdat_domain::LinePlotResult) -> String {
  let mut output = format!(
    "SVG line plot saved to {} ({} x {})\nCandidate rows = {}. Horizontal axis = {}.\n",
    result.path.to_string_lossy().escape_debug(),
    result.width,
    result.height,
    result.candidate_rows,
    result.x_variable.escape_debug(),
  );
  for series in &result.lines {
    writeln!(
      output,
      "{}   {} finite vertices, {} omitted rows",
      series.variable.escape_debug(),
      series.point_count,
      series.omitted_rows
    )
    .unwrap();
  }
  output.push_str("Lines use ascending x and original row order for ties. Missing values at finite x break a line. SVG metadata includes float64 coordinates and source row indices.\n");
  output
}

fn plot_artifact(result: &tabdat_domain::PlotArtifactResult) -> String {
  let mut output = format!(
    "SVG scatter saved to {} ({} x {})\nCandidate rows = {}; scatter {} versus {}: finite points = {}; omitted missing/nonfinite = {}\n",
    result.path.to_string_lossy().escape_debug(),
    result.width,
    result.height,
    result.candidate_rows,
    result.scatter.variable.escape_debug(),
    result.x_variable.escape_debug(),
    result.scatter.point_count,
    result.scatter.omitted_rows,
  );
  for line in &result.lines {
    writeln!(
      output,
      "Overlaid line {}: finite vertices = {}; omitted missing/nonfinite = {}",
      line.variable.escape_debug(),
      line.point_count,
      line.omitted_rows
    )
    .unwrap();
  }
  output.push_str("Line order: ascending x, then original candidate-row index; missing line values break paths.\nCoordinates: float64 conversions, not lossless wide-integer/decimal identities; no [0,1] clipping.\n");
  writeln!(output,"Display-only y jitter amplitude = {} outcome units; deterministic row-index pattern, not RNG state.",result.jitter_y).unwrap();
  output
}

fn append_difference_gmm_serial_tests(
  output: &mut String,
  tests: &[tabdat_stats::DifferenceGmmSerialTest],
) {
  output.push_str("Arellano–Bond residual serial correlation\nOrder\tPairs\tz\tP(two-sided)\n");
  let field = |value: Option<f64>| value.map_or_else(|| ".".into(), |value| value.to_string());
  for test in tests {
    writeln!(
      output,
      "{}\t{}\t{}\t{}",
      test.order,
      test.pairs,
      field(test.statistic),
      field(test.p_value),
    )
    .unwrap();
  }
}

fn histogram_artifact(result: &tabdat_domain::HistogramArtifactResult) -> String {
  let mut output = format!(
    "SVG histogram saved to {} ({} x {})\n{}: {} finite of {} candidate rows, {} omitted. Vertical scale: {}.\n",
    result.path.to_string_lossy().escape_debug(),
    result.width,
    result.height,
    result.variable.escape_debug(),
    result.finite_rows,
    result.candidate_rows,
    result.omitted_rows,
    if result.density { "density" } else { "count" },
  );
  if result.discrete {
    output.push_str("Discrete unit bins centred on integers.\n");
  }
  if let Some(curve) = &result.kernel_density {
    writeln!(
      output,
      "Epanechnikov density with bandwidth {} on {} points. No boundary correction.",
      curve.bandwidth,
      curve.points.len()
    )
    .unwrap();
  }
  output.push_str("Lower edge\tUpper edge\tCount\tDensity\n");
  for bin in &result.bins {
    writeln!(
      output,
      "{}\t{}\t{}\t{}",
      bin.lower, bin.upper, bin.count, bin.density
    )
    .unwrap();
  }
  output
}

fn quantile_slope_plot(result: &tabdat_domain::QuantileSlopePlotResult) -> String {
  let analysis = &result.analysis;
  let (candidate_rows, dropped_rows) = analysis
    .sample
    .as_ref()
    .map_or((analysis.observation_count, 0), |sample| {
      (sample.total_observations, sample.dropped_observations)
    });
  let mut bands = if analysis.simultaneous_coverage {
    format!(
      "Approximate simultaneous 95% sup-t bands for one slope on {} requested quantiles only.\nCritical value = {} from the empirical 95th percentile of paired maxima (type 1).",
      analysis.points.len(),
      inference_number(analysis.critical_value)
    )
  } else {
    "Pointwise 95% normal-approximation bands use estimate ± 1.96 bootstrap SE; no simultaneous-coverage guarantee.".to_owned()
  };
  if let (Some(key), Some(count)) = (&analysis.cluster_variable, analysis.cluster_count) {
    write!(
      bands,
      "\nWhole-cluster pairs on {} (G = {}). Assumes many independent groups.",
      key.escape_debug(),
      count
    )
    .unwrap();
  }
  let mut output = format!(
    "SVG quantile slope plot saved to {} ({} x {})\nOutcome: {}; coefficient: {}; N = {}; candidate rows = {}; excluded joint missing/nonfinite = {}; quantiles = {:?}; replications = {}; seed = {}; RNG = {}\n{bands}\nOLS slope on the same sample = {}\n",
    result.path.to_string_lossy().escape_debug(),
    result.width,
    result.height,
    analysis.outcome.escape_debug(),
    analysis.coefficient.escape_debug(),
    analysis.observation_count,
    candidate_rows,
    dropped_rows,
    analysis.quantiles,
    analysis.replications,
    analysis.seed,
    analysis.rng,
    inference_number(analysis.ols_coefficient),
  );
  for point in &analysis.points {
    writeln!(
      output,
      "tau = {}: estimate = {}; SE = {}; 95% band = [{}, {}]",
      inference_number(point.quantile),
      inference_number(point.estimate),
      inference_number(point.standard_error),
      inference_number(point.lower),
      inference_number(point.upper)
    )
    .unwrap();
  }
  output
}

fn clad_report(r: &tabdat_stats::CladResult) -> String {
  let dropped = r.sample.as_ref().map_or(0, |s| s.dropped_observations);
  let boundary = if r.drop_boundary { "drop" } else { "keep" };
  let mut out = format!(
    "Lower-censored LAD (local iterative fit) of {} on {}\nLower limit = {}. Boundary rule = {boundary}.\nComplete N = {}, excluded = {}, censored = {}, final LAD rows = {}\n",
    r.outcome.escape_debug(),
    r.predictor.escape_debug(),
    r.lower_limit,
    r.observation_count,
    dropped,
    r.censored_count,
    r.final_observation_count
  );
  writeln!(out, "Pass\tN\tAt limit\tTrimmed\tIntercept\tSlope").unwrap();
  for (i, p) in r.passes.iter().enumerate() {
    writeln!(
      out,
      "{}\t{}\t{}\t{}\t{}\t{}",
      i + 1,
      p.observation_count,
      p.boundary_count,
      p.trimmed_count,
      p.intercept,
      p.slope
    )
    .unwrap();
  }
  writeln!(
    out,
    "Final LAD pseudo R2 = {}. Full censored absolute loss = {}.",
    optional_inference(r.final_pseudo_r_squared),
    r.fitted.absolute_loss
  )
  .unwrap();
  writeln!(out,"IID pairs B = {}, seed = {}. 95% intervals use t({}), type-2 percentiles and bias correction (BC).",r.replications,r.seed,r.symmetric_df).unwrap();
  for c in &r.coefficients {
    writeln!(
      out,
      "{}\tEstimate = {}\tBias = {}\tSE = {}",
      c.name.escape_debug(),
      c.estimate,
      c.bias,
      c.standard_error
    )
    .unwrap();
    writeln!(
      out,
      "  Symmetric [{}, {}]  Percentile [{}, {}]",
      c.symmetric_interval[0],
      c.symmetric_interval[1],
      c.percentile_interval[0],
      c.percentile_interval[1]
    )
    .unwrap();
    if let Some([l, h]) = c.bias_corrected_interval {
      writeln!(out, "  BC [{l}, {h}]").unwrap();
    } else {
      out.push_str("  BC unavailable (no interior fraction below the estimate).\n");
    }
  }
  let affected = r.draws.iter().filter(|d| d.removed_above_limit > 0).count();
  writeln!(out,"Removed rows above the limit at convergence = {}. Bootstrap samples with such rows = {affected} of {}.",r.removed_above_limit,r.replications).unwrap();
  if let Some(other) = &r.better_pair_line {
    writeln!(out,"Warning. A competing line through two observations has lower full loss {} (intercept {}, slope {}).",other.absolute_loss,other.intercept,other.slope).unwrap();
  }
  out.push_str("Trimming can stop at a local solution. Intervals describe this fitting rule. Use predict target, median for the clipped median.\n");
  out
}

fn quantile_bootstrap_report(result: &tabdat_stats::QuantileBootstrapResult) -> String {
  let mut text = quantile_bootstrap_summary(result);
  text.push_str("Active data and retained fit unchanged.\n");
  text
}

fn quantile_bootstrap_summary(result: &tabdat_stats::QuantileBootstrapResult) -> String {
  let mut text = if let Some(cluster_count) = result.cluster_count {
    format!(
      "Joint whole-cluster pairs-bootstrap quantiles: {}\nN = {}; clusters = {}; cluster variable = {}; quantiles = {:?}; replications = {}; seed = {}; RNG = {}\nEach replication draws G clusters with replacement and keeps all retained cluster rows; replicate N ranges from {} to {}.\nFull joint covariance uses common cluster draws and B-1 denominator.\nAssumes independent sampled clusters with many-cluster asymptotics; not survey or few-cluster inference.\n95% marginal percentile intervals (R type7); no simultaneous coverage or marginal coefficient p-values\n",
      result.outcome,
      result.observation_count,
      cluster_count,
      result
        .cluster_variable
        .as_deref()
        .unwrap_or("(unspecified)"),
      result.quantiles,
      result.replications,
      result.seed,
      result.rng,
      result
        .replicate_observation_counts
        .as_ref()
        .and_then(|counts| counts.iter().min())
        .unwrap_or(&0),
      result
        .replicate_observation_counts
        .as_ref()
        .and_then(|counts| counts.iter().max())
        .unwrap_or(&0),
    )
  } else {
    format!(
      "Joint IID pairs-bootstrap quantiles: {}\nN = {}; quantiles = {:?}; replications = {}; seed = {}; RNG = {}\nFull joint covariance uses common row draws and B-1 denominator.\n95% marginal percentile intervals (R type7); no simultaneous coverage or marginal coefficient p-values\n",
      result.outcome,
      result.observation_count,
      result.quantiles,
      result.replications,
      result.seed,
      result.rng
    )
  };
  for b in &result.coefficients {
    let _ = writeln!(
      text,
      "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]",
      b.name,
      inference_number(b.estimate),
      inference_number(b.bootstrap_mean),
      inference_number(b.bias),
      inference_number(b.standard_error),
      inference_number(b.ci_lower),
      inference_number(b.ci_upper)
    );
  }
  if let Some(c) = &result.contrast {
    let _ = writeln!(
      text,
      "Contrast {}: q{} minus q{}; difference = {}; bootstrap SE = {}",
      c.parameter,
      c.upper_quantile,
      c.lower_quantile,
      inference_number(c.estimate),
      c.standard_error
        .map_or_else(|| "unavailable".into(), inference_number)
    );
    if let Some(reason) = &c.inference_unavailable_reason {
      let _ = writeln!(text, "Contrast normal inference unavailable: {reason}");
    } else {
      let _ = writeln!(
        text,
        "H0: difference = 0; asymptotic normal z = {}; two-sided p = {}; 95% normal CI = [{}, {}]. B-1 is the bootstrap covariance divisor, not Student-t degrees of freedom.",
        inference_number(c.statistic.unwrap()),
        inference_number(c.p_value.unwrap()),
        inference_number(c.ci_lower.unwrap()),
        inference_number(c.ci_upper.unwrap())
      );
    }
  }
  if result.cluster_count.is_none() {
    text.push_str("IID complete-row pairs. No cluster or survey inference. ");
  }
  text.push_str("Failed draws stop the bootstrap. ");
  text
}

fn cluster_bootstrap_report(result: &tabdat_domain::ClusterBootstrapOlsResult) -> String {
  let text = bootstrap_report(&result.bootstrap, true);
  format!(
    "{text}Clusters = {}; first-seen sample order; replicate N range = {}..{}; few-cluster/nominal-coverage guarantees are unavailable.\n",
    result.cluster_count,
    result.replicate_observation_counts.iter().min().unwrap(),
    result.replicate_observation_counts.iter().max().unwrap()
  )
}

fn pooled_pivot_stability_report(r: &tabdat_stats::PooledPivotStabilityResult) -> String {
  let mut text = format!(
    "Gaussian pooled-pivot GEE resampling diagnostic for {}\nN = {}, entities = {}, seed = {}, RNG = {}\nAttempts = {}, converged = {}, failed = {}, same score periods as original = {}\nOriginal score rows = {}, scale = {}\n",
    r.outcome.escape_debug(),
    r.observation_count,
    r.cluster_labels.len(),
    r.seed,
    r.rng,
    r.replications,
    r.successful,
    r.failed,
    r.same_score_periods,
    r.original.score_observation_count,
    inference_number(r.original.phi)
  );
  for (name, &value) in r.parameter_names.iter().zip(&r.original.coefficients) {
    writeln!(
      text,
      "Original {}\t{}",
      name.escape_debug(),
      inference_number(value)
    )
    .unwrap();
  }
  text.push_str("Time\tOriginal score period\tSelected among converged attempts\n");
  for (time, count) in r.time_values.iter().zip(&r.period_selection_counts) {
    let original = if r.original.score_time_values.contains(time) {
      "yes"
    } else {
      "no"
    };
    writeln!(text, "{time}\t{original}\t{count}").unwrap();
  }
  let mut failures = std::collections::BTreeMap::new();
  for attempt in &r.attempts {
    if let tabdat_stats::PooledPivotAttempt::Failed { reason } = attempt {
      *failures.entry(reason).or_insert(0usize) += 1;
    }
  }
  for (reason, count) in failures {
    writeln!(text, "Failed attempts = {count}\t{}", reason.escape_debug()).unwrap();
  }
  text.push_str("Selection counts condition on convergence. No redraws, bootstrap SEs or intervals. JSON records every attempt.\n");
  text
}

fn ar1_gee_bootstrap_report(result: &tabdat_stats::Ar1GaussianGeeBootstrapResult) -> String {
  let mut text = format!(
    "Whole-entity pairs bootstrap, Gaussian AR(1) GEE: {}\nN = {}; entities = {}; periods = {}; replications = {}; seed = {}; RNG = {}\nOriginal rho = {}; original Pearson scale = {}\nB-1 covariance and 95% percentile intervals (R type 7).\n",
    result.outcome.escape_debug(),
    result.observation_count,
    result.cluster_labels.len(),
    result.time_values.len(),
    result.replications,
    result.seed,
    result.rng,
    inference_number(result.original_rho),
    inference_number(result.original_phi),
  );
  for coefficient in &result.coefficients {
    writeln!(
      text,
      "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]",
      coefficient.name.escape_debug(),
      inference_number(coefficient.estimate),
      inference_number(coefficient.bootstrap_mean),
      inference_number(coefficient.bias),
      inference_number(coefficient.standard_error),
      inference_number(coefficient.ci_lower),
      inference_number(coefficient.ci_upper),
    )
    .unwrap();
  }
  text.push_str(
    "The refit estimates scale and correlation for each draw; any failed draw aborts the report.\n",
  );
  text
}

fn exchangeable_gee_bootstrap_report(
  result: &tabdat_stats::ExchangeableGaussianGeeBootstrapResult,
) -> String {
  let mut text = format!(
    "Whole-entity pairs bootstrap, Gaussian exchangeable GEE: {}\nN = {}; entities = {}; replications = {}; seed = {}; RNG = {}\nOriginal rho = {}; original Pearson scale = {}\nB-1 covariance and 95% percentile intervals (R type7).\n",
    result.outcome.escape_debug(),
    result.observation_count,
    result.cluster_labels.len(),
    result.replications,
    result.seed,
    result.rng,
    inference_number(result.original_rho),
    inference_number(result.original_phi),
  );
  for coefficient in &result.coefficients {
    writeln!(
      text,
      "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]",
      coefficient.name.escape_debug(),
      inference_number(coefficient.estimate),
      inference_number(coefficient.bootstrap_mean),
      inference_number(coefficient.bias),
      inference_number(coefficient.standard_error),
      inference_number(coefficient.ci_lower),
      inference_number(coefficient.ci_upper),
    )
    .unwrap();
  }
  text.push_str("The refit estimates scale, correlation and coefficients for each draw; any failed draw aborts the report without redraw. Unbalanced entities and singletons are retained when the point-fit pair and group-count guards pass. No time key is used. Data, reports and the retained fit are unchanged.\n");
  text
}

fn bootstrap_report(result: &tabdat_domain::BootstrapOlsResult, whole_cluster: bool) -> String {
  let kind = if whole_cluster {
    "Whole-cluster"
  } else {
    "IID"
  };
  let mut text = format!(
    "{kind} pairs-bootstrap OLS: {}\nN = {}; replications = {}; seed = {}; RNG = {}\n95% percentile intervals (R type7); no analytic t/normal p-values\n",
    result.outcome.escape_debug(),
    result.observation_count,
    result.replications,
    result.seed,
    result.rng
  );
  for b in &result.coefficients {
    writeln!(
      text,
      "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]",
      b.name.escape_debug(),
      inference_number(b.estimate),
      inference_number(b.bootstrap_mean),
      inference_number(b.bias),
      inference_number(b.standard_error),
      inference_number(b.ci_lower),
      inference_number(b.ci_upper)
    )
    .unwrap();
  }
  append_bootstrap_ratios(&mut text, &result.coefficients, result.predictors.len());
  text.push_str(if whole_cluster {
    "Resamples whole clusters with replacement; retains within-cluster rows. Not residual, wild or automatic FE/RE bootstrap. "
  } else {
    "Resamples complete rows independently; not a cluster or residual bootstrap. "
  });
  text.push_str("Data and the retained fit are unchanged.\n");
  text
}

// Keep the complete ordered matrices beside their separate scale/DF labels.
fn joint_panel_hausman(result: &tabdat_stats::JointPanelHausmanResult) -> String {
  let mut output = format!(
    "Classical joint panel FE–RE Hausman covariance-difference test\nOutcome: {}; groups({}) = {}; N = {}; selected group size {}..{}; singletons = {}\nOriginal-design candidate N = {}; excluded = {}\nRE component method: {:?}; covariance scale: {}\nFE residual scale = {} (DF {}); RE residual scale = {} (DF {})\n",
    result.outcome.escape_debug(),
    result.entity_variable.escape_debug(),
    result.group_count,
    result.observation_count,
    result.minimum_group_size,
    result.maximum_group_size,
    result.singleton_groups,
    result.candidate_observation_count,
    result.dropped_observation_count,
    result.re_component_method,
    result.covariance_scale_convention,
    result.fe_residual_scale,
    result.fe_residual_df,
    result.re_residual_scale,
    result.re_residual_df,
  );
  output.push_str("Slope\tFE\tRE\tDifference\n");
  for (i, name) in result.predictor_names.iter().enumerate() {
    writeln!(
      output,
      "{}\t{}\t{}\t{}",
      name.escape_debug(),
      result.fe_coefficients[i],
      result.re_coefficients[i],
      result.differences[i]
    )
    .unwrap();
  }
  for (label, matrix) in [
    ("FE covariance", &result.fe_covariance),
    ("RE covariance", &result.re_covariance),
    ("FE minus RE covariance", &result.covariance_difference),
  ] {
    writeln!(output, "{label} (slope order above):").unwrap();
    for row in matrix {
      writeln!(
        output,
        "{}",
        row
          .iter()
          .map(|v| inference_number(*v))
          .collect::<Vec<_>>()
          .join("\t")
      )
      .unwrap();
    }
  }
  writeln!(
    output,
    "Chi-square({}) = {}; asymptotic p = {}\nMinimum parent-scaled Cholesky pivot = {}\n{}",
    result.df,
    inference_number(result.statistic),
    inference_number(result.p_value),
    result.minimum_scaled_cholesky_pivot,
    result.assumptions
  )
  .unwrap();
  output
}

/// Render owned execution results without recomputing data or statistics.
/// Exhaustive matching makes a new result variant require an explicit display decision.
pub fn render_execution_result(result: &ExecutionResult) -> String {
  match result {
    ExecutionResult::EstimateStore(result) => format!(
      "Stored fit report {} ({}) — {} reports; active fit unchanged.\n",
      result.name.escape_debug(),
      result.estimator.escape_debug(),
      result.stored_count
    ),
    ExecutionResult::EstimateDrop(result) => format!(
      "Dropped fit reports {}; {} remain; active fit unchanged.\n",
      result.names.join(", ").escape_debug(),
      result.stored_count
    ),
    ExecutionResult::EstimateTable(result) => crate::estimate_table::render_estimate_table(result),
    ExecutionResult::Clad(result) => clad_report(result),
    ExecutionResult::Quantile(result) => {
      let mut text = format!(
        "Conditional quantile regression: {} at tau={}\nN = {}; check loss = {}; pseudo R2 = {}\n",
        result.outcome.escape_debug(),
        result.quantile,
        result.observation_count,
        inference_number(result.check_loss),
        result
          .pseudo_r_squared
          .map(inference_number)
          .unwrap_or_else(|| "unavailable".into())
      );
      if let Some(s) = &result.sandwich {
        if let (Some(key), Some(g), Some(min), Some(max)) = (
          &s.cluster_variable,
          s.cluster_count,
          s.min_cluster_size,
          s.max_cluster_size,
        ) {
          writeln!(text,"Cluster-robust CR0 sandwich by {}. G = {g}, cluster sizes {min} to {max}. Assumes many independent clusters.",key.escape_debug()).unwrap();
        } else {
          writeln!(
            text,
            "Heteroskedasticity-robust HC0 sandwich. Assumes independent observations."
          )
          .unwrap();
        }
        writeln!(text, "Uniform kernel, Hall-Sheather bandwidth, asymptotic normal 95% intervals. No finite-sample correction.").unwrap();
        if let Some(sample) = &result.sample {
          writeln!(
            text,
            "Candidate rows = {}, dropped = {}",
            sample.total_observations, sample.dropped_observations
          )
          .unwrap();
        }
      } else {
        writeln!(text,"IID location errors assumed; Hall-Sheather residual-spacing covariance, asymptotic normal 95% intervals.").unwrap();
      }
      for b in &result.coefficients {
        writeln!(
          text,
          "{}: estimate = {}; SE = {}; z = {}; p = {}; 95% CI = [{}, {}]",
          b.name.escape_debug(),
          inference_number(b.value),
          inference_number(b.standard_error),
          inference_number(b.statistic),
          inference_number(b.p_value),
          inference_number(b.ci_lower),
          inference_number(b.ci_upper)
        )
        .unwrap();
      }
      if let Some(s) = &result.sandwich {
        writeln!(text,"Raw MAD = {}, residual bandwidth = {}, local residuals = {}, bandwidth probability = {}.",
          inference_number(s.median_absolute_deviation), inference_number(s.residual_bandwidth),
          result.sparsity_observation_count, inference_number(result.bandwidth_probability)).unwrap();
        writeln!(
          text,
          "Zero residuals = {} at tolerance {:.6e}. No survey or cross-quantile adjustment.",
          s.zero_residual_count, s.zero_residual_tolerance
        )
        .unwrap();
      } else {
        writeln!(text,"Sparsity = {}; local residuals = {}; bandwidth probability = {}. No heteroskedastic-robust, cluster-robust, survey, or cross-quantile qreg inference.",inference_number(result.sparsity),result.sparsity_observation_count,inference_number(result.bandwidth_probability)).unwrap();
      }
      text
    }
    ExecutionResult::MaximumScore(fit) => {
      let result = &fit.result;
      let mut text = format!(
        "Binary maximum-score classifier: {} on {}\nRetained N = {}; candidates = {}; dropped = {}; events = {}; correct = {}/{}; empirical score = {}\nUnit-Euclidean-norm coefficient representative: intercept = {}; {} = {}\nSelected-rule confusion counts: TP = {}; FP = {}; FN = {}; TN = {}\n",
        fit.outcome.escape_debug(),
        fit.predictor.escape_debug(),
        fit.sample.retained_count(),
        fit.sample.total_observations,
        fit.sample.dropped_observations,
        result.event_count,
        result.correct_count,
        result.observation_count,
        inference_number(result.empirical_score),
        inference_number(result.intercept),
        fit.predictor.escape_debug(),
        inference_number(result.slope),
        result.classification.true_positive,
        result.classification.false_positive,
        result.classification.false_negative,
        result.classification.true_negative,
      );
      writeln!(
        text,
        "All {} finite-sample maximizing regions (region 1 selected deterministically):",
        result.optimal_regions.len(),
      )
      .unwrap();
      for (index, region) in result.optimal_regions.iter().enumerate() {
        match &region.rule {
          tabdat_stats::MaximumScoreRule::Constant { class } => writeln!(
            text,
            "  {}. constant class {}; correct = {}",
            index + 1,
            u8::from(*class),
            region.correct_count
          )
          .unwrap(),
          tabdat_stats::MaximumScoreRule::Threshold {
            direction,
            lower,
            upper,
            threshold,
          } => writeln!(
            text,
            "  {}. {:?} threshold in ({}, {}), representative = {}; correct = {}",
            index + 1,
            direction,
            inference_number(*lower),
            inference_number(*upper),
            inference_number(*threshold),
            region.correct_count
          )
          .unwrap(),
        }
      }
      text.push_str(
        "Point estimation and sign classification only; no standard errors, tests, confidence intervals, probability predictions, or causal interpretation.\n",
      );
      text
    }
    ExecutionResult::JointQuantile(result) => {
      let mut text = quantile_bootstrap_summary(&result.bootstrap);
      text.push_str("A failed fit clears estimation.\n");
      writeln!(text, "Retained equations: {}", result.equations.join(", ")).unwrap();
      writeln!(
        text,
        "Contrasts use paired draws and approximate t and Wald F tests with {} reference df.",
        result.inference_df
      )
      .unwrap();
      if let Some(first) = result.equations.first() {
        writeln!(
          text,
          "Use predict with equation({first}) to select the first quantile."
        )
        .unwrap();
      }
      text
    }
    ExecutionResult::QuantileBootstrap(result) => quantile_bootstrap_report(result),
    ExecutionResult::Bootstrap(result) => bootstrap_report(result, false),
    ExecutionResult::Ar1GeeBootstrap(result) => ar1_gee_bootstrap_report(result),
    ExecutionResult::PooledPivotStability(result) => pooled_pivot_stability_report(result),
    ExecutionResult::ExchangeableGeeBootstrap(result) => exchangeable_gee_bootstrap_report(result),
    ExecutionResult::NormalPoissonBootstrap(result) => {
      let mut text = format!(
        "Whole-group pairs-bootstrap normal-log-effect Poisson RE: {}\nN = {}; groups = {}; zero-total groups = {}; singleton groups = {}; replications = {}; seed = {}; RNG = {}\n95% percentile intervals (R type7); no analytic t/normal p-values\nOriginal quadrature = {:?}; copied-refit quadrature = {:?}; initializer = {}\n",
        result.outcome.escape_debug(),
        result.observation_count,
        result.cluster_labels.len(),
        result.zero_total_group_count,
        result.singleton_group_count,
        result.replications,
        result.seed,
        result.rng,
        result.original_quadrature_nodes,
        result.refit_quadrature_nodes,
        result.refit_initializer
      );
      for b in &result.coefficients {
        writeln!(text, "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]", b.name.escape_debug(), inference_number(b.estimate), inference_number(b.bootstrap_mean), inference_number(b.bias), inference_number(b.standard_error), inference_number(b.ci_lower), inference_number(b.ci_upper)).unwrap();
      }
      append_bootstrap_ratios(&mut text, &result.coefficients, result.predictors.len());
      text.push_str("Resamples complete groups including zero-total and singleton groups; each copy has a distinct mean-zero Gaussian log effect. Joint regression/log-variance refits; lnsigma2 = 0 means variance = 1, not no heterogeneity. Failed refits abort without redraw. Not mean-one gamma, FE, survey, residual or wild bootstrap. Data, reports and the retained fit are unchanged.\n");
      text
    }
    ExecutionResult::GammaPoissonBootstrap(result) => {
      let mut text = format!(
        "Whole-group pairs-bootstrap shared-gamma Poisson RE: {}\nN = {}; groups = {}; zero-total groups = {}; singleton groups = {}; replications = {}; seed = {}; RNG = {}\n95% percentile intervals (R type7); no analytic t/normal p-values\n",
        result.outcome.escape_debug(),
        result.observation_count,
        result.cluster_labels.len(),
        result.zero_total_group_count,
        result.singleton_group_count,
        result.replications,
        result.seed,
        result.rng
      );
      for b in &result.coefficients {
        writeln!(text, "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]", b.name.escape_debug(), inference_number(b.estimate), inference_number(b.bootstrap_mean), inference_number(b.bias), inference_number(b.standard_error), inference_number(b.ci_lower), inference_number(b.ci_upper)).unwrap();
      }
      append_bootstrap_ratios(&mut text, &result.coefficients, result.predictors.len());
      text.push_str("Resamples complete groups including zero-total groups; every copy has a distinct shared gamma effect. Failed refits abort without redraw. Not FE, survey design, residual or wild bootstrap. Data and the retained fit are unchanged.\n");
      text
    }
    ExecutionResult::ConditionalPoissonBootstrap(result) => {
      let mut text = format!(
        "Whole-group pairs-bootstrap conditional Poisson FE: {}\nN = {}; groups = {}; excluded zero-total groups/rows = {}/{}; replications = {}; seed = {}; RNG = {}\n95% percentile intervals (R type7); no analytic t/normal p-values\n",
        result.outcome.escape_debug(),
        result.observation_count,
        result.cluster_labels.len(),
        result.zero_total_group_count,
        result.zero_total_observation_count,
        result.replications,
        result.seed,
        result.rng
      );
      for b in &result.coefficients {
        writeln!(text, "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]", b.name.escape_debug(), inference_number(b.estimate), inference_number(b.bootstrap_mean), inference_number(b.bias), inference_number(b.standard_error), inference_number(b.ci_lower), inference_number(b.ci_upper)).unwrap();
      }
      append_bootstrap_ratios(&mut text, &result.coefficients, result.predictors.len());
      text.push_str("Resamples positive-total estimation groups with replacement; each copy has a distinct FE identity. Failed refits abort without redraw. Not RE, survey design, residual or wild bootstrap. Data and the retained fit are unchanged.\n");
      text
    }
    ExecutionResult::ClusterPoissonBootstrap(result) => {
      let mut text = format!(
        "Whole-cluster pairs-bootstrap Poisson: {}\nN = {}; clusters = {}; replications = {}; seed = {}; RNG = {}\n95% percentile intervals (R type7); no analytic t/normal p-values\n",
        result.outcome.escape_debug(),
        result.observation_count,
        result.cluster_labels.len(),
        result.replications,
        result.seed,
        result.rng
      );
      for b in &result.coefficients {
        writeln!(text, "{}: estimate = {}; bootstrap mean = {}; bias = {}; SE = {}; 95% percentile CI = [{}, {}]", b.name.escape_debug(), inference_number(b.estimate), inference_number(b.bootstrap_mean), inference_number(b.bias), inference_number(b.standard_error), inference_number(b.ci_lower), inference_number(b.ci_upper)).unwrap();
      }
      append_bootstrap_ratios(&mut text, &result.coefficients, result.predictors.len());
      text.push_str("Resamples whole independent clusters with replacement; refits pooled Poisson each time. Not FE/RE, survey design, residual or wild bootstrap. Data and the retained fit are unchanged.\n");
      text
    }
    ExecutionResult::ClusterBootstrap(result) => cluster_bootstrap_report(result),
    ExecutionResult::BootstrapDraws(result) => {
      let mut text = match &result.report {
        tabdat_domain::BootstrapDrawsReport::Quantile(r) => quantile_bootstrap_report(r),
        tabdat_domain::BootstrapDrawsReport::Ar1Gee(r) => ar1_gee_bootstrap_report(r),
        tabdat_domain::BootstrapDrawsReport::ExchangeableGee(r) => {
          exchangeable_gee_bootstrap_report(r)
        }
        tabdat_domain::BootstrapDrawsReport::Ols(r) => bootstrap_report(r, false),
        tabdat_domain::BootstrapDrawsReport::ClusterOls(r) => cluster_bootstrap_report(r),
      };
      writeln!(
        text,
        "Saved {} coefficient rows in {}. Run use {} to inspect the ordered draws.",
        result.dataset.row_count, result.table_name, result.table_name
      )
      .unwrap();
      text
    }
    ExecutionResult::RobustEndogeneity(result) => format!(
      "Robust joint endogeneity test (augmented-regression Wald)\nTested endogenous regressors: {:?}\nH0: all declared endogenous regressors are exogenous, given valid instruments and the maintained model.\nN = {}; asymptotic chi-square({}) = {}; p-value = {}\nCovariance = {:?}; auxiliary K = {}; residual DF = {}; correction = {}; clusters = {:?}\nConventional strong-identification reference; independent rows or independent growing clusters required, no few-cluster guarantee.\nFailure to reject does not prove exogeneity or instrument validity; not weak-IV-robust coefficient inference.\n",
      result.endogenous,
      result.observation_count,
      result.degrees_of_freedom,
      inference_number(result.statistic),
      inference_number(result.p_value),
      result.covariance_type,
      result.auxiliary_parameter_count,
      result.auxiliary_residual_df,
      inference_number(result.covariance_correction),
      result.cluster_group_count,
    ),
    ExecutionResult::ClassicalPanelHausman(result) => format!(
      "Classical panel FE–RE Hausman covariance-difference test\nOutcome: {}; slope: {}; groups({}) = {}; N = {}; T = {}\nFE = {}; RE = {}; FE variance = {}; RE variance = {}; difference = {}; variance difference = {}\nChi-square({}) = {}; asymptotic p = {}\nRequires RE efficiency under the null; not cluster robust. Failure to reject does not establish exogeneity.\n",
      result.outcome.escape_debug(),
      result.predictor.escape_debug(),
      result.entity_variable.escape_debug(),
      result.group_count,
      result.observation_count,
      result.group_size,
      result.fe_coefficient,
      result.re_coefficient,
      result.fe_variance,
      result.re_variance,
      result.difference,
      result.variance_difference,
      result.df,
      result.statistic,
      result.p_value
    ),
    ExecutionResult::JointPanelHausman(result) => joint_panel_hausman(result),
    ExecutionResult::FirstStage(report) => {
      let covariance = match &report.cluster_variable {
        Some(name) => format!(
          "CR1 Wald, cluster({name}), G = {}",
          report.cluster_group_count.unwrap_or_default()
        ),
        None if report.covariance == "robust" => "HC1 Wald".to_string(),
        None => "classical partial".to_string(),
      };
      let mut output = format!(
        "First-stage relevance for 2SLS on {}   N = {}   residual df = {}\nExcluded instruments: {}\n{} F({}, {}) for joint exclusion in each equation\n",
        report.outcome,
        report.observation_count,
        report.residual_df,
        report.excluded_instruments.join(" "),
        covariance,
        report.numerator_df,
        report.denominator_df
      );
      let width = report
        .rows
        .iter()
        .map(|row| row.endogenous.chars().count())
        .max()
        .unwrap_or(0)
        .max(10);
      writeln!(
        output,
        "{:<width$} {:>8} {:>8} {:>9} {:>9} {:>10} {:>10} {:>10}",
        "Endogenous", "R²", "Adj R²", "Partial", "Shea", "Adj Shea", "F", "Pr > F"
      )
      .unwrap();
      let number = |x: Option<f64>| match x {
        Some(v) if v != 0. && (v.abs() < 0.00001 || v.abs() >= 10000.) => format!("{v:.3e}"),
        Some(v) => format!("{v:.5}"),
        None => "NA".to_owned(),
      };
      for row in &report.rows {
        writeln!(
          output,
          "{:<width$} {:>8} {:>8} {:>9} {:>9} {:>10} {:>10} {:>10}",
          row.endogenous,
          number(row.r_squared),
          number(row.adjusted_r_squared),
          number(row.partial_r_squared),
          number(row.shea_partial_r_squared),
          number(row.adjusted_shea_partial_r_squared),
          number(row.f_statistic),
          number(row.p_value)
        )
        .unwrap();
        if let Some(reason) = &row.unavailable_reason {
          writeln!(
            output,
            "  {} F unavailable ({})",
            row.endogenous,
            reason.replace('_', " ")
          )
          .unwrap();
        }
      }
      output.push_str("Partial, Shea and adjusted Shea columns report partial R².\n");
      if let Some(root) = report.minimum_eigenvalue {
        writeln!(
          output,
          "Cragg–Donald minimum eigenvalue (F scale) = {} under homoskedasticity",
          number(Some(root))
        )
        .unwrap();
      } else if let Some(reason) = &report.minimum_eigenvalue_unavailable_reason {
        writeln!(
          output,
          "Cragg–Donald minimum eigenvalue unavailable ({})",
          reason.replace('_', " ")
        )
        .unwrap();
      }
      if report.covariance != "nonrobust" {
        output.push_str("Robust Wald F uses an approximate reference distribution.\n");
      }
      output.push_str("Relevance only. For weak-IV-robust coefficient inference see estat ar.\n");
      output
    }
    ExecutionResult::WuHausman(result) => format!(
      "Wu-Hausman joint endogeneity test (homoskedastic augmented-regression F)\nTested endogenous regressors: {:?}\nH0: all declared endogenous regressors are exogenous, given valid instruments and the maintained model.\nN = {}; F({}, {}) = {}; p-value = {}\nConventional strong-identification F reference; exact finite-sample F additionally requires conditional normality.\nFailure to reject does not prove exogeneity or instrument validity; not weak-IV-robust coefficient inference.\n",
      result.endogenous,
      result.observation_count,
      result.numerator_df,
      result.denominator_df,
      inference_number(result.statistic),
      inference_number(result.p_value),
    ),
    ExecutionResult::RobustOveridScore(result) => {
      let (covariance, assumptions) = match &result.cluster_variable {
        Some(variable) => (
          format!(
            "one-way cluster({variable}) CR0 grouped score covariance; G = {}",
            result.cluster_group_count.unwrap_or_default()
          ),
          "Independent groups and many-group asymptotics required; no few-cluster guarantee.",
        ),
        None => (
          "independent-row uncentered score OPG".to_owned(),
          "Independent rows required.",
        ),
      };
      format!(
        "Robust overidentification score test (Wooldridge residualized instruments)\nN = {}; asymptotic chi-square({}) = {}; p-value = {}\nFull-instrument rank L = {}; structural rank K = {}; DF = L-K; score covariance = {}; correction = {} (no regression DF adjustment).\nH0: overidentifying restrictions hold, given the maintained model. {} Conventional strong identification required.\nNot Hansen J, classical Sargan or weak-IV-robust inference. Failure to reject does not prove instrument validity.\n",
        result.observation_count,
        result.degrees_of_freedom,
        inference_number(result.statistic),
        inference_number(result.p_value),
        result.instrument_parameter_count,
        result.structural_parameter_count,
        covariance,
        inference_number(result.covariance_correction),
        assumptions,
      )
    }
    ExecutionResult::Sargan(result) => format!(
      "Sargan overidentification test (homoskedastic N*R²)\nN = {}; chi-square({}) = {}; p-value = {}\nH0: overidentifying restrictions hold, given the maintained model.\nAsymptotic chi-square under homoskedasticity and strong identification; not robust Hansen J or a finite-sample F test.\nFailure to reject does not prove instrument validity or resolve weak identification.\n",
      result.observation_count,
      result.degrees_of_freedom,
      inference_number(result.statistic),
      inference_number(result.p_value),
    ),
    ExecutionResult::AndersonRubinConfidenceSet(result) => {
      let mut output = format!(
        "Anderson-Rubin confidence set (homoskedastic, weak-IV-robust)\n{}; level = {}%; N = {}; critical F({}, {}) = {}\n",
        result.endogenous.escape_debug(),
        inference_number(result.confidence_level),
        result.observation_count,
        result.numerator_df,
        result.denominator_df,
        inference_number(result.critical_f)
      );
      if result.intervals.is_empty() {
        output.push_str("Empty set\n");
      }
      for (index, interval) in result.intervals.iter().enumerate() {
        if index > 0 {
          output.push_str(" union ");
        }
        write!(
          output,
          "{}{}, {}{}",
          if interval.lower.is_some() { "[" } else { "(" },
          interval
            .lower
            .map(inference_number)
            .unwrap_or_else(|| "-inf".into()),
          interval
            .upper
            .map(inference_number)
            .unwrap_or_else(|| "+inf".into()),
          if interval.upper.is_some() { "]" } else { ")" }
        )
        .unwrap();
      }
      output.push_str("\nAssumes valid instruments and homoskedastic errors; exact F requires conditional normality.\nIncluded exogenous coefficients are unrestricted nuisance parameters. Exactly one endogenous coefficient; no endogenous nuisance/subvector inference.\n");
      output
    }
    ExecutionResult::RobustAndersonRubinConfidenceSet(result) => {
      let covariance = match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "HC1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("CR1 cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "nonrobust".to_owned(),
      };
      let mut output = format!(
        "Robust Anderson-Rubin confidence set ({covariance}, weak-IV-robust)\n{}; instrument = {}; level = {}%; N = {}; asymptotic chi-square(1) critical value = {}; auxiliary K = {}; residual DF = {}; correction = {}; clusters = {:?}\n",
        result.endogenous.escape_debug(),
        result.excluded_instrument.escape_debug(),
        inference_number(result.confidence_level),
        result.observation_count,
        inference_number(result.critical_chi_square),
        result.auxiliary_parameter_count,
        result.auxiliary_residual_df,
        inference_number(result.covariance_correction),
        result.cluster_group_count,
      );
      if result.intervals.is_empty() {
        output.push_str("Empty set\n");
      }
      for (index, interval) in result.intervals.iter().enumerate() {
        if index > 0 {
          output.push_str(" union ");
        }
        write!(
          output,
          "{}{}, {}{}",
          if interval.lower.is_some() { "[" } else { "(" },
          interval
            .lower
            .map(inference_number)
            .unwrap_or_else(|| "-inf".into()),
          interval
            .upper
            .map(inference_number)
            .unwrap_or_else(|| "+inf".into()),
          if interval.upper.is_some() { "]" } else { ")" }
        )
        .unwrap();
      }
      output.push_str("\nAssumes valid instruments and a correctly specified linear model; HC1 requires independent rows, while CR1 requires independent groups and many-group asymptotics. No finite-sample or few-cluster guarantee.\nIncluded exogenous coefficients are unrestricted nuisance parameters. Exactly one endogenous regressor and one excluded instrument are supported; no endogenous-subvector inference.\n");
      output
    }
    ExecutionResult::RobustMultipleInstrumentAndersonRubinConfidenceSet(result) => {
      let covariance = match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "HC1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("CR1 cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "nonrobust".to_owned(),
      };
      let mut output = format!(
        "Robust Anderson-Rubin confidence set ({covariance}, weak-IV-robust)\n{}; instruments = {:?}; level = {}%; N = {}; asymptotic chi-square({}) critical value = {}; auxiliary K = {}; residual DF = {}; correction = {}; clusters = {:?}\n",
        result.endogenous.escape_debug(),
        result.excluded_instruments,
        inference_number(result.confidence_level),
        result.observation_count,
        result.degrees_of_freedom,
        inference_number(result.critical_chi_square),
        result.auxiliary_parameter_count,
        result.auxiliary_residual_df,
        inference_number(result.covariance_correction),
        result.cluster_group_count,
      );
      if result.intervals.is_empty() {
        output.push_str("Empty set\n");
      }
      for (index, interval) in result.intervals.iter().enumerate() {
        if index > 0 {
          output.push_str(" union ");
        }
        write!(
          output,
          "{}{}, {}{}",
          if interval.lower.is_some() { "[" } else { "(" },
          interval
            .lower
            .map(inference_number)
            .unwrap_or_else(|| "-inf".into()),
          interval
            .upper
            .map(inference_number)
            .unwrap_or_else(|| "+inf".into()),
          if interval.upper.is_some() { "]" } else { ")" }
        )
        .unwrap();
      }
      output.push_str("\nAssumes valid instruments and a correctly specified linear model; HC1 requires independent rows, while CR1 requires independent groups and many-group asymptotics. No finite-sample or few-cluster guarantee.\nIncluded exogenous coefficients are unrestricted nuisance parameters. Exactly one endogenous regressor and two through twenty-five excluded instruments are supported.\n");
      output
    }
    ExecutionResult::SubsetAndersonRubin(result) => {
      let d = &result.design;
      let null = d
        .tested_endogenous
        .iter()
        .zip(&result.null_values)
        .map(|(name, value)| format!("{} = {}", name.escape_debug(), inference_number(*value)))
        .collect::<Vec<_>>()
        .join(", ");
      format!(
        "Subset Anderson-Rubin test\nH0 {null}\nN = {}, unrestricted {:?}, auxiliary residual df = {}\nChi-square({}) = {}, p = {} (asymptotic upper bound)\nAssumes independent observations, valid instruments and joint conditional homoskedasticity.\n",
        d.observation_count,
        d.nuisance_endogenous,
        d.auxiliary_residual_df,
        d.degrees_of_freedom,
        inference_number(result.statistic),
        inference_number(result.p_value)
      )
    }
    ExecutionResult::SubsetAndersonRubinConfidenceSet(result) => {
      let d = &result.design;
      let mut output = format!(
        "Subset Anderson-Rubin confidence set\n{} at {}%, N = {}, unrestricted {:?}\nAsymptotic chi-square({}) critical value = {}, auxiliary residual df = {}\n",
        d.tested_endogenous[0].escape_debug(),
        inference_number(result.confidence_level),
        d.observation_count,
        d.nuisance_endogenous,
        d.degrees_of_freedom,
        inference_number(result.critical_chi_square),
        d.auxiliary_residual_df
      );
      write_ar_intervals(&mut output, &result.intervals);
      output.push_str("\nAssumes independent observations, valid instruments and joint conditional homoskedasticity. Coverage can be conservative with weak instruments.\n");
      if result.all_real_conservative_fallback {
        output.push_str("Nuisance curvature was numerically ambiguous. Reporting all real values conservatively.\n");
      }
      output
    }
    ExecutionResult::ProjectedAndersonRubinConfidenceSet(result) => {
      let mut output = format!(
        "Projected Anderson-Rubin confidence set (homoskedastic, weak-IV-robust, at least nominal coverage)\n{}; level = {}%; N = {}; critical F({}, {}) = {}\nNuisance endogenous coefficients left unrestricted: {:?}\n",
        result.coefficient.escape_debug(),
        inference_number(result.confidence_level),
        result.observation_count,
        result.numerator_df,
        result.denominator_df,
        inference_number(result.critical_f),
        result.nuisance_endogenous
      );
      write_ar_intervals(&mut output, &result.intervals);
      output.push_str("\nAssumes valid instruments and homoskedastic errors; exact F requires conditional normality. The scalar set projects the joint region over every other endogenous coefficient and therefore has at-least-nominal coverage.\n");
      if result.all_real_conservative_fallback {
        output.push_str("The nuisance profile was not safely positive definite, so the conservative all-real set is reported.\n");
      }
      output
    }
    ExecutionResult::RobustProjectedAndersonRubinConfidenceSet(result) => {
      let covariance = match &result.covariance_type {
        tabdat_domain::CovarianceType::RobustHc1 => "HC1".to_owned(),
        tabdat_domain::CovarianceType::Cluster(variable) => format!("CR1 cluster({variable})"),
        tabdat_domain::CovarianceType::NonRobust => "homoskedastic".to_owned(),
      };
      let mut output = format!(
        "Projected Anderson-Rubin confidence set ({covariance}, weak-IV-robust, at least nominal coverage)\n{}; level = {}%; N = {}; K_aux = {}; residual df = {}; correction = {}; critical chi-square({}) = {}\nNuisance endogenous coefficients left unrestricted: {:?}\n",
        result.coefficient.escape_debug(),
        inference_number(result.confidence_level),
        result.observation_count,
        result.auxiliary_parameter_count,
        result.auxiliary_residual_df,
        inference_number(result.covariance_correction),
        result.degrees_of_freedom,
        inference_number(result.critical_chi_square),
        result.nuisance_endogenous
      );
      if let Some(group_count) = result.cluster_group_count {
        writeln!(output, "Cluster groups = {group_count}").unwrap();
      }
      if result.intervals.is_empty() {
        output.push_str("Empty set\n");
      }
      for (index, interval) in result.intervals.iter().enumerate() {
        if index > 0 {
          output.push_str(" union ");
        }
        write!(
          output,
          "{}{}, {}{}",
          if interval.lower.is_some() { "[" } else { "(" },
          interval
            .lower
            .map(inference_number)
            .unwrap_or_else(|| "-inf".into()),
          interval
            .upper
            .map(inference_number)
            .unwrap_or_else(|| "+inf".into()),
          if interval.upper.is_some() { "]" } else { ")" }
        )
        .unwrap();
      }
      output.push_str("\nAssumes valid instruments and a correctly specified linear model; HC1 requires independent rows, while CR1 requires independent groups and many-group asymptotics. No finite-sample or few-cluster guarantee. The output is the closed conservative envelope of the joint projection.\n");
      if result.all_real_conservative_fallback {
        output
          .push_str("Numerical or covariance ambiguity forced the conservative all-real set.\n");
      }
      output
    }
    ExecutionResult::RobustAndersonRubin(result) => {
      let mut output = String::from(
        "Anderson-Rubin joint Wald test (HC1/one-way cluster, weak-IV-robust)\nH0: all endogenous coefficients jointly, in fit order\n",
      );
      for (name, value) in result.endogenous.iter().zip(&result.null_values) {
        writeln!(
          output,
          "{} = {}",
          name.escape_debug(),
          inference_number(*value)
        )
        .unwrap();
      }
      writeln!(
        output,
        "N = {}; asymptotic chi-square({}) = {}; p-value = {}",
        result.observation_count,
        result.degrees_of_freedom,
        inference_number(result.statistic),
        inference_number(result.p_value)
      )
      .unwrap();
      writeln!(
        output,
        "Auxiliary covariance: {:?}; K = {}; residual DF = {}; correction = {}; clusters = {:?}",
        result.covariance_type,
        result.auxiliary_parameter_count,
        result.auxiliary_residual_df,
        inference_number(result.covariance_correction),
        result.cluster_group_count
      )
      .unwrap();
      output.push_str("Assumes valid instruments and a correctly specified linear model; independent rows for HC1 or independent clusters with many groups. No finite-sample or few-cluster guarantee.\nIncluded exogenous coefficients are unrestricted nuisance parameters; no endogenous-subvector inference, confidence set or instrument-validity test.\n");
      output
    }
    ExecutionResult::AndersonRubin(result) => {
      let mut output = String::from("Anderson-Rubin joint test (homoskedastic, weak-IV-robust)\n");
      output.push_str("H0: all endogenous coefficients jointly, in fit order\n");
      for (name, value) in result.endogenous.iter().zip(&result.null_values) {
        writeln!(
          output,
          "{} = {}",
          name.escape_debug(),
          inference_number(*value)
        )
        .unwrap();
      }
      writeln!(
        output,
        "N = {}; F({}, {}) = {}; p-value = {}",
        result.observation_count,
        result.numerator_df,
        result.denominator_df,
        inference_number(result.statistic),
        inference_number(result.p_value)
      )
      .unwrap();
      output.push_str("Assumes valid instruments and homoskedastic errors; exact F requires conditional normality.\nIncluded exogenous coefficients are unrestricted nuisance parameters. No confidence set or subvector inference is included in this joint-test result.\n");
      output
    }
    ExecutionResult::Stdescribe(r) => crate::survival_summary::description(r),
    ExecutionResult::Stsum(r) => crate::survival_summary::summary(r),
    ExecutionResult::StsTest(r) => crate::sts::test(r),
    ExecutionResult::StsGraph(r) => crate::survival_svg::terminal(r),
    ExecutionResult::StsList(r) => crate::sts::render(r),
    ExecutionResult::StsGenerate(r) => format!(
      "Generated {}   {} nonmissing   {} missing   {} groups\n",
      r.target.escape_debug(),
      r.nonmissing,
      r.summary.sample.total_observations - r.nonmissing,
      r.group_count
    ),
    ExecutionResult::Stset(result) => match (&result.declaration, &result.summary) {
      (Some(d), Some(s)) => format!(
        "{}\n{} intervals   {} subjects   {} with multiple records   {} gaps\n{} failures at {} distinct times   {} excluded rows\nTime at risk {}   First entry {}   Last exit {}\n",
        survival_roles(d),
        s.observation_count,
        s.subject_count,
        s.multiple_record_subjects,
        s.gap_count,
        s.failure_count,
        s.distinct_failure_times,
        s.sample.dropped_observations,
        s.time_at_risk,
        s.earliest_entry,
        s.latest_exit
      ),
      _ => "No survival declaration on this table.\n".into(),
    },
    ExecutionResult::Svyset(result) => match (&result.design, &result.summary) {
      (Some(design), Some(summary)) => {
        format!("{}\n{}\n", survey_roles(design), survey_summary(summary))
      }
      _ => "No survey design declared for this table.\n".to_owned(),
    },
    ExecutionResult::Svy(result) => survey_report(result),
    ExecutionResult::Reg3(result) => crate::sureg::render_reg3(result),
    ExecutionResult::Sureg(result) => crate::sureg::render(result),
    ExecutionResult::SurveyRegression(result) => survey_regression_report(result),
    ExecutionResult::Panel(result) => {
      let Some(keys) = &result.metadata else {
        return if matches!(result.action, tabdat_domain::PanelAction::Clear) {
          "Panel cleared\n".into()
        } else {
          "Panel: none\n".into()
        };
      };
      let prefix = if matches!(result.action, tabdat_domain::PanelAction::Set { .. }) {
        "Panel set"
      } else {
        "Panel"
      };
      let mut text = format!(
        "{prefix}: id={}, time={}\n",
        keys.id_variable().escape_debug(),
        keys.time_variable().escape_debug()
      );
      if let Some(s) = &result.summary {
        let yes = |value| if value { "yes" } else { "no" };
        writeln!(text,"Observations: {}\nEntities: {}\nTime periods: {}\nObs per entity: min={}, max={}\nBalanced: {} (equal counts)\nCommon time grid: {}",
        s.observation_count,s.entity_count,s.time_count,s.min_observations_per_entity,s.max_observations_per_entity,yes(s.is_balanced()),yes(s.has_common_time_grid())).unwrap();
      }
      text
    }
    ExecutionResult::XtData(result) => format!(
      "Applied xtdata {} transform: {} rows, {} columns\n",
      result.transform,
      result.dataset.row_count,
      result.dataset.columns.len()
    ),
    ExecutionResult::Status(status) => {
      let mut output = format!(
        "Session status\nData engine initialized: {}\n",
        status.data_initialized
      );
      if let Some(dataset) = &status.dataset {
        writeln!(
          output,
          "Active source: {:?}\nActive dimensions: {} rows, {} columns",
          dataset.source.to_string_lossy(),
          dataset.row_count,
          dataset.columns.len()
        )
        .unwrap();
        if let Some(d) = &status.survival_metadata {
          writeln!(output, "{}", survival_roles(d)).unwrap();
        }
        if let Some(design) = &status.survey_metadata {
          writeln!(output, "{}", survey_roles(design)).unwrap();
        }
        if let Some(keys) = &status.panel_metadata {
          writeln!(
            output,
            "Panel: id={}, time={}",
            keys.id_variable().escape_debug(),
            keys.time_variable().escape_debug()
          )
          .unwrap();
        }
        output.push_str("Current columns:\n");
        for column in &dataset.columns {
          writeln!(output, "  {:?}: {:?}", column.name, column.data_type).unwrap();
        }
      } else {
        output.push_str("Active dataset: none\n");
      }
      writeln!(
        output,
        "Active named table: {}\nRegistered named tables: {:?}",
        status
          .active_table_name
          .as_ref()
          .map_or_else(|| "none".to_owned(), |name| format!("{name:?}")),
        status.named_tables
      )
      .unwrap();
      writeln!(
        output,
        "Retained estimation family: {}",
        status
          .estimation_family
          .as_ref()
          .map_or_else(|| "none".to_owned(), |family| format!("{family:?}"))
      )
      .unwrap();
      if let Some(model) = &status.linear_model {
        writeln!(output, "Retained linear model: outcome={:?}; predictors={:?}; intercept={}\nRetained N = {}; residual df = {}\nOriginal candidate rows = {}; excluded = {}",
          model.outcome, model.predictors, model.include_intercept, model.observation_count,
          model.degrees_of_freedom,
          model.sample_total_observations.map_or_else(|| "NA".to_owned(), |value| value.to_string()),
          model.sample_dropped_observations.map_or_else(|| "NA".to_owned(), |value| value.to_string())).unwrap();
        output.push_str(
          "Retained fit describes its original sample, not current-data prediction eligibility.\n",
        );
      } else {
        output.push_str("Retained linear model: none\n");
      }
      output
    }
    ExecutionResult::Load(load) => format!(
      "Loaded {} rows, {} columns from {}\n",
      load.dataset.row_count,
      load.dataset.columns.len(),
      load.dataset.source.to_string_lossy().escape_debug()
    ),
    ExecutionResult::Describe(describe) => {
      let mut output = format!(
        "{} rows, {} columns\nVariable\tType\n",
        describe.dataset.row_count,
        describe.dataset.columns.len()
      );
      for column in &describe.dataset.columns {
        writeln!(
          output,
          "{}\t{}",
          column.name.escape_debug(),
          column.data_type.escape_debug()
        )
        .unwrap();
      }
      output
    }
    ExecutionResult::Count(count) => format!("{} rows\n", count.row_count),
    ExecutionResult::HetTest(result) => render_hettest(result),
    ExecutionResult::SkTest(result) => render_sktest(result),
    ExecutionResult::Condition(result) => render_condition(result),
    ExecutionResult::Correlate(result) => render_correlate(result),
    ExecutionResult::Summarize(summary) => render_summary_rows(&summary.rows),
    ExecutionResult::PsMatchBootstrap(result) => render_psmatch_bootstrap(result),
    ExecutionResult::PsMatch(result) => render_psmatch(result),
    ExecutionResult::PsBalance(result) => render_psbalance(result),
    ExecutionResult::XtSum(result) => render_xtsum_rows(result),
    ExecutionResult::XtDes(result) => render_xtdes(result),
    ExecutionResult::SummarizeDetail(result) => {
      let mut output = String::from("Detailed finite summary: type-7 linear DOUBLE percentiles\n");
      for row in &result.rows {
        output.push_str(&render_summary_rows(std::slice::from_ref(&row.summary)));
        output.push_str("Percentile\tValue\n");
        for percentile in &row.percentiles {
          writeln!(
            output,
            "{}\t{}",
            percentile.percentile,
            optional_number(percentile.value)
          )
          .unwrap();
        }
      }
      output
    }
    ExecutionResult::Codebook(result) => {
      let mut output = String::from(
        "Codebook: SQL NULL missingness; native non-NULL distinct counts. Examples are up to three non-NULL scan values, not necessarily unique.\nVariable\tType\tNonmissing\tMissing\tDistinct\tExamples\n",
      );
      for row in &result.rows {
        writeln!(
          output,
          "{}\t{}\t{}\t{}\t{}\t[{}]",
          row.variable.escape_debug(),
          row.data_type.escape_debug(),
          row.nonmissing,
          row.missing,
          row.distinct,
          row.examples.iter().map(cell).collect::<Vec<_>>().join(", ")
        )
        .unwrap();
      }
      output
    }
    ExecutionResult::Missing(result) => {
      let mut output = String::from(
        "Missingness: SQL NULL only (stored NaN, infinity, empty strings and sentinels are not missing).\nVariable\tType\tTotal\tMissing\tNonmissing\tMissing (%)\n",
      );
      for row in &result.rows {
        writeln!(
          output,
          "{}\t{}\t{}\t{}\t{}\t{}",
          row.variable.escape_debug(),
          row.data_type.escape_debug(),
          row.total,
          row.missing,
          row.nonmissing,
          inference_number(row.missing_percent)
        )
        .unwrap();
      }
      output.push_str("Empty relations report 0% by convention; NA = unavailable or undefined.\n");
      output
    }
    ExecutionResult::Duplicates(result) => format!(
      "Duplicate key report\nKey variables: {}\nRows checked: {}\nDistinct key groups: {}\nDuplicate groups: {}\nRows in duplicate groups: {}\nSurplus rows: {}\nMaximum copies: {}\nSQL NULL key components are grouped; this report does not remove rows.\n",
      result
        .variables
        .iter()
        .map(|name| format!("{name:?}"))
        .collect::<Vec<_>>()
        .join(", "),
      result.total_rows,
      result.unique_groups,
      result.duplicate_groups,
      result.duplicate_rows,
      result.extra_rows,
      result.max_copies
    ),
    ExecutionResult::Isid(result) => format!(
      "isid passed\nKey variables: {}\nRows checked: {}\nDistinct key groups: {}\nRows with SQL NULL keys: {}\nMissing keys allowed: {}\n",
      result
        .variables
        .iter()
        .map(|name| format!("{name:?}"))
        .collect::<Vec<_>>()
        .join(", "),
      result.total_rows,
      result.unique_groups,
      result.missing_key_rows,
      if result.missok { "yes" } else { "no" }
    ),
    ExecutionResult::Assert(result) => format!(
      "assertion passed: {} rows\nFailed rows: {}\n",
      result.checked, result.failed
    ),
    ExecutionResult::Datasignature(result) => format!(
      "Data signature\nAlgorithm: {}\nRows: {}\nColumns: {}\nSignature: {}\n",
      result.algorithm.escape_debug(),
      result.row_count,
      result.column_count,
      result.signature.escape_debug()
    ),
    ExecutionResult::Head(preview) | ExecutionResult::Tail(preview) => {
      table(&preview.columns, &preview.rows)
    }
    ExecutionResult::SqlCreate(result) => dataset_outcome(
      &format!("Created and activated table {:?}", result.table_name),
      &result.dataset,
    ),
    ExecutionResult::GaussianImputation(result) => {
      let mut output = format!(
        "Generated {} joint-normal imputations of {} rows in {} sweeps (seed {}).\n\
         {} complete rows. Predictors missing in {} and {} rows, both in {}.\n\
         Active completed table {:?}. {} estimates and standard errors in {:?}.\n",
        result.imputations,
        result.input_rows,
        result.sweeps,
        result.seed,
        result.complete_cases,
        result.missing_first_predictor,
        result.missing_second_predictor,
        result.missing_both_predictors,
        result.completed.source,
        result.analysis.name(),
        result.estimates.source,
      );
      if let Some(joint) = &result.joint {
        let means = joint
          .parameter_names
          .iter()
          .zip(joint.moments.pooled_estimates)
          .map(|(name, value)| vec![CellValue::Text(name.clone()), CellValue::Float(value)])
          .collect::<Vec<_>>();
        output.push_str(&table(
          &["Parameter", "Pooled estimate"].map(str::to_owned),
          &means,
        ));
        let rows = joint
          .parameter_names
          .iter()
          .enumerate()
          .flat_map(|(i, row)| {
            joint
              .parameter_names
              .iter()
              .enumerate()
              .map(move |(j, column)| {
                vec![
                  CellValue::Text(row.clone()),
                  CellValue::Text(column.clone()),
                  CellValue::Float(joint.moments.within_covariance[i][j]),
                  CellValue::Float(joint.moments.between_covariance[i][j]),
                  CellValue::Float(joint.moments.total_covariance[i][j]),
                ]
              })
          })
          .collect::<Vec<_>>();
        let headers = ["Row", "Column", "Within", "Between", "Total"].map(str::to_owned);
        output.push_str("Pooled coefficient covariance\n");
        output.push_str(&table(&headers, &rows));
        let d1 = &joint.moments.d1;
        let [_, first, second] = &joint.parameter_names;
        let statistic = if let Some(df) = d1.denominator_df {
          format!("F(2, {df:.6}) = {:.6}", d1.statistic)
        } else {
          format!("chi-square(2) = {:.6}", 2.0 * d1.statistic)
        };
        output.push_str(&format!(
          "D1 test of {first} = {second} = 0 (large complete-data DF)\n{statistic}, p = {:.6e}\n",
          d1.p_value
        ));
      }
      if let Some(diagnostics) = &result.diagnostics {
        writeln!(
          output,
          "Gaussian imputation chain diagnostics: trace table {:?}; {} chains x {} draws per chain.",
          diagnostics.trace.source,
          diagnostics.chains,
          diagnostics.draws_per_chain,
        )
        .unwrap();
        output.push_str("Parameter\tR-hat\tESS bulk\tESS tail\n");
        for (name, metric) in diagnostics.parameter_names.iter().zip(&diagnostics.metrics) {
          writeln!(
            output,
            "{}\t{}\t{}\t{}",
            name,
            optional_inference(metric.r_hat),
            optional_inference(metric.ess_bulk),
            optional_inference(metric.ess_tail),
          )
          .unwrap();
        }
        output.push_str(
          "Rank-normalized split R-hat with folding; bulk and tail ESS are diagnostics only and do not accept or reject the imputation model.\n",
        );
      }
      output
    }
    ExecutionResult::Activate(result) => dataset_outcome(
      &format!("Activated table {:?}", result.table_name),
      &result.dataset,
    ),
    ExecutionResult::Join(result) => dataset_outcome("Joined", &result.dataset),
    ExecutionResult::Append(result) => dataset_outcome("Appended", &result.dataset),
    ExecutionResult::Reshape(result) => dataset_outcome("Reshaped", &result.dataset),
    ExecutionResult::Recode(result) => dataset_outcome("Recoded", &result.dataset),
    ExecutionResult::By(result) => format!(
      "Grouped results (native; no finite-sample reinterpretation)\n{}",
      table(&result.headers, &result.rows)
    ),
    ExecutionResult::Table(result) => table(&result.headers, &result.rows),
    ExecutionResult::Tabulate(result) => table(&result.headers, &result.rows),
    ExecutionResult::Collapse(result) => dataset_outcome("Collapsed", &result.dataset),
    ExecutionResult::Encode(result) => dataset_outcome("Encoded", &result.dataset),
    ExecutionResult::Decode(result) => dataset_outcome("Decoded", &result.dataset),
    ExecutionResult::Label(result) => label(result),
    ExecutionResult::Generate(result) => dataset_outcome("Generated", &result.dataset),
    ExecutionResult::Mkspline(result) => format!(
      "Restricted cubic spline of {:?} with linear tails\nKnots {:?}\nColumns {} (source first, nonlinear powers divided by squared outer knot span)\n{} finite rows, {} missing or nonfinite, {} below the first knot, {} above the last\nGenerated columns are fixed. Regenerate them after changing the source. The retained fit is unchanged.\n{}",
      result.source,
      result.knots,
      result.generated.join(" "),
      result.finite_rows,
      result.missing_rows,
      result.below_first,
      result.above_last,
      dataset_outcome("Generated", &result.dataset)
    ),
    ExecutionResult::Lpoly(result) => format!(
      "Local polynomial regression of {:?} on {:?}, degree {}\nEpanechnikov (epan2), half-width {}, evaluated at {:?}\nTraining rows {} of {}, evaluated {}, fitted {}, HC1 available for {}\nPositive weights per evaluation {} to {}, empty windows {}, deficient rank {}\nGenerated {}\nPointwise HC1 conditions on the design and bandwidth. Smoothing bias is uncorrected. Previous fit unchanged.\n{}",
      result.command.outcome,
      result.command.predictor,
      result.command.degree,
      result.bandwidth,
      result
        .command
        .at
        .as_ref()
        .unwrap_or(&result.command.predictor),
      result.sample.retained_indices.len(),
      result.sample.total_observations,
      result.evaluation_rows,
      result.fitted_rows,
      result.se_rows,
      result.min_neighbors,
      result.max_neighbors,
      result.empty_windows,
      result.singular_windows,
      result.command.targets().join(" "),
      dataset_outcome("Generated", &result.dataset)
    ),
    ExecutionResult::Lowess(result) => format!(
      "Centered-rank LOWESS (nonrobust local linear / tricube)\nOutcome {:?}; predictor {:?}; generated {:?}\nRetained {} / {}; excluded {}\nBandwidth fraction {}; half-window {}; coincident-X local means {}\nStable numeric-X / eligible input tie order; shrinking endpoint rank windows.\nTied-X fits may differ and depend on input order.\nTraining-row smoother only: no inference or out-of-sample model; previous estimation state unchanged.\n{}{}",
      result.outcome,
      result.predictor,
      result.target_variable,
      result.sample.retained_indices.len(),
      result.sample.total_observations,
      result.sample.dropped_observations,
      result.bandwidth,
      result.half_window,
      result.local_constant_windows,
      result.tie_bounds.as_ref().map_or_else(String::new, |[lower,upper]|format!(
        "Tie sensitivity at each X across all tied orders and ranks\nLower {lower:?}   Upper {upper:?}   No confidence level applies.\n"
      )),
      dataset_outcome("Smoothed", &result.dataset)
    ),
    ExecutionResult::Replace(result) => dataset_outcome("Replaced", &result.dataset),
    ExecutionResult::Rename(result) => dataset_outcome("Renamed", &result.dataset),
    ExecutionResult::Sort(result) => dataset_outcome("Sorted", &result.dataset),
    ExecutionResult::Gsort(result) => dataset_outcome("Sorted", &result.dataset),
    ExecutionResult::Keep(result) => dataset_outcome("Kept", &result.dataset),
    ExecutionResult::Drop(result) => dataset_outcome("Dropped", &result.dataset),
    ExecutionResult::Select(result) => dataset_outcome("Selected", &result.dataset),
    ExecutionResult::Save(result) => format!(
      "Saved {} rows, {} columns to {}\n",
      result.dataset.row_count,
      result.dataset.columns.len(),
      result.path.to_string_lossy().escape_debug()
    ),
    ExecutionResult::Plot(result) => plot_artifact(result),
    ExecutionResult::LinePlot(result) => line_plot(result),
    ExecutionResult::BarPlot(result) => format!(
      "Saved bar chart of {} to {} ({} categories, {} plotted, {} omitted)\n",
      result.variable.escape_debug(),
      result.path.to_string_lossy().escape_debug(),
      result.categories.len(),
      result.plotted_rows,
      result.omitted_rows
    ),
    ExecutionResult::BayesPlot(result) => {
      let mut out = format!(
        "Saved Bayesian {} diagnostics to {} ({} parameters, chains = {}, draws per chain = {})\n",
        result.kind.as_str(),
        result.path.to_string_lossy().escape_debug(),
        result.parameters.len(),
        result.chains,
        result.draws
      );
      if result.constant_chain_count > 0 {
        out.push_str("Warning. Constant parameter traces detected. Check chain mixing.\n");
      }
      out
    }
    ExecutionResult::Histogram(result) => histogram_artifact(result),
    ExecutionResult::QuantileSlopePlot(result) => quantile_slope_plot(result),
    ExecutionResult::Export(result) => format!(
      "Exported {} rows, {} columns to {}\n",
      result.dataset.row_count,
      result.dataset.columns.len(),
      result.path.to_string_lossy().escape_debug()
    ),
    ExecutionResult::Logit(result) => format!(
      "Binary logit maximum likelihood ({})\nOutcome: {}; N = {}; events = {}; converged in {} information evaluations\nCandidate rows = {}; excluded missing/nonfinite = {}\nLog likelihood = {}; null log likelihood = {}; {lr_label}({}) = {}; p-value = {}\nMcFadden pseudo R2 = {}\n{inference_note}\n{}",
      binary_covariance_note(
        result.robust,
        result.cluster.as_ref(),
        "model-based inverse Fisher information"
      ),
      result.outcome.escape_debug(),
      result.observation_count,
      result.event_count,
      result.iterations,
      result
        .sample
        .as_ref()
        .map_or(result.observation_count, |sample| sample.total_observations),
      result
        .sample
        .as_ref()
        .map_or(0, |sample| sample.dropped_observations),
      inference_number(result.log_likelihood),
      inference_number(result.null_log_likelihood),
      result.likelihood_ratio_df,
      inference_number(result.likelihood_ratio),
      result
        .likelihood_ratio_p_value
        .map(logit_number)
        .unwrap_or_else(|| "NA".to_owned()),
      inference_number(result.mcfadden_r_squared),
      logit_estimates(&result.coefficients),
      lr_label = if result.robust {
        "descriptive LR difference"
      } else {
        "LR chi2"
      },
      inference_note = format_args!(
        "{}{}",
        binary_inference_note(result.robust, result.cluster.is_some()),
        binary_wald_note(result.omnibus_wald.as_ref())
      ),
    ),
    ExecutionResult::LogitMarginalEffects(result) => format!(
      "Logit continuous average partial effects; retained estimation N = {}\nOriginal-variable derivatives include the product rule for c.x#c.z and factor-by-continuous terms. These derivatives are not discrete changes. Factor levels and other covariates stay at their observed retained-row values.\nDelta-method uncertainty conditional on observed estimation X; {}, asymptotic normal 95% intervals.\n{}{}",
      result.observation_count,
      binary_covariance_note(
        result.robust,
        result.cluster.as_ref(),
        "model-based covariance"
      ),
      logit_estimates(&result.effects),
      if result.effects.is_empty() {
        "No predictor effects in an intercept-only model.\n"
      } else {
        ""
      }
    ),
    ExecutionResult::BinaryDiscreteChange(result) => format!(
      "{} discrete average probability change; retained estimation N = {}\nPredictor {} set from {} to {}; other predictors stay at their observed retained-row values.\nDelta-method uncertainty conditional on observed estimation X; {}, asymptotic normal 95% interval. This is not a causal effect.\n{}",
      if result.model == tabdat_stats::BinaryModel::Logit {
        "Logit"
      } else {
        "Probit"
      },
      result.observation_count,
      result.predictor.escape_debug(),
      result.from_value,
      result.to_value,
      binary_covariance_note(
        result.robust,
        result.cluster.as_ref(),
        if result.model == tabdat_stats::BinaryModel::Logit {
          "model-based Fisher information covariance"
        } else {
          "model-based observed-information covariance"
        }
      ),
      logit_estimates(std::slice::from_ref(&result.effect)),
    ),
    ExecutionResult::BinaryFactorContrasts(result) => {
      let effects = result
        .contrasts
        .iter()
        .map(|contrast| contrast.effect.clone())
        .collect::<Vec<_>>();
      format!(
        "{} average factor probability contrasts; retained estimation N = {}\nFactor {}; baseline level {}. Products use the selected factor level. Other inputs stay at their observed retained-row values.\nDelta-method uncertainty conditional on observed estimation X; {}, asymptotic normal 95% intervals. These are not causal effects.\n{}",
        if result.model == tabdat_stats::BinaryModel::Logit {
          "Logit"
        } else {
          "Probit"
        },
        result.observation_count,
        result.factor_variable.escape_debug(),
        result.baseline_level.escape_debug(),
        binary_covariance_note(
          result.robust,
          result.cluster.as_ref(),
          if result.model == tabdat_stats::BinaryModel::Logit {
            "model-based Fisher information covariance"
          } else {
            "model-based observed-information covariance"
          }
        ),
        logit_estimates(&effects),
      )
    }
    ExecutionResult::NormalizedCommonNestedLogit(result) => format!(
      "Normalized common-scale nested choice maximum likelihood\nOutcome: {}; independent choice sets = {}; alternative rows = {}; alternatives per set = {}\nGroup: {}; alternative: {}; nest: {}; alternative/nest map = {:?}/{:?}\nCandidate sets = {}; whole-set exclusions = {}; selected fit iterations = {}; converged starts = {}/2\nPreferred common-utility normalization with ONE shared positive scale; not unrestricted nest-specific scales.\nFull joint natural-utility observed-Hessian covariance, correction1, asymptotic normal95; no uniform-null omnibus chi-square.\nLog likelihood = {}; fitted scale=1 conditional restriction = {}; independence LR chi2({}) = {}; p-value = {}\nSlope/upper coefficients (H0=0):\n{}\nShared inclusive-value diagnostic (H0=1; natural-scale Wald interval may cross zero):\n{}\nFitted IV bounds (0,1] satisfied: {}{}",
      result.outcome.escape_debug(),
      result.choice_set_count,
      result.observation_count,
      result.choice_set_size,
      result.group_variable.escape_debug(),
      result.alternative_variable.escape_debug(),
      result.nest_variable.escape_debug(),
      result.alternative_levels,
      result.alternative_nests,
      result.candidate_choice_set_count,
      result.excluded_choice_set_count,
      result.iterations,
      result.converged_starts,
      inference_number(result.log_likelihood),
      inference_number(result.restricted_log_likelihood),
      result.independence_df,
      inference_number(result.independence_likelihood_ratio),
      logit_number(result.independence_p_value),
      logit_estimates(&result.coefficients),
      logit_estimates(std::slice::from_ref(&result.dissimilarity)),
      result.random_utility_iv_bounds_satisfied,
      if result.random_utility_iv_bounds_satisfied {
        ""
      } else {
        "\nWARNING: fitted common inclusive value violates RUM bounds; preferred normalization does not make this fit random-utility consistent."
      },
    ),
    ExecutionResult::NonNormalizedNestedLogit(result) => format!(
      "Non-normalized two-level nested choice maximum likelihood\nOutcome: {}; independent choice sets = {}; alternative rows = {}; alternatives per set = {}\nGroup: {}; alternative: {}; nest: {}; alternative/nest map = {:?}/{:?}\nCandidate sets = {}; whole-set exclusions = {}; selected fit iterations = {}; converged starts = {}/2\nLower utilities retain levels: NOT the preferred common-utility RUM normalization.\nFull joint observed-Hessian covariance, correction1, asymptotic normal95; no uniform-null omnibus chi-square.\nLog likelihood = {}; fitted scale=1 conditional restriction = {}; independence LR chi2({}) = {}; p-value = {}\nSlope/upper coefficients (H0=0):\n{}\nInclusive-value diagnostics (H0=1; natural-scale Wald intervals may cross zero):\n{}\nFitted IV bounds (0,1] satisfied: {}{}",
      result.outcome.escape_debug(),
      result.choice_set_count,
      result.observation_count,
      result.choice_set_size,
      result.group_variable.escape_debug(),
      result.alternative_variable.escape_debug(),
      result.nest_variable.escape_debug(),
      result.alternative_levels,
      result.alternative_nests,
      result.candidate_choice_set_count,
      result.excluded_choice_set_count,
      result.iterations,
      result.converged_starts,
      inference_number(result.log_likelihood),
      inference_number(result.restricted_log_likelihood),
      result.independence_df,
      inference_number(result.independence_likelihood_ratio),
      logit_number(result.independence_p_value),
      logit_estimates(&result.coefficients),
      logit_estimates(
        &result
          .dissimilarities
          .iter()
          .map(|d| d.estimate.clone())
          .collect::<Vec<_>>()
      ),
      result.random_utility_iv_bounds_satisfied,
      if result.random_utility_iv_bounds_satisfied {
        ""
      } else {
        "\nWARNING: fitted inclusive values violate RUM bounds; higher likelihood is not random-utility consistency."
      },
    ),
    ExecutionResult::PoissonGee(r) => format!(
      "Poisson log-link exchangeable GEE (population averaged){}\nOutcome: {}; N = {}; groups = {}; balanced T = {}; zero-total groups retained = {}\nLegacy normalized-Pearson rho = {}; Pearson RSS/N normalizer = {} (not working variance scale)\nFixed working variance scale1; group sandwich correction G/(G-1) = {}; normal95/z and slope-Wald chi-square inference; no likelihood/LR.\nConverged in {} full updates; scaled score {:.3e}; expected-Fisher step {:.3e}.\nWorking covariance, slope Wald chi2({}) = {}; p = {}\n{}\nGroup sandwich covariance, slope Wald chi2({}) = {}; p = {}\n{}\n{scope} Independent groups and correct mean required for sandwich interpretation.",
      gee_postestimation(r.postestimation_covariance),
      r.outcome.escape_debug(),
      r.observation_count,
      r.group_count,
      r.group_size,
      r.zero_total_group_count,
      inference_number(r.rho),
      inference_number(r.pearson_normalizer),
      inference_number(r.sandwich_correction),
      r.iterations,
      r.max_abs_scaled_score,
      r.max_abs_scaled_newton_step,
      r.working.wald_df,
      inference_number(r.working.wald_statistic),
      logit_number(r.working.wald_p_value),
      logit_estimates(&r.working.coefficients),
      r.sandwich.wald_df,
      inference_number(r.sandwich.wald_statistic),
      logit_number(r.sandwich.wald_p_value),
      logit_estimates(&r.sandwich.coefficients),
      scope = if r.postestimation_covariance.is_some() {
        "Use mu or xb for pointwise uncertainty. No group effects or count probabilities."
      } else {
        "Marginal mean n, index xb and residuals only; no group effects/count probabilities."
      }
    ),
    ExecutionResult::GaussianLogGee(result) => {
      let r = &result.fit;
      format!(
        "Gaussian log-link independent GEE (population averaged){}\nOutcome {} · N = {} · excluded = {} · groups = {} · size {}..{} · singletons = {}\nWorking correlation R = I. Pearson scale RSS/N = {}. Fitted mean exp(Xb).\nGauss-Newton converged in {} updates. Normalized score {:.3e}, relative step {:.3e}.\nNormal 95% intervals. Working covariance (RSS/N) times inverse J'J.\nSlope Wald chi2({}) = {}, p = {}\n{}\nGroup-score sandwich with G/(G-1) = {}.\nSlope Wald chi2({}) = {}, p = {}\n{}\nUse predict with mean, xb or residuals. Inference assumes independent groups.\n",
        gee_postestimation(r.postestimation_covariance),
        r.outcome.escape_debug(),
        r.observation_count,
        r.sample.dropped_observations,
        r.group_count,
        r.minimum_group_size,
        r.maximum_group_size,
        r.singleton_group_count,
        inference_number(r.phi),
        r.iterations,
        r.max_abs_scaled_score,
        result.relative_full_gauss_newton_step,
        r.working.wald_df,
        inference_number(r.working.wald_statistic),
        logit_number(r.working.wald_p_value),
        logit_estimates(&r.working.coefficients),
        inference_number(result.sandwich_correction),
        r.sandwich.wald_df,
        inference_number(r.sandwich.wald_statistic),
        logit_number(r.sandwich.wald_p_value),
        logit_estimates(&r.sandwich.coefficients)
      )
    }
    ExecutionResult::GaussianGee(r)
      if r.correlation == tabdat_stats::GaussianGeeCorrelation::Independent =>
    {
      format!(
        "Gaussian identity-link independent GEE (population averaged){}\nOutcome: {}; N = {}; groups = {}; group size {}..{}; singletons = {}\nPearson scale RSS/N = {}; fixed working correlation is zero (R = I); within-group pair moments are not estimated.\n{sandwich_note}\nSolved by one direct QR fit; inverse-bread-scaled score {:.3e}.\nWorking covariance, slope Wald chi2({}) = {}; p = {}\n{}\nUnit-sandwich covariance, slope Wald chi2({}) = {}; p = {}\n{}\nPredictions are population marginal means/index/residuals, not group effects.\n",
        gee_postestimation(r.postestimation_covariance),
        r.outcome.escape_debug(),
        r.observation_count,
        r.group_count,
        r.minimum_group_size,
        r.maximum_group_size,
        r.singleton_group_count,
        inference_number(r.phi),
        r.max_abs_scaled_score,
        r.working.wald_df,
        inference_number(r.working.wald_statistic),
        logit_number(r.working.wald_p_value),
        logit_estimates(&r.working.coefficients),
        r.sandwich.wald_df,
        inference_number(r.sandwich.wald_statistic),
        logit_number(r.sandwich.wald_p_value),
        logit_estimates(&r.sandwich.coefficients),
        sandwich_note = gee_covariance_note(
          r.sandwich.group_adjustment,
          "Working covariance is RSS/N times inverse X'X; group-score sandwich is uncorrected; normal95 coefficient inference; no finite-sample correction."
        )
      )
    }
    ExecutionResult::GaussianGee(r) => format!(
      "Gaussian identity-link exchangeable GEE (population averaged){}\nOutcome: {}; N = {}; groups = {}; group size {}..{}; singletons = {}\nPearson scale RSS/N = {}; ordered-pair-weighted correlation = {}; ordered pairs = {}\n{sandwich_note}\nConverged in {} updates; inverse-bread-scaled score {:.3e}.\nWorking covariance, slope Wald chi2({}) = {}; p = {}\n{}\nUnit-sandwich covariance, slope Wald chi2({}) = {}; p = {}\n{}\nPredictions are population marginal means/index/residuals, not group effects.\n",
      gee_postestimation(r.postestimation_covariance),
      r.outcome.escape_debug(),
      r.observation_count,
      r.group_count,
      r.minimum_group_size,
      r.maximum_group_size,
      r.singleton_group_count,
      inference_number(r.phi),
      inference_number(r.rho),
      r.ordered_pair_count,
      r.iterations,
      r.max_abs_scaled_score,
      r.working.wald_df,
      inference_number(r.working.wald_statistic),
      logit_number(r.working.wald_p_value),
      logit_estimates(&r.working.coefficients),
      r.sandwich.wald_df,
      inference_number(r.sandwich.wald_statistic),
      logit_number(r.sandwich.wald_p_value),
      logit_estimates(&r.sandwich.coefficients),
      sandwich_note = gee_covariance_note(
        r.sandwich.group_adjustment,
        "Working and uncorrected group sandwich covariance; normal95 coefficient inference; no finite-sample correction."
      )
    ),
    ExecutionResult::GaussianGeeUnstructured(_) | ExecutionResult::GaussianGeeAr1(_) => {
      let (r, label, scale, correlation) = match result {
        ExecutionResult::GaussianGeeUnstructured(r) if r.pooled_pivot.is_some() => {
          let d = r.pooled_pivot.as_ref().unwrap();
          (r.as_ref(), "unstructured pooled-pivot", "N",
           format!("Pooled residual moments use all rows. Positive pivots give {} score rows at {:?}.\nZero score weight at {:?}. This sensitivity fit conditions on the selected periods.", d.score_observation_count, d.score_time_values, d.zero_weight_time_values))
        }
        ExecutionResult::GaussianGeeUnstructured(r) => (
          r.as_ref(), "unstructured", "(N-K)",
          "Period-standardized residual-moment R; positive definiteness required, no projection; differs from Stata's pooled-denominator formula.".to_owned(),
        ),
        ExecutionResult::GaussianGeeAr1(r) => (
          &r.fit, "AR(1)", "N",
          format!("Adjacent-pair Pearson rho = {}; adjacent pairs = {}.", inference_number(r.rho), r.adjacent_pair_count),
        ),
        _ => unreachable!(),
      };
      format!(
        "Gaussian identity-link {label} GEE (population averaged){}\nOutcome: {}; N = {}; entities = {}; balanced T = {}\nTime variable: {}; periods: {:?}; Pearson scale RSS/{scale} = {}\n{correlation}\n{sandwich_note}\nConverged in {} updates; inverse-bread-scaled score {:.3e}.\nWorking covariance, slope Wald chi2({}) = {}; p = {}\n{}\nPanel-cluster sandwich covariance, slope Wald chi2({}) = {}; p = {}\n{}\nPredictions are population marginal means/index/residuals, not entity effects.\n",
        gee_postestimation(r.postestimation_covariance),
        r.outcome.escape_debug(),
        r.observation_count,
        r.group_count,
        r.period_count,
        r.time_variable.escape_debug(),
        r.time_values,
        inference_number(r.phi),
        r.iterations,
        r.max_abs_scaled_score,
        r.working.wald_df,
        inference_number(r.working.wald_statistic),
        logit_number(r.working.wald_p_value),
        logit_estimates(&r.working.coefficients),
        r.sandwich.wald_df,
        inference_number(r.sandwich.wald_statistic),
        logit_number(r.sandwich.wald_p_value),
        logit_estimates(&r.sandwich.coefficients),
        sandwich_note = gee_covariance_note(
          r.sandwich.group_adjustment,
          "Working and uncorrected panel-cluster sandwich covariance; normal95 coefficient inference; no finite-sample correction."
        )
      )
    }
    ExecutionResult::NormalPoisson(r) => {
      let mut estimates = r.coefficients.clone();
      estimates.push(r.ln_variance.clone());
      format!(
        "Normal random-intercept Poisson (model-based)\nOutcome: {}; N = {}; groups = {}; group size {}..{}\nAll zero-total groups retained = {}; singletons = {}\nMean-zero Gaussian log effects; variance is not mean-one gamma mixing.\nInverse full joint observed information without DF correction; normal95 inference. lnsigma2 z tests variance=1, not zero variance.\nLog likelihood = {}; same-sample pooled Poisson = {}\nVariance boundary LR = {}; 50:50 chi-square(0,1) p = {}\nSlope Wald chi2({}) = {}; p = {}\nsigma = {}; delta SE = {}; log-Wald95 CI [{}, {}]\nConverged in {} iterations; scaled score {:.3e}, undamped step {:.3e}\nAdaptive80/96 GH maximum relative discrepancy {:.3e} (not an error bound).\nPredictions: xb=Xbeta; population n=exp(Xbeta+variance/2), not posterior group effects.\n{}",
        r.outcome.escape_debug(),
        r.observation_count,
        r.group_count,
        r.minimum_group_size,
        r.maximum_group_size,
        r.zero_total_group_count,
        r.singleton_group_count,
        inference_number(r.log_likelihood),
        inference_number(r.poisson_log_likelihood),
        inference_number(r.variance_likelihood_ratio),
        logit_number(r.variance_likelihood_ratio_p_value),
        r.wald_df,
        inference_number(r.wald_statistic),
        logit_number(r.wald_p_value),
        inference_number(r.sigma),
        inference_number(r.sigma_standard_error),
        inference_number(r.sigma_confidence_lower),
        inference_number(r.sigma_confidence_upper),
        r.iterations,
        r.max_abs_scaled_score,
        r.max_abs_scaled_newton_step,
        r.max_relative_quadrature_difference,
        logit_estimates(&estimates)
      )
    }
    ExecutionResult::GammaPoisson(r) => {
      let mut estimates = r.coefficients.clone();
      estimates.push(r.ln_alpha.clone());
      format!(
        "Shared-gamma random-effects Poisson (model-based)\nOutcome: {}; N = {}; groups = {}; group size {}..{}\nAll zero-total groups retained = {}; singletons = {}\nMean-one Gamma multiplicative effects; alpha is shared group variance, not row-NB mixing.\nInverse full joint observed information without DF correction; normal95 inference. ln(alpha) z tests alpha=1, not alpha=0.\nLog likelihood = {}; same-sample pooled Poisson = {}\nDispersion boundary LR = {}; 50:50 chi-square(0,1) p = {}\nSlope Wald chi2({}) = {}; p = {}\nalpha = {}; delta SE = {}; log-Wald95 CI [{}, {}]\nConverged in {} information evaluations; scaled score {:.3e}, undamped step {:.3e}\nPredictions are marginal population means/index/residuals, not posterior group effects.\n{}",
        r.outcome.escape_debug(),
        r.observation_count,
        r.group_count,
        r.minimum_group_size,
        r.maximum_group_size,
        r.zero_total_group_count,
        r.singleton_group_count,
        inference_number(r.log_likelihood),
        inference_number(r.poisson_log_likelihood),
        inference_number(r.dispersion_likelihood_ratio),
        logit_number(r.dispersion_likelihood_ratio_p_value),
        r.wald_df,
        inference_number(r.wald_statistic),
        logit_number(r.wald_p_value),
        inference_number(r.alpha),
        inference_number(r.alpha_standard_error),
        inference_number(r.alpha_confidence_lower),
        inference_number(r.alpha_confidence_upper),
        r.iterations,
        r.max_abs_scaled_score,
        r.max_abs_scaled_newton_step,
        logit_estimates(&estimates)
      )
    }
    ExecutionResult::ConditionalPoisson(r) => format!(
      "Conditional fixed-effects Poisson (model-based)\nOutcome: {}; groups = {}; N = {}; group size {}..{}\nJoint-finite rows = {}; zero-total groups excluded = {} ({} rows); all candidate rows = {}\nConditions on selected group totals; no common intercept. Inverse conditional information without DF correction; normal95 coefficient inference.\nConditional log likelihood = {}; same-total zero-slope null = {}; LR chi2({}) = {}; p = {}\nSlope Wald chi2({}) = {}; p = {}; converged in {} information evaluations\nPredictions use retained positive-group normalizations, not population/new-group forecasts.\n{}",
      r.outcome.escape_debug(),
      r.group_count,
      r.observation_count,
      r.minimum_group_size,
      r.maximum_group_size,
      r.joint_finite_observation_count,
      r.zero_total_group_count,
      r.zero_total_observation_count,
      r.sample.total_observations,
      inference_number(r.conditional_log_likelihood),
      inference_number(r.null_conditional_log_likelihood),
      r.likelihood_ratio_df,
      inference_number(r.likelihood_ratio),
      logit_number(r.likelihood_ratio_p_value),
      r.predictor_names.len(),
      inference_number(r.wald_statistic),
      logit_number(r.wald_p_value),
      r.iterations,
      logit_estimates(&r.coefficients)
    ),
    ExecutionResult::ConditionalLogitMarginalEffects(result) => {
      let mut output = format!(
        "Conditional logit average probability derivatives\n{} retained choice sets. One alternative's attribute varies at a time.\nDelta-method standard errors and 95% normal intervals.\n",
        result.choice_set_count,
      );
      output.push_str("Outcome alternative\tChanged alternative\tAttribute\tDerivative\tSE\tz\tp\t95% lower\t95% upper\n");
      for effect in &result.effects {
        let estimate = &effect.estimate;
        writeln!(
          output,
          "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
          effect.outcome_alternative,
          effect.changed_alternative,
          estimate.name.escape_debug(),
          inference_number(estimate.value),
          inference_number(estimate.standard_error),
          inference_number(estimate.statistic),
          logit_number(estimate.p_value),
          inference_number(estimate.confidence_lower),
          inference_number(estimate.confidence_upper)
        )
        .unwrap();
      }
      output
    }
    ExecutionResult::ConditionalLogit(result) => format!(
      "Single-choice conditional logit maximum likelihood\nOutcome: {}; independent choice sets = {}; alternative rows = {}; alternatives per set = {}\nGroup: {}; alternative: {}; available levels = {:?}; chosen counts = {:?}\nCandidate choice sets = {}; whole-set exclusions = {}; converged in {} information evaluations\nCommon group intercepts cancel; joint model-based Fisher covariance without N-K/G-K correction, normal95 inference.\nLog likelihood = {}; equal-probability null = {}; LR chi2({}) = {}; p-value = {}; McFadden pseudo R2 = {}\n{}",
      result.outcome.escape_debug(),
      result.choice_set_count,
      result.observation_count,
      result.choice_set_size,
      result.group_variable.escape_debug(),
      result.alternative_variable.escape_debug(),
      result.alternative_levels,
      result.chosen_counts,
      result.candidate_choice_set_count,
      result.excluded_choice_set_count,
      result.iterations,
      inference_number(result.log_likelihood),
      inference_number(result.null_log_likelihood),
      result.likelihood_ratio_df,
      inference_number(result.likelihood_ratio),
      logit_number(result.likelihood_ratio_p_value),
      inference_number(result.mcfadden_r_squared),
      logit_estimates(&result.coefficients),
    ),
    ExecutionResult::CoxPhTest(result) => crate::parametric::ph_test(result),
    ExecutionResult::ProportionalOddsTest(result) => format!(
      "Proportional-odds score test (expected information)\nOutcome: {}; retained N = {}; category levels = {:?}\nNull hypothesis: equal slopes across cutpoints\nScore chi2({}) = {}; p-value = {}\n",
      result.outcome.escape_debug(),
      result.observation_count,
      result.category_levels,
      result.degrees_of_freedom,
      inference_number(result.statistic),
      logit_number(result.p_value),
    ),
    ExecutionResult::OrdinalLogitMarginalEffects(result) => {
      let effect_description = result.discrete_predictor.as_ref().map_or_else(
        || "continuous average probability derivatives".into(),
        |name| {
          format!(
            "average probability changes for {} from 0 to 1",
            name.escape_debug()
          )
        },
      );
      let mut output = format!(
        "Ordered logit {effect_description}\nRetained estimation N = {}; model-based delta-method 95% intervals\nCategory\tPredictor\tEffect\tStd. Err.\tz\tP>|z|\t95% Lower\t95% Upper\n",
        result.observation_count,
      );
      for effect in &result.effects {
        writeln!(
          output,
          "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
          effect.category,
          effect.predictor.escape_debug(),
          inference_number(effect.value),
          inference_number(effect.standard_error),
          effect
            .statistic
            .map_or_else(|| "NA".into(), inference_number),
          effect.p_value.map_or_else(|| "NA".into(), logit_number),
          inference_number(effect.confidence_lower),
          inference_number(effect.confidence_upper),
        )
        .unwrap();
      }
      output
    }
    ExecutionResult::OrdinalLogit(result) => {
      let estimates = result
        .coefficients
        .iter()
        .chain(result.cutpoints.iter().map(|cut| &cut.estimate))
        .cloned()
        .collect::<Vec<_>>();
      format!(
        "Proportional-odds ordered logit (model-based observed information)\nOutcome: {}; N = {}; converged in {} information evaluations\nCategory levels = {:?}; counts = {:?}\nCandidate rows = {}; excluded missing/nonfinite = {}\nLog likelihood = {}; cutpoints-only log likelihood = {}; LR chi2({}) = {}; p-value = {}\nMcFadden pseudo R2 = {}\n{}",
        result.outcome.escape_debug(),
        result.observation_count,
        result.iterations,
        result.category_levels,
        result.category_counts,
        result
          .sample
          .as_ref()
          .map_or(result.observation_count, |s| s.total_observations),
        result.sample.as_ref().map_or(0, |s| s.dropped_observations),
        inference_number(result.log_likelihood),
        inference_number(result.null_log_likelihood),
        result.likelihood_ratio_df,
        inference_number(result.likelihood_ratio),
        logit_number(result.likelihood_ratio_p_value),
        inference_number(result.mcfadden_r_squared),
        logit_estimates(&estimates),
      )
    }
    ExecutionResult::MultinomialLogit(result) => format!(
      "Multinomial logit maximum likelihood (model-based joint Fisher information)\nOutcome: {}; N = {}; base outcome = {}; converged in {} information evaluations\nCategory levels = {:?}; counts = {:?}\nCandidate rows = {}; excluded missing/nonfinite = {}\nLog likelihood = {}; null log likelihood = {}; LR chi2({}) = {}; p-value = {}\nMcFadden pseudo R2 = {}\nJoint covariance without N-K correction; asymptotic normal 95% intervals.\n{}",
      result.outcome.escape_debug(),
      result.observation_count,
      result.base_outcome,
      result.iterations,
      result.category_levels,
      result.category_counts,
      result
        .sample
        .as_ref()
        .map_or(result.observation_count, |s| s.total_observations),
      result.sample.as_ref().map_or(0, |s| s.dropped_observations),
      inference_number(result.log_likelihood),
      inference_number(result.null_log_likelihood),
      result.likelihood_ratio_df,
      inference_number(result.likelihood_ratio),
      result
        .likelihood_ratio_p_value
        .map(logit_number)
        .unwrap_or_else(|| "NA".into()),
      inference_number(result.mcfadden_r_squared),
      multinomial_estimates(&result.coefficients),
    ),
    ExecutionResult::MultinomialIia(result) => format!(
      "Hausman–McFadden IIA test\nExcluded outcome = {}; full N = {}; reduced N = {}; comparison base = {}\nChi2({}) = {}; p-value = {}\n",
      result.excluded_category,
      result.full_count,
      result.reduced_count,
      result.base_outcome,
      result.degrees_of_freedom,
      inference_number(result.statistic),
      logit_number(result.p_value),
    ),
    ExecutionResult::MultinomialEffectsAtMeans(result) => {
      let mut output = format!(
        "Multinomial logit probability derivatives at retained predictor means\nRetained estimation N = {}; base outcome = {}; model-based delta-method 95% intervals\n",
        result.margins.observation_count, result.margins.base_outcome,
      );
      for (name, value) in result.predictor_names.iter().zip(&result.predictor_means) {
        writeln!(
          output,
          "Mean {} = {}",
          name.escape_debug(),
          inference_number(*value)
        )
        .unwrap();
      }
      for (category, probability) in result
        .margins
        .category_levels
        .iter()
        .zip(&result.probabilities)
      {
        writeln!(
          output,
          "Pr(outcome = {category}) = {}",
          inference_number(*probability)
        )
        .unwrap();
      }
      if !result.margins.effects.is_empty() {
        output.push_str(&multinomial_estimates(&result.margins.effects));
      }
      output
    }
    ExecutionResult::MultinomialMarginalEffects(result) => format!(
      "Multinomial logit continuous average partial effects; retained estimation N = {}\nAll category probabilities; base outcome = {}. Predictor-column derivatives, not at-means effects or discrete changes.\nDelta-method uncertainty conditional on observed estimation X; full joint model-based covariance, asymptotic normal 95% intervals.\n{}{}",
      result.observation_count,
      result.base_outcome,
      multinomial_estimates(&result.effects),
      if result.effects.is_empty() {
        "No predictor effects in an intercept-only model.\n"
      } else {
        ""
      },
    ),
    ExecutionResult::Probit(result) => format!(
      "Binary probit maximum likelihood ({})\nOutcome: {}; N = {}; events = {}; converged in {} information evaluations\nCandidate rows = {}; excluded missing/nonfinite = {}\nLog likelihood = {}; null log likelihood = {}; {lr_label}({}) = {}; p-value = {}\nMcFadden pseudo R2 = {}\n{inference_note}\n{}",
      binary_covariance_note(
        result.robust,
        result.cluster.as_ref(),
        "model-based inverse observed information"
      ),
      result.outcome.escape_debug(),
      result.observation_count,
      result.event_count,
      result.iterations,
      result
        .sample
        .as_ref()
        .map_or(result.observation_count, |sample| sample.total_observations),
      result
        .sample
        .as_ref()
        .map_or(0, |sample| sample.dropped_observations),
      inference_number(result.log_likelihood),
      inference_number(result.null_log_likelihood),
      result.likelihood_ratio_df,
      inference_number(result.likelihood_ratio),
      result
        .likelihood_ratio_p_value
        .map(logit_number)
        .unwrap_or_else(|| "NA".to_owned()),
      inference_number(result.mcfadden_r_squared),
      logit_estimates(&result.coefficients),
      lr_label = if result.robust {
        "descriptive LR difference"
      } else {
        "LR chi2"
      },
      inference_note = format_args!(
        "{}{}",
        binary_inference_note(result.robust, result.cluster.is_some()),
        binary_wald_note(result.omnibus_wald.as_ref())
      ),
    ),
    ExecutionResult::ProbitMarginalEffects(result) => format!(
      "Probit continuous average partial effects; retained estimation N = {}\nOriginal-variable derivatives include the product rule for c.x#c.z and factor-by-continuous terms. These derivatives are not discrete changes. Factor levels and other covariates stay at their observed retained-row values.\nDelta-method uncertainty conditional on observed estimation X; {}, asymptotic normal 95% intervals.\n{}{}",
      result.observation_count,
      binary_covariance_note(
        result.robust,
        result.cluster.as_ref(),
        "model-based covariance"
      ),
      logit_estimates(&result.effects),
      if result.effects.is_empty() {
        "No predictor effects in an intercept-only model.\n"
      } else {
        ""
      }
    ),
    ExecutionResult::HeckmanTwoStep(result) => format!(
      "Heckman two-step sample selection (IID Gaussian model; not joint ML)\nOutcome: {}; selection: {}; eligible N = {}; selected = {}; unselected = {}\nCandidate rows = {}; excluded = {}\nSelection equation (observed probit ML covariance):\n{}Augmented outcome equation (corrected generated-regressor covariance):\n{}Sigma = {}; rho = {} (moment points only; no scale/correlation SEs)\nSelection-stage log likelihood ONLY = {}\nSeparate covariance blocks, correction1, asymptotic normal95; no joint ML/LR or cross-equation inference.\n{}Exclusion validity is a user assumption, not tested. Coefficients are latent-mean associations, not causal effects.\nUse predict ..., xb / pr / mills / ycond / yexpected for point projections.\nFor log outcomes, expcond and expall give original-scale means. Use sigma for the fitted scale.\n",
      result.outcome.escape_debug(),
      result.selection.outcome.escape_debug(),
      result.selection.observation_count,
      result.selected_count,
      result.unselected_count,
      result
        .selection
        .sample
        .as_ref()
        .map_or(result.selection.observation_count, |s| s.total_observations),
      result
        .selection
        .sample
        .as_ref()
        .map_or(0, |s| s.dropped_observations),
      logit_estimates(&result.selection.coefficients),
      logit_estimates(&result.coefficients),
      inference_number(result.sigma),
      inference_number(result.rho),
      inference_number(result.selection.log_likelihood),
      if result.excluded_selection_predictors.is_empty() {
        "WARNING: No excluded selection predictor; identification relies on Gaussian functional form and may be weak.\n"
      } else {
        ""
      },
    ),
    ExecutionResult::HeckmanMl(result) => format!(
      "Heckman sample selection (joint IID Gaussian maximum likelihood)\nOutcome: {}; selection: {}; eligible N = {}; selected = {}; unselected = {}\nCandidate rows = {}; excluded = {}\nOutcome equation:\n{}Selection equation:\n{}Ancillary parameters:\n{}Sigma = {} (SE {}, log-Wald95 [{}, {}]); rho = {} (SE {}, atanh-Wald95 [{}, {}]); lambda = {} (SE {}, delta-normal95 [{}, {}])\nJoint log likelihood = {}; independence LR chi2(1) = {} (p = {})\nFull joint inverse observed-information covariance; correction1; asymptotic normal95. Iterations = {}; scaled score = {}; scaled step = {}.\n{}Exclusion validity is a user assumption, not tested. Coefficients are latent-mean associations, not causal effects.\nUse predict ..., xb / pr / mills / ycond / yexpected for point projections.\nFor log outcomes, expcond and expall give original-scale means. Use sigma for the fitted scale.\n",
      result.outcome.escape_debug(),
      result.selection_outcome.escape_debug(),
      result.observation_count,
      result.selected_count,
      result.unselected_count,
      result
        .selection_sample
        .as_ref()
        .map_or(result.observation_count, |sample| sample.total_observations),
      result
        .selection_sample
        .as_ref()
        .map_or(0, |sample| sample.dropped_observations),
      logit_estimates(&result.outcome_coefficients),
      logit_estimates(&result.selection_coefficients),
      logit_estimates(&result.ancillary_coefficients),
      inference_number(result.sigma),
      inference_number(result.sigma_standard_error),
      inference_number(result.sigma_confidence_lower),
      inference_number(result.sigma_confidence_upper),
      inference_number(result.rho),
      inference_number(result.rho_standard_error),
      inference_number(result.rho_confidence_lower),
      inference_number(result.rho_confidence_upper),
      inference_number(result.lambda),
      inference_number(result.lambda_standard_error),
      inference_number(result.lambda_confidence_lower),
      inference_number(result.lambda_confidence_upper),
      inference_number(result.log_likelihood),
      inference_number(result.independence_lr_chi_square),
      inference_number(result.independence_lr_p_value),
      result.iterations,
      inference_number(result.max_abs_scaled_score),
      inference_number(result.max_abs_scaled_step),
      if result.excluded_selection_predictors.is_empty() {
        "WARNING: No excluded selection predictor; identification relies on Gaussian functional form and may be weak.\n"
      } else {
        ""
      },
    ),
    ExecutionResult::TruncatedGaussian(result) => format!(
      "Lower-truncated Gaussian maximum likelihood (IID homoskedastic model)\nOutcome: {}; known lower limit = {}; retained N = {}\nCandidate rows = {}; excluded joint missing/nonfinite = {}; Newton iterations = {}\nEvery retained outcome is strictly above the limit; conditional density, not censoring.\nLog likelihood = {}; refitted same-sample null log likelihood = {}\nLR chi2({}) = {}; p-value = {}\nFull joint beta/lnsigma inverse observed information; correction1; asymptotic normal95, not Student t.\n{}Sigma = {}; delta SE = {}; log-Wald95 interval = [{}, {}]\nNo sigma=0 Wald test. Coefficients describe the underlying latent mean, not the conditional observed mean.\nUse predict ..., xb for latent location; pr for population P(Y*>lower|X), NOT conditional probability1; mean for E[Y*|Y*>lower,X].\nUse estat margins for retained-X continuous conditional-mean effects, not causal effects.\n",
      result.outcome.escape_debug(),
      inference_number(result.lower_limit),
      result.observation_count,
      result
        .sample
        .as_ref()
        .map_or(result.observation_count, |s| s.total_observations),
      result.sample.as_ref().map_or(0, |s| s.dropped_observations),
      result.iterations,
      inference_number(result.log_likelihood),
      inference_number(result.null_log_likelihood),
      result.likelihood_ratio_df,
      inference_number(result.likelihood_ratio),
      result
        .likelihood_ratio_p_value
        .map(logit_number)
        .unwrap_or_else(|| "NA".into()),
      tobit_estimates(&result.coefficients),
      inference_number(result.scale.value),
      inference_number(result.scale.standard_error),
      inference_number(result.scale.confidence_lower),
      inference_number(result.scale.confidence_upper)
    ),
    ExecutionResult::TruncatedGaussianMarginalEffects(result) => format!(
      "Truncated Gaussian continuous conditional-mean average partial effects; retained estimation N = {}; lower limit = {}\nDerivatives of E[Y*|Y*>lower,X], not latent slopes, censored means, discrete changes or causal effects.\nConditional-on-X full joint beta/lnsigma delta covariance; correction1, asymptotic normal95.\n{}{}",
      result.observation_count,
      inference_number(result.lower_limit),
      tobit_estimates(&result.effects),
      if result.effects.is_empty() {
        "No predictor effects in an intercept-only model.\n"
      } else {
        ""
      }
    ),
    ExecutionResult::DifferenceGmmOverid(result) => {
      let label = if result.method == "hansen_j" {
        "Hansen J"
      } else {
        "Sargan"
      };
      format!(
        "{label} chi-squared({}) = {}, p = {}.\n",
        result.test.degrees_of_freedom, result.test.statistic, result.test.p_value
      )
    }
    ExecutionResult::DifferenceGmmSerialCorrelation(result) => {
      let mut output = format!(
        "Outcome: {}. Covariance: {}.\n",
        result.outcome.escape_debug(),
        result.covariance_method
      );
      append_difference_gmm_serial_tests(&mut output, &result.tests);
      output
    }
    ExecutionResult::DifferenceGmm(fit) => {
      let method = if fit.system {
        "Blundell–Bond system GMM"
      } else {
        "Arellano–Bond difference GMM"
      };
      let equation_label = if fit.system {
        "Differences"
      } else {
        "Equations"
      };
      let mut output = format!(
        "{method}, {} step\nOutcome: {}. Panel keys: {} and {}.\n{equation_label}: {} of {} source rows. Units: {}. Instruments: {}.\nCovariance: {}. Coefficient tests use a standard normal reference.\n",
        if fit.two_step { "two" } else { "one" },
        fit.outcome.escape_debug(),
        fit.id_variable.escape_debug(),
        fit.time_variable.escape_debug(),
        fit.equations.len(),
        fit.candidate_rows,
        fit.retained_units,
        fit.instrument_names.len(),
        fit.covariance_method,
      );
      if fit.system {
        writeln!(output, "Level equations: {}.", fit.level_equations.len()).unwrap();
      }
      for (label, variables) in [
        ("Predetermined covariates", &fit.predetermined_predictors),
        ("Endogenous covariates", &fit.endogenous_predictors),
      ] {
        if !variables.is_empty() {
          let names = variables
            .iter()
            .map(|name| name.escape_debug().to_string())
            .collect::<Vec<_>>()
            .join(", ");
          writeln!(output, "{label}: {names}").unwrap();
        }
      }
      if !fit.time_effect_periods.is_empty() {
        writeln!(
          output,
          "Common effects for {} equation periods.",
          fit.time_effect_periods.len()
        )
        .unwrap();
      }
      output.push_str("Term\tEstimate\tStd. error\tz\tP(two-sided)\n");
      for term in &fit.coefficients {
        let field = |value: Option<f64>| value.map_or_else(|| ".".into(), |v| v.to_string());
        writeln!(
          output,
          "{}\t{}\t{}\t{}\t{}",
          term.name.escape_debug(),
          term.value,
          field(term.standard_error),
          field(term.statistic),
          field(term.p_value)
        )
        .unwrap();
      }
      if let Some(test) = &fit.overidentification {
        let label = if fit.two_step { "Hansen J" } else { "Sargan" };
        writeln!(
          output,
          "{label} chi-squared({}) = {}, p = {}.",
          test.degrees_of_freedom, test.statistic, test.p_value
        )
        .unwrap();
      }
      append_difference_gmm_serial_tests(&mut output, &fit.serial_correlation);
      output
    }
    ExecutionResult::GmmComparison(r) => {
      let mut output = format!(
        "Clustered two-step GMM · {} · N = {} · {} clusters on {} · {} instruments\nStructural RMSE (N − K) = {}\nTerm\tEstimate\tFixed sandwich SE\tAuthor-updated information SE\n",
        r.outcome.escape_debug(), r.observation_count, r.cluster_count, r.cluster_variable.escape_debug(), r.instrument_count, r.root_mse,
      );
      for c in &r.coefficients {
        writeln!(
          output, "{}\t{}\t{}\t{}",
          c.term.escape_debug(), c.estimate, c.fixed_weight_standard_error, c.author_updated_standard_error
        ).unwrap();
      }
      if let (Some(j), Some(p), Some(updated), Some(updated_p)) =
        (r.fixed_weight_j, r.fixed_weight_j_p_value, r.author_updated_j, r.author_updated_j_p_value)
      {
        writeln!(output, "Fixed-weight Hansen J = {j}, p = {p}\nAuthor-updated objective = {updated}, p = {updated_p}\nChi-square({}) reference. Only the fixed-weight objective is minimized.", r.overidentification_df).unwrap();
      } else {
        output.push_str("Exactly identified. No overidentification test.\n");
      }
      if let Some(table) = &r.coefficient_table {
        writeln!(output, "Saved {} coefficients in inactive table {}.", table.row_count, table.source.display()).unwrap();
      }
      output
    }
    ExecutionResult::HansenJ(report) => format!(
      "Hansen J overidentification test (fixed two-step objective)\nN = {} · instruments = {} · parameters = {}\nChi-square({}) = {}, p = {}\nAssumes valid maintained moments and strong identification.\n",
      report.observation_count,
      report.instrument_count,
      report.parameter_count,
      report.degrees_of_freedom,
      inference_number(report.statistic),
      logit_number(report.p_value)
    ),
    ExecutionResult::LinearGmm(fit) => {
      let r = &fit.result;
      let units = if let Some(name) = &fit.cluster_variable {
        format!(
          "{} independent groups on {} (CR0)",
          r.cluster_count,
          name.escape_debug()
        )
      } else {
        "independent rows (HC0)".to_owned()
      };
      let l = fit.instrument_names().len();
      let k = r.parameter_names.len();
      let mut report = format!(
        "Two-step linear IV GMM\nOutcome {} · N = {} · excluded = {} · instruments = {l} · parameters = {k}\n2SLS pilot, uncentered moments, {units}.\nFixed-weight sandwich. Asymptotic normal 95% limits.\n{}\n",
        fit.outcome.escape_debug(),
        fit.sample.retained_count(),
        fit.sample.dropped_observations,
        logit_estimates(&r.estimates())
      );
      if let Some(test) = fit.hansen_j() {
        writeln!(
          report,
          "Hansen J chi2({}) = {}, p = {}",
          test.degrees_of_freedom,
          inference_number(test.statistic),
          logit_number(test.p_value)
        )
        .unwrap();
      } else {
        report.push_str("Exactly identified. Hansen J unavailable.\n");
      }
      report.push_str("Inference assumes valid maintained moments and strong identification.\n");
      report
    }
    ExecutionResult::ClusterGmm(fit) => {
      let r = &fit.result;
      let mut table = String::from(
        "Variable\tCoefficient\tFixed-weight SE\tz\tP(two-sided)\t95% CI lower\t95% CI upper\tAuthor-updated SE\n",
      );
      for (i, (name, value)) in r.parameter_names.iter().zip(&r.coefficients).enumerate() {
        let se = r.fixed_covariance[i][i].sqrt();
        let z = value / se;
        writeln!(
          table,
          "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
          name.escape_debug(),
          value,
          se,
          z,
          2.0 * tabdat_stats::normal_cdf(-z.abs()),
          value - 1.959963984540054 * se,
          value + 1.959963984540054 * se,
          r.updated_covariance[i][i].sqrt()
        )
        .unwrap();
      }
      format!(
        "Clustered two-step linear IV GMM (no intercept)\nOutcome: {}; N = {}; clusters({}) = {}; instruments = {}\nFixed-weight full cluster sandwich; correction 1; asymptotic normal 95%, not Student t.\n{}Fixed-weight Hansen objective J = {}; p = {}; author-updated J = {}; p = {}; df = {} (chi-square asymptotic).\nAuthor-updated SE uses inverse information formed from second-step residuals, not the fixed-weight sandwich. NA = exactly identified.\nAssumes independent clusters and valid moments; relevance tests do not resolve weak identification.\n",
        fit.outcome.escape_debug(),
        fit.sample.retained_count(),
        fit
          .cluster_variable
          .as_deref()
          .unwrap_or_default()
          .escape_debug(),
        r.cluster_count,
        fit.instruments.len(),
        table,
        optional_number(r.fixed_j),
        optional_number(r.fixed_j_p_value),
        optional_number(r.updated_j),
        optional_number(r.updated_j_p_value),
        fit
          .instruments
          .len()
          .saturating_sub(r.parameter_names.len())
      )
    }
    ExecutionResult::CompetingIncidence(report) => {
      let mut output = format!(
        "Aalen–Johansen cumulative incidence\nTime: {}. Cause: {}.\n{} of {} source rows. Pointwise infinitesimal-jackknife standard errors.\n",
        report.time_variable.escape_debug(),
        report.cause_variable.escape_debug(),
        report.retained_rows,
        report.candidate_rows
      );
      output.push_str("Time\tAt risk\tCensored\tSurvival\tSE");
      for cause in &report.fit.causes {
        write!(
          output,
          "\tCause {cause} events\tCause {cause} incidence\tSE"
        )
        .unwrap();
      }
      output.push('\n');
      for step in &report.fit.steps {
        write!(
          output,
          "{}\t{}\t{}\t{}\t{}",
          step.time, step.at_risk, step.censored, step.survival, step.survival_standard_error
        )
        .unwrap();
        for cause in &step.incidence {
          write!(
            output,
            "\t{}\t{}\t{}",
            cause.events, cause.probability, cause.standard_error
          )
          .unwrap();
        }
        output.push('\n');
      }
      output
    }
    ExecutionResult::Cox(r) => {
      let exact = r.ties == tabdat_stats::CoxTies::Exactp;
      let scale = if exact { RatioScale::ConditionalOdds } else { RatioScale::Hazard };
      let table = ph_table(&r.coefficients, r.hazard_ratios.as_deref(), scale);
      let mut baseline = String::new();
      let mut append = |level: Option<&tabdat_stats::CoxStratum>| {
        let (center, steps, kp) = if let Some(level) = level {
          writeln!(
            baseline,
            "Stratum {:?}   Rows {}   Failures {}",
            level.key, level.observation_count, level.failure_count
          )
          .unwrap();
          baseline.push_str("Baseline reference within this stratum including dummy means\n");
          (
            &level.baseline_reference_values,
            &level.baseline,
            &level.kp_baseline,
          )
        } else {
          baseline.push_str(
            "Baseline reference (all retained covariate means, including dummy means):\n",
          );
          (&r.baseline_reference_values, &r.baseline, &r.kp_baseline)
        };
        for (name, value) in r.predictor_names.iter().zip(center) {
          writeln!(baseline, "{}\t{}", name.escape_debug(), value).unwrap();
        }
        baseline.push_str("Failure time\tAt risk\tFailures\tlog increment\tIncrement\tlog cumulative H\tCumulative H\tNet survival\n");
        for b in steps {
          writeln!(
            baseline,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.time,
            b.risk_count,
            b.event_count,
            b.log_increment,
            optional_number(b.increment),
            b.log_cumulative_hazard,
            optional_number(b.cumulative_hazard),
            b.survival
          )
          .unwrap();
        }
        if let Some(steps) = kp {
          let scope = if level.is_some() {
            "within stratum"
          } else {
            "(all retained covariate means)"
          };
          writeln!(baseline,"Kalbfleisch–Prentice product-limit baseline {scope}:\nFailure time\tlog(-log survival)\tNet survival").unwrap();
          for step in steps {
            writeln!(
              baseline,
              "{}\t{}\t{}",
              step.time,
              optional_number(step.log_negative_log_survival),
              step.survival
            )
            .unwrap();
          }
        }
      };
      let strata = if let Some(s) = &r.strata {
        for level in &s.levels {
          append(Some(level));
        }
        format!(
          "Stratified by {}   {} strata   Separate baselines and common slopes\n{} compare profiles within a stratum.\n",
          s.variable.escape_debug(),
          s.levels.len(),
          if exact { "Conditional odds ratios" } else { "Hazard ratios" }
        )
      } else {
        append(None);
        String::new()
      };
      let design = r.entry_variable.as_ref().map_or_else(
        || "entry-zero, single spell".to_string(),
        |a| {
          format!(
            "risk intervals ({}, {}]",
            a.escape_debug(),
            r.time_variable.escape_debug()
          )
        },
      );
      let method = if let (Some(name), Some(count)) = (&r.cluster_variable, r.cluster_count) {
        format!(
          "full efficient martingale-score sandwich grouped by {}   {} clusters   G/(G-1)",
          name.escape_debug(),
          count
        )
      } else if r.robust && r.entry_variable.is_some() {
        "full efficient martingale-score sandwich N/(N-1), independent rows".into()
      } else if r.robust {
        "full efficient martingale-score sandwich N/(N-1), independent spells".into()
      } else {
        "inverse partial-likelihood observed information".into()
      };
      let ties = crate::parametric::cox_ties(r.ties);
      let jumps = if exact { "Breslow" } else { ties };
      let explanation = if exact {
        "Exactp conditions on the number of failures in each risk set. Exponentiated slopes compare conditional failure odds. Predictions and martingale residuals use Breslow exposure at the exactp coefficients.\n"
      } else {
        ""
      };
      let convention = if r.ties == tabdat_stats::CoxTies::Efron {
        if r.entry_variable.is_some() {
          "cumhaz and survival use full Efron steps in (entry, exit]. At a tied failure, martingale uses fractional exposure for the last step."
        } else {
          "cumhaz and survival use full Efron steps through exit. At a tied failure, martingale uses fractional exposure for the last step."
        }
      } else if r.entry_variable.is_some() {
        "xb uses current X. cumhaz and survival use increments in (entry, exit] at fixed X. martingale is the current event minus the interval hazard integral."
      } else {
        "xb uses current X; cumhaz/survival use current X/time with right-continuous baseline steps, H0/S1 before first failure and last-step hold after final failure, not validated tail extrapolation."
      };
      format!(
        "Cox proportional hazards ({ties} ties; {design}; no intercept)\nTime: {}; event: {}; N = {}; failures = {}; non-events = {}\nCandidate rows = {}; excluded joint missing/nonfinite = {}; Newton iterations = {}\nPartial log likelihood = {}; same-sample zero-beta null = {}\nSlope LR chi2({}) = {}; p-value = {}{}\nSlope Wald chi2({}) = {}; p-value = {}; availability = {}\nCovariance: {}; multiplier = {}; asymptotic normal95, not Student t.\n{explanation}{strata}{}{}{} NA = unavailable or unrepresentable natural scale; finite log baseline is retained.\n{convention}\nhazjump returns the {jumps} increment at an exact failure time and zero elsewhere. {jumps} jumps do not identify instantaneous hazard. Net cause-specific survival is NOT all-cause survival or competing-risk incidence; associations are NOT causal effects. PH adequacy is not tested.\n",
        r.time_variable.escape_debug(),
        r.failure_variable.escape_debug(),
        r.observation_count,
        r.failure_count,
        r.censored_count,
        r.sample
          .as_ref()
          .map_or(r.observation_count, |s| s.total_observations),
        r.sample.as_ref().map_or(0, |s| s.dropped_observations),
        r.iterations,
        r.log_likelihood,
        r.null_log_likelihood,
        r.likelihood_ratio_df,
        r.likelihood_ratio,
        optional_number(r.likelihood_ratio_p_value),
        if r.robust {
          " (robust LR reference withheld)"
        } else {
          ""
        },
        r.omnibus_wald.degrees_of_freedom,
        optional_number(r.omnibus_wald.statistic),
        optional_number(r.omnibus_wald.p_value),
        r.omnibus_wald
          .unavailable_reason
          .as_deref()
          .unwrap_or("available"),
        method,
        r.covariance_correction,
        table,
        baseline,
        if r.robust || !r.predictor_names.is_empty() {
          "Baseline uncertainty unavailable."
        } else if r.has_product_limit() {
          "Pointwise baseline inference via predict se or interval (Aalen log H and Greenwood log-log survival)."
        } else {
          "Pointwise baseline inference via predict se or interval (Aalen log H)."
        }
      )
    }
    ExecutionResult::Exponential(r) => crate::parametric::exponential(r),
    ExecutionResult::Gompertz(r) => {
      let coefficients = ph_table(&r.coefficients, r.hazard_ratios.as_deref(), RatioScale::Hazard);
      format!(
        "Gompertz proportional-hazards maximum likelihood (entry-zero, single spell)\nTime: {}; event: {}; N = {}; failures = {}; non-events = {}\nCandidate rows = {}; excluded joint missing/nonfinite = {}; Newton iterations = {}\nDensity log likelihood = {}; Stata-normalized log likelihood = {}\nSame-sample refitted null density log likelihood = {}; normalized = {}\nSlope LR chi2({}) = {}; p-value = {}{}\nSlope Wald chi2({}) = {}; p-value = {}; availability = {}\nFull joint PH beta/natural-gamma covariance: {}; multiplier = {}; asymptotic normal95, not Student t.\n{}Gamma = {}; SE = {}; z(gamma=0) = {}; p-value = {}; natural normal95 interval = [{}, {}]\nGamma=0 tests exponential within this family, not overall model adequacy. Negative gamma implies positive survival mass at infinity, not identified causal cure.\nNA = unavailable or unrepresentable; zero SE does not imply exact inference.\nxb is X beta (not X beta+gamma*time); hazard/cumhaz/survival use current time and X, including time0 h=exp(xb), H0/S1. Net survival is NOT all-cause joblessness survival or competing-risk incidence; associations are NOT causal effects.\n",
        r.time_variable.escape_debug(),
        r.failure_variable.escape_debug(),
        r.observation_count,
        r.failure_count,
        r.censored_count,
        r.sample
          .as_ref()
          .map_or(r.observation_count, |s| s.total_observations),
        r.sample.as_ref().map_or(0, |s| s.dropped_observations),
        r.iterations,
        inference_number(r.log_likelihood),
        inference_number(r.normalized_log_likelihood),
        inference_number(r.null_log_likelihood),
        inference_number(r.null_normalized_log_likelihood),
        r.likelihood_ratio_df,
        inference_number(r.likelihood_ratio),
        optional_number(r.likelihood_ratio_p_value),
        if r.robust {
          " (robust LR reference withheld)"
        } else {
          ""
        },
        r.omnibus_wald.degrees_of_freedom,
        optional_number(r.omnibus_wald.statistic),
        optional_number(r.omnibus_wald.p_value),
        r.omnibus_wald
          .unavailable_reason
          .as_deref()
          .unwrap_or("available"),
        if r.robust {
          "independent-spell full score sandwich N/(N-1), not OLS HC1"
        } else {
          "inverse observed information, no N-K scaling"
        },
        r.covariance_correction,
        coefficients,
        inference_number(r.shape.value),
        inference_number(r.shape.standard_error),
        optional_number(r.shape.statistic),
        optional_number(r.shape.p_value),
        optional_number(r.shape.confidence_lower),
        optional_number(r.shape.confidence_upper)
      )
    }
    ExecutionResult::Weibull(r) => {
      let frailty_info = r.frailty_report();
      let coefficients = ph_table(
        &r.coefficients,
        r.hazard_ratios.as_deref(),
        RatioScale::hazard(frailty_info.is_some()),
      );
      let has_frailty = frailty_info.is_some();
      let frailty_note = match frailty_info {
        Some((tabdat_stats::FrailtyDistribution::InverseGaussian, _)) => {
          "Unshared mean-one inverse-Gaussian frailty. Hazard, cumulative hazard and survival predictions are marginal.\n"
        }
        Some((tabdat_stats::FrailtyDistribution::Gamma, _)) => {
          "Unshared mean-one gamma frailty. Hazard, cumulative hazard and survival predictions are marginal.\n"
        }
        None => "",
      };
      let shape_note = if has_frailty {
        "Shape = 1 defines a constant conditional baseline hazard. The marginal hazard varies with time.\n"
      } else {
        "No shape=0 Wald test; shape=1 tests constant hazard within this family, not overall model adequacy.\n"
      };
      let covariance_parameters = if has_frailty {
        "PH beta/lnshape/lnfrailty"
      } else {
        "PH beta/lnshape"
      };
      let lr_note = if r.robust {
        " (robust LR reference withheld)"
      } else if frailty_info.is_some_and(|(_, frailty)| frailty.null_variance == 0.0) {
        " (null frailty variance is on its boundary)"
      } else {
        ""
      };
      let frailty_summary = frailty_info
        .map(|(_, frailty)| {
          format!(
            "Frailty variance = {}; delta SE = {}; log variance = {}; SE(log variance) = {}; positive log-Wald95 interval = [{}, {}]; null variance = {}\n",
            inference_number(frailty.variance),
            inference_number(frailty.standard_error),
            inference_number(frailty.log_variance),
            inference_number(frailty.log_standard_error),
            optional_number(frailty.confidence_lower),
            optional_number(frailty.confidence_upper),
            inference_number(frailty.null_variance)
          )
        })
        .unwrap_or_default();
      format!(
        "Weibull proportional-hazards maximum likelihood (entry-zero, single spell)\nTime: {}; event: {}; N = {}; failures = {}; non-events = {}\nCandidate rows = {}; excluded joint missing/nonfinite = {}; Newton iterations = {}\nDensity log likelihood = {}; Stata-normalized log likelihood = {}\nSame-sample refitted null density log likelihood = {}; normalized = {}\nSlope LR chi2({}) = {}; p-value = {}{}\nSlope Wald chi2({}) = {}; p-value = {}; availability = {}\nFull joint {} covariance: {}; multiplier = {}; asymptotic normal95, not Student t.\n{}{}{}Shape = {}; delta SE = {}; lnshape = {}; SE(lnshape) = {}; z(shape=1) = {}; p-value = {}; positive log-Wald95 interval = [{}, {}]\n{}NA = unavailable or unrepresentable; zero SE does not imply exact inference.\nxb is the PH index; hazard/cumhaz/survival use current time and X. Net survival is NOT all-cause joblessness survival or competing-risk incidence; associations are NOT causal effects.\n",
        r.time_variable.escape_debug(),
        r.failure_variable.escape_debug(),
        r.observation_count,
        r.failure_count,
        r.censored_count,
        r.sample
          .as_ref()
          .map_or(r.observation_count, |s| s.total_observations),
        r.sample.as_ref().map_or(0, |s| s.dropped_observations),
        r.iterations,
        inference_number(r.log_likelihood),
        inference_number(r.normalized_log_likelihood),
        inference_number(r.null_log_likelihood),
        inference_number(r.null_normalized_log_likelihood),
        r.likelihood_ratio_df,
        inference_number(r.likelihood_ratio),
        optional_number(r.likelihood_ratio_p_value),
        lr_note,
        r.omnibus_wald.degrees_of_freedom,
        optional_number(r.omnibus_wald.statistic),
        optional_number(r.omnibus_wald.p_value),
        r.omnibus_wald
          .unavailable_reason
          .as_deref()
          .unwrap_or("available"),
        covariance_parameters,
        if r.robust {
          "independent-spell score sandwich N/(N-1), not OLS HC1"
        } else {
          "inverse observed information, no N-K scaling"
        },
        r.covariance_correction,
        coefficients,
        frailty_note,
        frailty_summary,
        inference_number(r.shape.value),
        inference_number(r.shape.standard_error),
        inference_number(r.shape.log_value),
        inference_number(r.shape.log_standard_error),
        optional_number(r.shape.log_statistic),
        optional_number(r.shape.log_p_value),
        optional_number(r.shape.confidence_lower),
        optional_number(r.shape.confidence_upper),
        shape_note
      )
    }
    ExecutionResult::Tobit(result) => {
      let (header, limits, counts) = if let Some(upper) = result.upper_limit {
        (
          "Two-limit Gaussian Tobit maximum likelihood (IID homoskedastic model)",
          format!(
            "lower limit = {}; upper limit = {}",
            inference_number(result.lower_limit),
            inference_number(upper)
          ),
          format!(
            "left-censored = {}; uncensored = {}; right-censored = {}",
            result.left_censored_count, result.uncensored_count, result.right_censored_count
          ),
        )
      } else {
        (
          "Lower-censored Gaussian Tobit maximum likelihood (IID homoskedastic model)",
          format!("lower limit = {}", inference_number(result.lower_limit)),
          format!(
            "left-censored = {}; uncensored = {}",
            result.left_censored_count, result.uncensored_count
          ),
        )
      };
      format!(
        "{header}\nOutcome: {}; {limits}; N = {}; {counts}\nCandidate rows = {}; excluded missing/nonfinite = {}; Newton iterations = {}\nLog likelihood = {}; refitted same-sample null log likelihood = {}\nLR chi2({}) = {}; p-value = {}\nFull joint beta/lnsigma inverse observed information; correction1; asymptotic normal95, not Student t.\n{}Sigma = {}; delta SE = {}; log-Wald95 interval = [{}, {}]\nNo sigma=0 Wald test. Coefficients describe the latent mean, not observed-mean effects.\nUse predict ..., pr for P(Y*>lower|X), predict ..., mean for E[max(lower,Y*)|X], estat margins for continuous observed-mean effects.\n",
        result.outcome.escape_debug(),
        result.observation_count,
        result
          .sample
          .as_ref()
          .map_or(result.observation_count, |s| s.total_observations),
        result.sample.as_ref().map_or(0, |s| s.dropped_observations),
        result.iterations,
        inference_number(result.log_likelihood),
        inference_number(result.null_log_likelihood),
        result.likelihood_ratio_df,
        inference_number(result.likelihood_ratio),
        result
          .likelihood_ratio_p_value
          .map(logit_number)
          .unwrap_or_else(|| "NA".into()),
        tobit_estimates(&result.coefficients),
        inference_number(result.scale.value),
        inference_number(result.scale.standard_error),
        inference_number(result.scale.confidence_lower),
        inference_number(result.scale.confidence_upper),
      )
    }
    ExecutionResult::TobitMarginalEffects(result) => format!(
      "Tobit continuous observed-censored-mean average partial effects; retained estimation N = {}; lower limit = {}\nDerivatives of E[max(lower,Y*)|X], not latent slopes, truncated means, discrete changes or causal effects.\nConditional-on-X full joint beta/lnsigma delta covariance; correction1, asymptotic normal95.\n{}{}",
      result.observation_count,
      inference_number(result.lower_limit),
      tobit_estimates(&result.effects),
      if result.effects.is_empty() {
        "No predictor effects in an intercept-only model.\n"
      } else {
        ""
      },
    ),
    ExecutionResult::CountProbabilities(result) => {
      let law = match result.distribution {
        tabdat_domain::CountProbabilityLaw::Poisson => "Poisson".to_owned(),
        tabdat_domain::CountProbabilityLaw::Nb2 { alpha } => format!("NB2 (alpha = {alpha})"),
      };
      let mut text = format!(
        "Observed/fitted count frequencies: {law}\nOutcome: {}; retained estimation N = {}\nCount\tObserved N\tObserved fraction\tFitted fraction\tExpected N\n",
        result.outcome.escape_debug(),
        result.table.observation_count
      );
      for bin in &result.table.bins {
        let label = if bin.upper_bound.is_some() {
          bin.lower_bound.to_string()
        } else {
          format!(">={}", bin.lower_bound)
        };
        writeln!(
          text,
          "{label}\t{}\t{}\t{}\t{}",
          bin.observed_count, bin.observed_fraction, bin.fitted_fraction, bin.expected_count
        )
        .unwrap();
      }
      text.push_str("Fitted fractions average individual conditional probabilities over the ORIGINAL retained sample, not the probability at an average mean.\nDescriptive distributional assumption: Poisson/NB2 probabilities are NOT guaranteed by robust/cluster QMLE covariance. No uncertainty or formal goodness-of-fit test is computed.\n");
      text
    }
    ExecutionResult::CountGoodnessOfFit(result) => {
      let method = if result.test.cluster.is_some() {
        "Cluster-adjusted score-influence CGF"
      } else {
        "Andrews score-adjusted CGF"
      };
      let mut text = format!(
        "NB2 grouped count goodness-of-fit test\nOutcome: {}; retained estimation N = {}\n{method} = {}; chi-square({}) p = {}\nCount\tObserved N\tObserved fraction\tFitted fraction\tExpected N\n",
        result.outcome.escape_debug(),
        result.test.observation_count,
        result.test.statistic,
        result.test.degrees_of_freedom,
        result.test.p_value,
      );
      for bin in &result.test.table.bins {
        let label = if bin.upper_bound.is_some() {
          bin.lower_bound.to_string()
        } else {
          format!(">={}", bin.lower_bound)
        };
        writeln!(
          text,
          "{label}\t{}\t{}\t{}\t{}",
          bin.observed_count, bin.observed_fraction, bin.fitted_fraction, bin.expected_count
        )
        .unwrap();
      }
      if let Some(cluster) = &result.test.cluster {
        writeln!(
          text,
          "Method: Sum the score-adjusted first-cell influence contributions within independent clusters, then estimate their covariance with G/(G-1)/N. Cluster variable {}; G = {}; covariance multiplier = {}. The asymptotic chi-square reference requires a correctly specified conditional NB2 marginal distribution and many independent clusters; there is no few-cluster guarantee.",
          cluster.variable.escape_debug(),
          cluster.group_count,
          cluster.covariance_correction
        )
        .unwrap();
      } else {
        text.push_str("Method: N times the uncentered R-squared from a no-intercept regression of one on the retained cell residuals and all NB2 likelihood scores, including lnalpha. The reference assumes independent observations and a correctly specified conditional NB2 distribution; no cluster-robust reference is installed.\n");
      }
      if result.test.cluster.is_none() && result.test.tail_from == 10 {
        text.push_str("Source note: the 2006 author program reports df=9 for these 11 cells; this result uses df=10 from the book's J-1 rule.\n");
      }
      text
    }
    ExecutionResult::BinaryGoodnessOfFit(result) => {
      let model = match result.model {
        tabdat_stats::BinaryModel::Logit => "Logit",
        tabdat_stats::BinaryModel::Probit => "Probit",
      };
      let observation_count = result
        .test
        .groups
        .iter()
        .map(|group| group.observation_count)
        .sum::<usize>();
      let mut text = format!(
        "{model} Hosmer-Lemeshow grouped goodness-of-fit test\nOutcome: {}; retained estimation N = {observation_count}\nRequested groups = {}; actual groups = {}\nHosmer-Lemeshow chi-square({}) = {}; upper-tail p-value = {}\nGroup\tProbability upper bound\tObserved events\tExpected events\tObserved nonevents\tExpected nonevents\tN\n",
        result.outcome.escape_debug(),
        result.test.requested_group_count,
        result.test.group_count,
        result.test.degrees_of_freedom,
        result.test.statistic,
        result.test.p_value,
      );
      for group in &result.test.groups {
        writeln!(
          text,
          "{}\t{}\t{}\t{}\t{}\t{}\t{}",
          group.group,
          group.probability_upper_bound,
          group.observed_events,
          group.expected_events,
          group.observed_nonevents,
          group.expected_nonevents,
          group.observation_count,
        )
        .unwrap();
      }
      text.push_str(
        "This calibration test uses the retained model-based independent-Bernoulli fit. Ties stay together; results can change with the requested group count, and sparse expected cells can make the chi-square approximation unreliable.\n",
      );
      text
    }
    ExecutionResult::BinaryClassification(result) => {
      let model = match result.model {
        tabdat_stats::BinaryModel::Logit => "Logit",
        tabdat_stats::BinaryModel::Probit => "Probit",
      };
      let metrics = &result.metrics;
      let mut text = format!(
        "{model} retained-sample classification\nOutcome: {}; N = {}; cutoff = {}\nPredicted\\Actual\tPositive (y=1)\tNegative (y=0)\tTotal\nPositive (p >= cutoff)\t{}\t{}\t{}\nNegative (p < cutoff)\t{}\t{}\t{}\nTotal\t{}\t{}\t{}\nMeasure\tPercent\n",
        result.outcome.escape_debug(),
        metrics.observation_count,
        metrics.cutoff,
        metrics.true_positive,
        metrics.false_positive,
        metrics.predicted_positive_count,
        metrics.false_negative,
        metrics.true_negative,
        metrics.predicted_negative_count,
        metrics.actual_positive_count,
        metrics.actual_negative_count,
        metrics.observation_count,
      );
      for (name, value) in [
        ("Sensitivity (TP / actual positive)", metrics.sensitivity),
        ("Specificity (TN / actual negative)", metrics.specificity),
        (
          "Positive predictive value (TP / predicted positive)",
          metrics.positive_predictive_value,
        ),
        (
          "Negative predictive value (TN / predicted negative)",
          metrics.negative_predictive_value,
        ),
        (
          "False positive rate (FP / actual negative)",
          metrics.false_positive_rate_given_negative,
        ),
        (
          "False negative rate (FN / actual positive)",
          metrics.false_negative_rate_given_positive,
        ),
        (
          "False positive rate (FP / predicted positive)",
          metrics.false_positive_rate_given_positive,
        ),
        (
          "False negative rate (FN / predicted negative)",
          metrics.false_negative_rate_given_negative,
        ),
        ("Correctly classified", metrics.correctly_classified),
      ] {
        writeln!(text, "{name}\t{}", optional_inference(value)).unwrap();
      }
      text.push_str("Percentages use 0–100 units; NA means the denominator is zero. Classification uses the retained fit's probabilities and outcome; no uncertainty or hypothesis test is computed.\n");
      text
    }
    ExecutionResult::BayesMcmc(r) => bayes_mcmc_report(r),
    ExecutionResult::BayesLincom(r) => {
      let e = &r.estimate;
      let mcse = e.mcse.map_or_else(|| "NA".to_string(), |v| v.to_string());
      format!(
        "Posterior contrast {}\nMean\tSD\tMCSE\tLower 95%\tUpper 95%\tPr(contrast > 0)\n{}\t{}\t{}\t{}\t{}\t{}\n",
        e.name.escape_debug(),
        e.mean,
        e.sd,
        mcse,
        e.ci_lower,
        e.ci_upper,
        r.probability_positive
      )
    }
    ExecutionResult::PosteriorDrawsSaved {
      path,
      complete_observations,
      chains,
      draws,
    } => format!(
      "Saved posterior predictive draws to {} (complete rows = {}, chains = {}, draws per chain = {})\n",
      path.display().to_string().escape_debug(),
      complete_observations,
      chains,
      draws
    ),
    ExecutionResult::BayesLinear(result) => bayesian_ridge_report(result),
    ExecutionResult::RegularizedCv {
      result,
      report_path,
    } => {
      let best = &result.grid[result.selected_index];
      let mix = best
        .l1_ratio
        .map(|r| format!(", l1_ratio = {r}"))
        .unwrap_or_default();
      format!(
        "{}  {} folds, seed {}, {} candidates\nSelected alpha = {}{mix}\nMean validation MSE = {:.8e}\nTuning report  {}\n\nFull-sample refit\n{}",
        result.estimator.name(),
        result.cv,
        result.seed,
        result.grid.len(),
        best.alpha,
        best.mean_mse,
        report_path.display(),
        regularized_report(&result.fit)
      )
    }
    ExecutionResult::Regularized(result) => regularized_report(result),
    ExecutionResult::Dml(result) => dml_report(result),
    ExecutionResult::DrDid(result) => drdid_report(result),
    ExecutionResult::Did(result) => did_report(result),
    ExecutionResult::PanelLogit(result) => panel_logit_report(result),
    ExecutionResult::IvProbit(result) => iv_probit_report(result),
    ExecutionResult::Fractional(result) => fractional_report(result),
    ExecutionResult::EivLogit(result) => eiv_logit_report(result),
    ExecutionResult::ControlFunction(result) => control_function_report(result),
    ExecutionResult::ZeroInflated(result) | ExecutionResult::Hurdle(result) => {
      two_part_count_report(result)
    }
    ExecutionResult::Nbreg(result) => nb2_report(result),
    ExecutionResult::NbregMarginalEffects(result) => format!(
      "NB2 continuous average partial effects; retained estimation N = {}\nPredictor-column derivatives beta_j*mean(mu), not discrete changes or original-variable chain rules.\nDelta-method uncertainty conditional on observed X; {}, asymptotic normal 95% intervals. Uses beta block of FULL joint beta/lnalpha covariance.\n{}{}{}{}",
      result.observation_count,
      nb2_covariance_note(result.robust, result.cluster.as_ref()),
      count_cluster_note(result.cluster.as_ref()),
      result
        .offset_variable
        .as_ref()
        .map_or_else(String::new, |v| format!(
          "Fixed offset {} held at retained values in derivatives and uncertainty.\n",
          v.escape_debug()
        )),
      normal_estimates(&result.effects),
      if result.effects.is_empty() {
        "No predictor effects in an intercept-only model.\n"
      } else {
        ""
      }
    ),
    ExecutionResult::Poisson(result) => poisson_report(result),
    ExecutionResult::PoissonOverdispersionScoreTest(result) => format!(
      "Poisson one-sided {} overdispersion score test\nH0: {}; H1: {}\nRetained N = {}; score = {}; score variance = {}; Z = {}; one-sided p = {}\nCovariance: {}; correction = {}; {}; reference = asymptotic standard normal.\nCorrect Poisson conditional means are required. Robust score variance does not validate a complete {} law.{}",
      if result.method == "one_sided_nb1_variance_score" {
        "NB1"
      } else {
        "NB2"
      },
      result.null_hypothesis,
      result.alternative_hypothesis,
      result.observation_count,
      inference_number(result.score),
      inference_number(result.score_variance),
      inference_number(result.statistic),
      inference_number(result.p_value),
      result.covariance,
      result.covariance_correction,
      if let Some(cluster) = &result.cluster {
        format!(
          "independent clusters, G = {}; many-group approximation only, no few-cluster guarantee",
          cluster.group_count
        )
      } else if result.covariance.starts_with("robust_row_") {
        "independent rows".to_owned()
      } else {
        "model-based Poisson information".to_owned()
      },
      if result.method == "one_sided_nb1_variance_score" {
        "NB1"
      } else {
        "NB2"
      },
      result
        .offset_variable
        .as_ref()
        .map_or_else(String::new, |variable| {
          format!(
            "\nFixed offset {} is included in retained fitted means.",
            variable.escape_debug()
          )
        }),
    ),
    ExecutionResult::PoissonMarginalEffects(result) => format!(
      "Poisson continuous average partial effects; retained estimation N = {}\nPredictor-column derivatives beta_j*mean(mu), not discrete changes or original-variable chain rules.\nDelta-method uncertainty conditional on observed estimation X; {}, asymptotic normal 95% intervals.\n{}{}{}{}",
      result.observation_count,
      poisson_covariance_note(result.robust, result.cluster.as_ref()),
      count_cluster_note(result.cluster.as_ref()),
      result
        .offset_variable
        .as_ref()
        .map_or_else(String::new, |v| format!(
          "Fixed offset {} held at retained values in derivatives and uncertainty.\n",
          v.escape_debug()
        )),
      normal_estimates(&result.effects),
      if result.effects.is_empty() {
        "No predictor effects in an intercept-only model.\n"
      } else {
        ""
      }
    ),
    ExecutionResult::Nl(result) => nls_report(result),
    ExecutionResult::Regression(result) => regression(result),
    ExecutionResult::BetweenEffects(result) => between_effects(result),
    ExecutionResult::FixedEffects(result) => fixed_effects(result),
    ExecutionResult::RandomEffects(result) => random_effects(result),
    ExecutionResult::HausmanTaylor(report) => {
      let fit = &report.fit;
      let mut output = format!(
        "Hausman–Taylor panel IV\nOutcome: {}. Panel keys: {} and {}.\nObservations: {} of {} source rows. Units: {}. Periods per unit: {}. Instruments: {}.\nIdiosyncratic variance: {}. Unit variance: {}. Theta: {}.\nModel-based covariance. Coefficient tests use a standard normal reference.\n",
        report.outcome.escape_debug(),
        report.id_variable.escape_debug(),
        report.time_variable.escape_debug(),
        fit.fitted_level.len(),
        fit.sample.total_observations,
        fit.group_count,
        fit.group_size,
        fit.instrument_names.len(),
        fit.sigma_e_squared,
        fit.sigma_u_squared,
        fit.theta
      );
      output.push_str("Term\tEstimate\tStd. error\tz\tP(two-sided)\n");
      for term in &fit.coefficients {
        let field = |value: Option<f64>| value.map_or_else(|| ".".into(), |v| v.to_string());
        writeln!(
          output,
          "{}\t{}\t{}\t{}\t{}",
          term.name.escape_debug(),
          term.value,
          field(term.standard_error),
          field(term.statistic),
          field(term.p_value)
        )
        .unwrap();
      }
      if let Some(test) = &fit.overidentification {
        writeln!(
          output,
          "Sargan chi-squared({}) = {}, p = {}.",
          test.degrees_of_freedom, test.statistic, test.p_value
        )
        .unwrap();
      }
      output
    }
    ExecutionResult::Ttest(result) => ttest(result),
    ExecutionResult::Prediction(result) => dataset_outcome("Predicted", &result.dataset),
    ExecutionResult::HazardContrast(result) => crate::parametric::contrast(result),
    ExecutionResult::Lincom(result) if result.design_df.is_some() => {
      let number = |x: f64| {
        if x.is_finite() {
          survey_number(x)
        } else {
          "NA".to_string()
        }
      };
      format!(
        "Survey linear combination {}\nt reference with design df = {}\nEstimate {}   SE {}   t {}   P>|t| {}\n{}% confidence interval [{}, {}]\n",
        result.label.escape_debug(),
        result.design_df.unwrap(),
        number(result.estimate),
        number(result.standard_error),
        number(result.statistic),
        number(result.p_value),
        result.ci_level,
        number(result.ci_lower),
        number(result.ci_upper)
      )
    }
    ExecutionResult::Lincom(result) => {
      let (reference, statistic_label) = if result.df_residual.is_some() {
        ("t", "t")
      } else {
        ("asymptotic standard-normal", "z")
      };
      format!(
        "Linear combination: {}\n{reference} reference; residual df = {}\nEstimate\tStd. error\t{statistic_label}\tP(two-sided)\tCI lower ({}%)\tCI upper ({}%)\n{}\t{}\t{}\t{}\t{}\t{}\nNA = unavailable or undefined.\n",
        result.label.escape_debug(),
        result
          .df_residual
          .map(|df| df.to_string())
          .unwrap_or_else(|| "NA".to_owned()),
        result.ci_level,
        result.ci_level,
        inference_number(result.estimate),
        inference_number(result.standard_error),
        inference_number(result.statistic),
        inference_number(result.p_value),
        inference_number(result.ci_lower),
        inference_number(result.ci_upper)
      )
    }
    ExecutionResult::Test(result) => {
      let mut output = String::from("Linear restrictions:\n");
      for constraint in &result.constraints {
        writeln!(output, "  {}", constraint.escape_debug()).unwrap();
      }
      let distribution = if result.is_chi2 {
        format!("chi-square({})", result.df)
      } else {
        format!(
          "F({}, {})",
          result.df,
          result
            .df_residual
            .map(|df| df.to_string())
            .unwrap_or_else(|| "NA".to_owned())
        )
      };
      if let Some(df) = result.design_df {
        writeln!(output, "Adjusted Wald test with design df = {df}").unwrap();
        writeln!(
          output,
          "{distribution} = {}   P(upper-tail) = {}",
          survey_number(result.statistic),
          survey_number(result.p_value)
        )
        .unwrap();
        return output;
      }
      writeln!(
        output,
        "{distribution} = {}; P(upper-tail) = {}",
        inference_number(result.statistic),
        inference_number(result.p_value)
      )
      .unwrap();
      output.push_str("NA = unavailable or undefined.\n");
      output
    }
    ExecutionResult::Run(run) => format!(
      "Executed {} commands from {}\n",
      run.executed_commands,
      run.path.to_string_lossy().escape_debug()
    ),
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use tabdat_domain::{SummarizeResult, SummaryRow};

  #[test]
  fn projected_ar_terminal_marks_the_conservative_all_real_fallback() {
    let output = render_execution_result(&ExecutionResult::ProjectedAndersonRubinConfidenceSet(
      tabdat_stats::ProjectedArConfidenceSet {
        coefficient: "grade76".into(),
        nuisance_endogenous: vec!["exp76".into(), "expsq76".into()],
        excluded_instruments: vec!["col4".into()],
        confidence_level: 95.0,
        observation_count: 3_010,
        numerator_df: 1,
        denominator_df: 3_004,
        critical_f: 3.84,
        shape: tabdat_stats::ArConfidenceSetShape::AllReal,
        intervals: vec![tabdat_stats::ArConfidenceInterval {
          lower: None,
          upper: None,
        }],
        all_real_conservative_fallback: true,
      },
    ));
    assert!(output.contains("Projected Anderson-Rubin confidence set"));
    assert!(output.contains("(-inf, +inf)"));
    assert!(output.contains("conservative all-real set"));
  }

  #[test]
  fn robust_projected_ar_terminal_reports_covariance_and_closed_envelope() {
    let output =
      render_execution_result(&ExecutionResult::RobustProjectedAndersonRubinConfidenceSet(
        tabdat_stats::RobustProjectedArConfidenceSet {
          coefficient: "x1".into(),
          nuisance_endogenous: vec!["x2".into()],
          excluded_instruments: vec!["z1".into(), "z2".into()],
          confidence_level: 95.0,
          observation_count: 48,
          auxiliary_parameter_count: 4,
          auxiliary_residual_df: 44,
          covariance_type: tabdat_domain::CovarianceType::Cluster("group".into()),
          covariance_correction: 1.16528925619835,
          cluster_group_count: Some(12),
          degrees_of_freedom: 2,
          critical_chi_square: 5.99146454710798,
          shape: tabdat_stats::ArConfidenceSetShape::Bounded,
          intervals: vec![tabdat_stats::ArConfidenceInterval {
            lower: Some(0.331931575649699),
            upper: Some(2.27083168350681),
          }],
          closure_conservative: true,
          all_real_conservative_fallback: false,
        },
      ));
    assert!(output.contains("Projected Anderson-Rubin confidence set (CR1 cluster(group)"));
    assert!(output.contains("critical chi-square(2)"));
    assert!(output.contains("Cluster groups = 12"));
    assert!(output.contains("closed conservative envelope"));
    assert!(!output.contains("Numerical or covariance ambiguity"));
  }

  #[test]
  fn unbalanced_gls_terminal_describes_theta_range_without_ml_profile_claims() {
    let sizes = [1, 2, 3, 4, 5, 3, 2, 4];
    let mut y = Vec::new();
    let mut x = Vec::new();
    let mut groups = Vec::new();
    for (unit, &size) in sizes.iter().enumerate() {
      let id = unit + 1;
      for time in 0..size {
        let predictor = 0.3 * id as f64 + 0.2 * time as f64 + 0.07 * ((id * time + 2) % 5) as f64;
        y.push(
          1.0
            + 0.7 * predictor
            + 0.3 * ((id * id + 1) % 5) as f64
            + 0.11 * ((id * time + 3) % 7) as f64,
        );
        x.push(predictor);
        groups.push(id.to_string());
      }
    }
    let n = y.len();
    let problem = tabdat_stats::EstimationProblem::new(
      "y",
      vec!["x".into()],
      y,
      x.into_iter().map(|value| vec![value]).collect(),
    )
    .unwrap()
    .with_sample(
      tabdat_stats::EstimationSample::new((0..n).collect(), n, 0, None, Some(groups)).unwrap(),
    );
    let result = tabdat_stats::fit_random_effects_unbalanced(&problem, "id").unwrap();
    let output = random_effects(&tabdat_domain::RandomEffectsState {
      time_variable: "time".into(),
      entity_data_type: "BIGINT".into(),
      result,
      unit_predictions: Vec::new(),
      hausman_problem: None,
    });
    assert!(output.contains("Unbalanced one-way random-effects GLS"));
    assert!(output.contains("theta@minimum T"));
    assert!(output.contains("unit-specific Swamy-Arora theta ranges"));
    assert!(!output.contains("eta uses minimum T"));
    assert!(!output.contains("Interior information parameters"));
  }

  #[test]
  fn key_guard_display_escapes_names_and_preserves_owned_counters() {
    let duplicates = ExecutionResult::Duplicates(tabdat_domain::DuplicatesResult {
      variables: vec!["key\n列".into()],
      total_rows: 5,
      unique_groups: 3,
      duplicate_groups: 1,
      duplicate_rows: 3,
      extra_rows: 2,
      max_copies: 3,
    });
    let text = render_execution_result(&duplicates);
    assert!(text.contains("Key variables: \"key\\n列\"\n"));
    assert!(text.contains("Distinct key groups: 3\nDuplicate groups: 1\nRows in duplicate groups: 3\nSurplus rows: 2\nMaximum copies: 3\n"));
    for missok in [false, true] {
      let result = ExecutionResult::Isid(tabdat_domain::IsidResult {
        variables: vec!["x\t".into()],
        total_rows: 0,
        unique_groups: 0,
        missing_key_rows: 0,
        missok,
      });
      let text = render_execution_result(&result);
      assert!(text.starts_with("isid passed\nKey variables: \"x\\t\"\nRows checked: 0\n"));
      assert!(text.contains(if missok {
        "Missing keys allowed: yes"
      } else {
        "Missing keys allowed: no"
      }));
    }
  }

  #[test]
  fn codebook_display_preserves_examples_and_escapes_controls() {
    let result = ExecutionResult::Codebook(tabdat_domain::CodebookResult {
      rows: vec![tabdat_domain::CodebookRow {
        variable: "x\tline\n\u{1b}[2J".to_owned(),
        data_type: "TYPE\nFAKE".to_owned(),
        nonmissing: 3,
        missing: 0,
        distinct: 2,
        examples: vec![
          CellValue::Text("a\t\n\u{1b}[2J".to_owned()),
          CellValue::Decimal {
            width: 38,
            scale: 2,
            value: -1,
          },
          CellValue::Bytes(vec![0, 255]),
        ],
      }],
    });
    let text = render_execution_result(&result);
    assert!(text.contains("x\\tline\\n\\u{1b}[2J\tTYPE\\nFAKE\t3\t0\t2\t["));
    assert!(text.contains("-0.01, 0x00ff]"));
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("not necessarily unique"));
    let empty =
      render_execution_result(&ExecutionResult::Codebook(tabdat_domain::CodebookResult {
        rows: vec![],
      }));
    assert!(empty.ends_with("Variable\tType\tNonmissing\tMissing\tDistinct\tExamples\n"));
  }

  #[test]
  fn missing_display_escapes_owned_names_and_types_without_fabricating_percent() {
    let result = ExecutionResult::Missing(tabdat_domain::MissingResult {
      rows: vec![tabdat_domain::MissingRow {
        variable: "x\tline\n\u{1b}[2J".to_owned(),
        data_type: "TYPE\nFAKE".to_owned(),
        total: 1,
        missing: 0,
        nonmissing: 1,
        missing_percent: f64::NAN,
      }],
    });
    let text = render_execution_result(&result);
    assert!(text.contains("x\\tline\\n\\u{1b}[2J\tTYPE\\nFAKE\t1\t0\t1\tNA\n"));
    assert!(!text.contains('\u{1b}'));
    assert!(text.starts_with("Missingness: SQL NULL only"));
  }

  #[test]
  fn ttest_display_escapes_labels_and_keeps_singleton_inference_undefined() {
    let sample = tabdat_domain::TtestGroupStats {
      name: "label\tline\n\u{1b}[2J".to_owned(),
      observations: 1,
      mean: 2.0,
      standard_error: f64::NAN,
      standard_deviation: f64::NAN,
      ci_lower: f64::NAN,
      ci_upper: f64::NAN,
    };
    let result = ExecutionResult::Ttest(Box::new(tabdat_domain::TtestResult {
      varname1: "x\nbad".to_owned(),
      varname2: None,
      by_variable: None,
      is_paired: false,
      is_welch: false,
      null_value: 2.0,
      group1_stats: sample.clone(),
      group2_stats: None,
      combined_stats: None,
      difference_stats: tabdat_domain::TtestGroupStats {
        name: "mean".to_owned(),
        ..sample
      },
      t_statistic: f64::NAN,
      degrees_of_freedom: 0.0,
      p_left: f64::NAN,
      p_two: f64::NAN,
      p_right: f64::NAN,
    }));
    let text = render_execution_result(&result);
    assert!(text.contains("Variable: x\\nbad\n"));
    assert!(text.contains("label\\tline\\n\\u{1b}[2J\t1\t2\tNA\tNA\tNA\tNA\n"));
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("t reference; df = 0; t = NA\n"));
    assert!(text.contains("P(left-tail) = NA; P(two-sided) = NA; P(right-tail) = NA\n"));
  }

  #[test]
  fn scalar_display_preserves_integer_decimal_and_missing_values() {
    assert_eq!(
      cell(&CellValue::SignedInteger(i128::MIN)),
      i128::MIN.to_string()
    );
    assert_eq!(
      cell(&CellValue::UnsignedInteger(u128::MAX)),
      u128::MAX.to_string()
    );
    for (scale, value, expected) in [
      (2, -1, "-0.01"),
      (2, 0, "0.00"),
      (0, 12, "12"),
      (2, 1234, "12.34"),
    ] {
      assert_eq!(
        cell(&CellValue::Decimal {
          width: 38,
          scale,
          value
        }),
        expected
      );
    }
    assert_eq!(cell(&CellValue::Null), "NA");
    assert_eq!(
      cell(&CellValue::Text("NA\t\n\u{1b}".to_owned())),
      "\"NA\\t\\n\\u{1b}\""
    );
    assert_eq!(cell(&CellValue::Bytes(vec![0, 255])), "0x00ff");
  }

  #[test]
  fn frequency_display_preserves_owned_order_labels_and_empty_tables() {
    let result = ExecutionResult::Tabulate(tabdat_domain::TabulateResult {
      headers: vec![
        "category".to_owned(),
        "Count".to_owned(),
        "Percent".to_owned(),
      ],
      rows: vec![
        vec![
          CellValue::Text("label\t10".to_owned()),
          CellValue::SignedInteger(2),
          CellValue::Float(50.0),
        ],
        vec![
          CellValue::SignedInteger(2),
          CellValue::SignedInteger(1),
          CellValue::Float(25.0),
        ],
        vec![
          CellValue::Null,
          CellValue::SignedInteger(1),
          CellValue::Float(25.0),
        ],
      ],
    });
    assert_eq!(
      render_execution_result(&result),
      "category\tCount\tPercent\n\"label\\t10\"\t2\t50\n2\t1\t25\nNA\t1\t25\n(3 rows shown)\n"
    );
    let empty = ExecutionResult::Tabulate(tabdat_domain::TabulateResult {
      headers: vec![
        "category".to_owned(),
        "Count".to_owned(),
        "Percent".to_owned(),
      ],
      rows: vec![],
    });
    assert_eq!(
      render_execution_result(&empty),
      "category\tCount\tPercent\n(0 rows shown)\n"
    );
  }

  #[test]
  fn post_estimation_names_the_reference_and_preserves_undefined_inference() {
    let result = ExecutionResult::Lincom(tabdat_domain::LincomResult {
      label: "constant".to_owned(),
      estimate: 5.0,
      standard_error: 0.0,
      statistic: f64::NAN,
      p_value: f64::NAN,
      ci_lower: 5.0,
      ci_upper: 5.0,
      ci_level: 95.0,
      design_df: None,
      df_residual: Some(4),
    });
    let text = render_execution_result(&result);
    assert!(text.contains("t reference; residual df = 4"));
    assert!(text.contains("CI lower (95%)\tCI upper (95%)\n5\t0\tNA\tNA\t5\t5\n"));
    assert!(!text.contains("NaN"));
    let normal = ExecutionResult::Lincom(tabdat_domain::LincomResult {
      label: "x".to_owned(),
      estimate: 0.5,
      standard_error: 0.25,
      statistic: 2.0,
      p_value: 0.0455002638963584,
      ci_lower: 0.01000900313339787,
      ci_upper: 0.9899909968666021,
      ci_level: 95.0,
      design_df: None,
      df_residual: None,
    });
    let normal_text = render_execution_result(&normal);
    assert!(normal_text.contains("asymptotic standard-normal reference; residual df = NA"));
    assert!(normal_text.contains("Estimate\tStd. error\tz\tP(two-sided)"));
    for (is_chi2, expected) in [(false, "F(2, 4)"), (true, "chi-square(2)")] {
      let test = ExecutionResult::Test(tabdat_domain::TestResult {
        constraints: vec!["x = 0".to_owned()],
        statistic: 3.0,
        p_value: 0.0,
        df: 2,
        design_df: None,
        df_residual: Some(4),
        is_chi2,
      });
      assert!(
        render_execution_result(&test).contains(&format!("{expected} = 3; P(upper-tail) = 0"))
      );
    }
  }

  #[test]
  fn summary_displays_absent_statistics_without_inventing_zeroes() {
    let result = ExecutionResult::Summarize(SummarizeResult {
      rows: vec![SummaryRow {
        variable: "empty".to_owned(),
        count: 0,
        mean: None,
        std_dev: None,
        minimum: None,
        maximum: None,
      }],
    });
    assert_eq!(
      render_execution_result(&result),
      "Variable\tN\tMean\tStd. dev.\tMin\tMax\nempty\t0\tNA\tNA\tNA\tNA\n"
    );
  }
}

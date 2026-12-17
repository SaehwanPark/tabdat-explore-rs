//! Duration regression reports keep the exact coefficients in structured
//! results, with compact numeric columns and nonzero tails in the terminal.
use crate::sts::show;
use std::fmt::Write;
use tabdat_stats::ExponentialResult;

pub(super) fn exponential(r: &ExponentialResult) -> String {
  let mut out =
    String::from("Exponential proportional hazards   Entry at zero, one spell per row\n");
  let event = if r.all_failures {
    String::from("all exits")
  } else {
    r.failure_variable.escape_debug().to_string()
  };
  writeln!(
    out,
    "Time {}   Event {}   Newton iterations = {}",
    r.time_variable.escape_debug(),
    event,
    r.iterations
  )
  .unwrap();
  writeln!(
    out,
    "N = {}   Failures = {}   Censored = {}   Excluded = {}",
    r.observation_count,
    r.failure_count,
    r.censored_count,
    r.sample.as_ref().map_or(0, |s| s.dropped_observations)
  )
  .unwrap();
  for (name, full, null) in [
    (
      "Density log likelihood",
      r.log_likelihood,
      r.null_log_likelihood,
    ),
    (
      "Stata-normalized log likelihood",
      r.normalized_log_likelihood,
      r.null_normalized_log_likelihood,
    ),
  ] {
    writeln!(
      out,
      "{name:<31} = {:>13}   Null = {:>13}",
      show(Some(full)),
      show(Some(null))
    )
    .unwrap();
  }
  let cov = match &r.cluster {
    Some(c) => format!(
      "Cluster score sandwich G/(G-1)   {} groups by {}",
      c.group_count,
      c.variable.escape_debug()
    ),
    None if r.robust => "Independent-spell score sandwich N/(N-1)".into(),
    None => "Inverse observed information".into(),
  };
  writeln!(
    out,
    "{cov}   Multiplier = {}",
    show(Some(r.covariance_correction))
  )
  .unwrap();
  if r.likelihood_ratio_df > 0 {
    let note = if r.robust {
      " (robust LR reference withheld)"
    } else if r
      .frailty_report()
      .is_some_and(|(_, f)| f.null_variance == 0.)
    {
      " (null variance at zero, LR reference withheld)"
    } else {
      ""
    };
    writeln!(
      out,
      "Slope LR chi2({}) = {}   p = {}{note}",
      r.likelihood_ratio_df,
      show(Some(r.likelihood_ratio)),
      show(r.likelihood_ratio_p_value)
    )
    .unwrap();
    let w = &r.omnibus_wald;
    writeln!(
      out,
      "Slope Wald chi2({}) = {}   p = {}",
      w.degrees_of_freedom,
      show(w.statistic),
      show(w.p_value)
    )
    .unwrap();
    if let Some(reason) = &w.unavailable_reason {
      writeln!(out, "Wald unavailable ({reason})").unwrap();
    }
  }
  let frailty = r.frailty_report();
  if let Some((kind, f)) = frailty {
    let label = match kind {
      tabdat_stats::FrailtyDistribution::InverseGaussian => "inverse-Gaussian",
      tabdat_stats::FrailtyDistribution::Gamma => "gamma",
    };
    writeln!(
      out,
      "Independent mean-one {label} frailty\nVariance = {}   SE = {}   95% CI [{}, {}]",
      show(Some(f.variance)),
      show(Some(f.standard_error)),
      show(f.confidence_lower),
      show(f.confidence_upper)
    )
    .unwrap();
    writeln!(
      out,
      "lnfrailty = {}   SE = {}   Null variance = {}",
      show(Some(f.log_variance)),
      show(Some(f.log_standard_error)),
      show(Some(f.null_variance))
    )
    .unwrap();
    out.push_str(
      "PH coefficients condition on frailty. Hazard and survival predictions are marginal.\n",
    );
  }
  if let Some(rows) = &r.hazard_ratios {
    out.push_str(&ratio_table(rows, RatioScale::hazard(frailty.is_some())));
    if frailty.is_none() {
      out.push_str("Hazard is constant over time at fixed X.\n");
    }
    return out;
  }
  out.push_str("\nPH coefficients   Normal inference and 95% confidence limits\n");
  writeln!(
    out,
    "{:<13} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}",
    "Variable", "Estimate", "Std. err.", "z", "P>|z|", "Lower", "Upper"
  )
  .unwrap();
  for c in &r.coefficients {
    let name = c.name.escape_debug().to_string();
    writeln!(
      out,
      "{name:<13} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}",
      show(Some(c.value)),
      show(Some(c.standard_error)),
      show(c.statistic),
      show(c.p_value),
      show(c.confidence_lower),
      show(c.confidence_upper)
    )
    .unwrap();
  }
  out.push_str(if frailty.is_some() {
    "NA indicates unavailable inference. The population hazard varies with time.\n"
  } else {
    "NA indicates unavailable inference. Hazard is constant over time at fixed X.\n"
  });
  out
}

pub(super) enum RatioScale {
  Hazard,
  FixedFrailty,
  ConditionalOdds,
}

impl RatioScale {
  pub fn hazard(frailty: bool) -> Self {
    if frailty {
      Self::FixedFrailty
    } else {
      Self::Hazard
    }
  }
}

pub(super) fn ratio_table(rows: &[tabdat_stats::HazardRatio], scale: RatioScale) -> String {
  let (label, short) = match scale {
    RatioScale::ConditionalOdds => ("Conditional odds ratios", "OR"),
    _ => ("Hazard ratios", "HR"),
  };
  let mut out = format!("\n{label} for a one-unit increase at fixed other predictors\n");
  if matches!(scale, RatioScale::FixedFrailty) {
    out.push_str("Conditional on fixed frailty. Marginal hazards can have time-varying ratios.\n");
  }
  writeln!(
    out,
    "Delta SE, two-sided log-scale z for {short} = 1 and 95% log-Wald limits"
  )
  .unwrap();
  writeln!(
    out,
    "{:<13} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}",
    "Variable", short, "Std. err.", "z", "P>|z|", "Lower", "Upper"
  )
  .unwrap();
  for row in rows {
    let name = row.name.escape_debug().to_string();
    writeln!(
      out,
      "{name:<13} {:>10} {:>10} {:>10} {:>10} {:>10} {:>10}",
      show(row.value),
      show(row.standard_error),
      show(row.statistic),
      show(row.p_value),
      show(row.confidence_lower),
      show(row.confidence_upper)
    )
    .unwrap();
  }
  out.push_str("NA indicates unavailable inference or an unrepresentable value.\n");
  out
}

pub(super) fn cox_ties(ties: tabdat_stats::CoxTies) -> &'static str {
  use tabdat_stats::CoxTies::*;
  match ties {
    Breslow => "Breslow",
    Efron => "Efron",
    Exactp => "Exact conditional (exactp)",
  }
}

pub(super) fn contrast(result: &tabdat_stats::HazardContrast) -> String {
  let b = &result.log_hazard_ratio;
  let h = &result.hazard_ratio;
  let (label, short) = if result.conditional_on_failure_count {
    ("Odds ratio", "OR")
  } else {
    ("Hazard ratio", "HR")
  };
  let mut out = format!("{label} contrast   {}\n", b.name.escape_debug());
  if result.conditional_on_failure_count {
    out
      .push_str("Exactp compares failure odds conditional on the failure count in the risk set.\n");
  }
  if result.conditional_on_frailty {
    out.push_str("Conditional on a fixed frailty value.\n");
  }
  writeln!(
    out,
    "{:<13} {:>12} {:>12} {:>13} {:>13}",
    "Scale", "Estimate", "Std. err.", "95% lower", "95% upper"
  )
  .unwrap();
  for (label, point, se, lower, upper) in [
    (
      "Log ratio",
      Some(b.value),
      Some(b.standard_error),
      b.confidence_lower,
      b.confidence_upper,
    ),
    (
      label,
      h.value,
      h.standard_error,
      h.confidence_lower,
      h.confidence_upper,
    ),
  ] {
    writeln!(
      out,
      "{label:<13} {:>12} {:>12} {:>13} {:>13}",
      show(point),
      show(se),
      show(lower),
      show(upper)
    )
    .unwrap();
  }
  writeln!(
    out,
    "Test of {short} = 1   z = {}   Two-sided p = {}",
    show(b.statistic),
    show(b.p_value)
  )
  .unwrap();
  out.push_str("Delta SE on ratio scale. NA indicates an unrepresentable value.\n");
  out
}

pub(super) fn ph_test(r: &tabdat_stats::CoxPhTest) -> String {
  use tabdat_stats::CoxTimeScale;
  let scale = match r.time_scale {
    CoxTimeScale::Identity => "analysis time",
    CoxTimeScale::Log => "log time",
    CoxTimeScale::Rank => "midrank of exit time",
    CoxTimeScale::Km => "1 - KM just before each failure",
  };
  let ties = cox_ties(r.ties);
  let mut out = format!(
    "Cox proportional hazards score test   {ties} ties\nTime transform   {scale}\nRows {}   Failures {}   Distinct failure times {}\n",
    r.observation_count, r.failure_count, r.distinct_failure_times
  );
  writeln!(
    out,
    "{:<22} {:>13} {:>6} {:>13}",
    "Term", "Chi-square", "df", "P(upper)"
  )
  .unwrap();
  for row in &r.terms {
    writeln!(
      out,
      "{:<22} {:>13} {:>6} {:>13}",
      row.name.escape_debug(),
      show(Some(row.statistic)),
      1,
      show(Some(row.p_value))
    )
    .unwrap();
  }
  writeln!(
    out,
    "{:<22} {:>13} {:>6} {:>13}",
    "Global",
    show(Some(r.statistic)),
    r.degrees_of_freedom,
    show(Some(r.p_value))
  )
  .unwrap();
  out.push_str("Null hypothesis   Constant coefficients over time.\nSmall p-values suggest time variation on the selected scale.\n");
  if !r.terms.is_empty() {
    out.push_str("Individual p-values are unadjusted for multiple comparisons.\n");
  }
  out
}

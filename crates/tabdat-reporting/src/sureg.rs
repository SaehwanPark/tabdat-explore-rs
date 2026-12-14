use std::fmt::Write;
use tabdat_domain::SuregResult;

fn number(x: f64) -> String {
  if x != 0. && !(1e-4..1e4).contains(&x.abs()) {
    format!("{x:.3e}")
  } else {
    format!("{x:.5}")
  }
}

fn probability(p: f64) -> String {
  if p < 1e-4 {
    "<0.0001".into()
  } else {
    format!("{p:.4}")
  }
}

fn probability_label(p: f64) -> String {
  if p < 1e-4 {
    "< 0.0001".into()
  } else {
    format!("= {p:.4}")
  }
}

fn correlations(out: &mut String, result: &SuregResult, matrix: &[Vec<f64>]) {
  let fit = &result.fit;
  for (i, a) in fit.equations.iter().enumerate() {
    for (j, b) in fit.equations[..i].iter().enumerate() {
      writeln!(
        out,
        "  {} / {}   {:.6}",
        b.outcome.escape_debug(),
        a.outcome.escape_debug(),
        matrix[i][j]
      )
      .unwrap();
    }
  }
}

fn equations(out: &mut String, fit: &tabdat_domain::LinearSystemFit) {
  for eq in &fit.equations {
    writeln!(
      out,
      "\nEquation {}   RMSE {}   Descriptive R-squared {}",
      eq.outcome.escape_debug(),
      number(eq.rmse),
      number(eq.r_squared)
    )
    .unwrap();
    writeln!(
      out,
      "Joint slopes chi2({}) = {}   P {}",
      eq.df,
      number(eq.chi2),
      probability_label(eq.p_value)
    )
    .unwrap();
    let names = std::iter::once("intercept")
      .chain(eq.predictors.iter().map(String::as_str))
      .map(|s| s.escape_debug().to_string())
      .collect::<Vec<_>>();
    let width = names
      .iter()
      .map(|n| n.chars().count())
      .max()
      .unwrap_or(9)
      .max(9);
    writeln!(
      out,
      "{:<width$} {:>10} {:>10} {:>7} {:>7} {:>10} {:>10}",
      "Variable", "Estimate", "SE", "z", "P>|z|", "Lower 95%", "Upper 95%"
    )
    .unwrap();
    for (j, name) in names.iter().enumerate() {
      let k = eq.parameter_start + j;
      let b = &fit.coefficients[k];
      let z = b
        .statistic
        .map(|v| {
          if v.abs() < 1e3 {
            format!("{v:.2}")
          } else {
            format!("{v:.1e}")
          }
        })
        .unwrap_or_else(|| ".".into());
      writeln!(
        out,
        "{name:<width$} {:>10} {:>10} {:>7} {:>7} {:>10} {:>10}",
        number(b.value),
        b.standard_error.map(number).unwrap_or_else(|| ".".into()),
        z,
        b.p_value.map(probability).unwrap_or_else(|| ".".into()),
        number(fit.lower[k]),
        number(fit.upper[k])
      )
      .unwrap();
    }
  }
}

pub(super) fn render(result: &SuregResult) -> String {
  let fit = &result.fit;
  let method = if fit.iteration.is_some() {
    "Iterated feasible GLS"
  } else {
    "One-step feasible GLS"
  };
  let mut out = format!(
    "Seemingly unrelated regression   {method}\n{} equations   {} common observations   {} rows excluded\nInitial OLS residual covariance uses divisor N. Normal 95% intervals.\n",
    fit.equations.len(),
    fit.observation_count,
    result.sample.dropped_observations
  );
  if let Some(it) = &fit.iteration {
    writeln!(
      out,
      "{} covariance updates   Gaussian log likelihood {:.6} (initial {:.6})",
      it.iterations, it.log_likelihood, it.initial_log_likelihood
    )
    .unwrap();
    writeln!(
      out,
      "Max relative step {:.3e}   Max covariance change {:.3e}   Tolerance {:.0e}",
      it.max_relative_step, it.max_covariance_change, it.tolerance
    )
    .unwrap();
  }
  equations(&mut out, &fit.model);
  if result.corr {
    out.push_str("\nInitial OLS residual correlations\n");
    correlations(&mut out, result, &fit.residual_correlation);
    writeln!(
      out,
      "Breusch-Pagan independence chi2({}) = {}   P {}",
      fit.independence_df,
      number(fit.independence_chi2),
      probability_label(fit.independence_p_value)
    )
    .unwrap();
    if let Some(it) = &fit.iteration {
      out.push_str("\nFinal iterated residual correlations\n");
      correlations(&mut out, result, &it.residual_correlation);
    }
  }
  out.push_str("\nUse outcome__variable and outcome__intercept in lincom and test.\n");
  out
}

fn names(variables: &[String]) -> String {
  variables
    .iter()
    .map(|v| v.escape_debug().to_string())
    .collect::<Vec<_>>()
    .join(" ")
}

pub(super) fn render_reg3(result: &tabdat_domain::Reg3Result) -> String {
  let fit = &result.fit;
  let method = if fit.iteration.is_some() {
    "Iterated three-stage least squares (3SLS)"
  } else {
    "Three-stage least squares (3SLS)"
  };
  let mut out = format!(
    "{method}\n{} equations   {} common observations   {} rows excluded\nEndogenous   {}\nSystem instruments (plus intercept)   {}\nInitial covariance uses structural 2SLS residuals and divisor N.\n",
    fit.model.equations.len(),
    fit.model.observation_count,
    result.sample.dropped_observations,
    names(&fit.endogenous),
    names(&fit.instruments)
  );
  if let Some(it) = &fit.iteration {
    writeln!(out,"{} covariance updates   Max relative step {:.3e}   Max covariance change {:.3e}   Tolerance {:.0e}",it.iterations,it.max_relative_step,it.max_covariance_change,it.tolerance).unwrap();
  }
  out.push_str("\nFirst stages by equation\n");
  let value = |x: Option<f64>| x.map(number).unwrap_or_else(|| ".".into());
  for eq in &fit.first_stage {
    for d in &eq.diagnostics {
      writeln!(
        out,
        "  {} / {}   Excluded   {}",
        eq.outcome.escape_debug(),
        d.endogenous.escape_debug(),
        names(&d.excluded_instruments)
      )
      .unwrap();
      writeln!(
        out,
        "    Partial R-squared {}   Shea {}   F({}, {}) = {}   P {}",
        value(d.partial_r_squared),
        value(d.shea_partial_r_squared),
        d.numerator_df,
        d.denominator_df,
        value(d.f_statistic),
        d.p_value
          .map(probability_label)
          .unwrap_or_else(|| "= .".into())
      )
      .unwrap();
    }
  }
  out.push_str(
    "Model-based SEs and normal 95% intervals can be unreliable with weak instruments.\n",
  );
  equations(&mut out, &fit.model);
  out.push_str("\nUse outcome__variable and outcome__intercept in lincom and test.\n");
  out
}

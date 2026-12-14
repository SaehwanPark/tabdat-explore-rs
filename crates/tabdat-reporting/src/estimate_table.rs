//! Presentation of owned reports only: no fitting or current-data access.

use std::fmt::Write;
use tabdat_domain::{
  EstimateSnapshot, EstimateTableResult, LimitedOutcomeDetails, LinearReportSpecification,
};

fn number(value: Option<f64>) -> String {
  match value.filter(|v| v.is_finite()) {
    Some(value) => format!("{value:.6}"),
    None => "NA".into(),
  }
}

fn row(
  output: &mut String,
  label: &str,
  models: &[EstimateSnapshot],
  value: impl Fn(&EstimateSnapshot) -> String,
) {
  write!(output, "{}", label.escape_debug()).unwrap();
  for model in models {
    write!(output, "\t{}", value(model).escape_debug()).unwrap();
  }
  output.push('\n');
}

fn limited_rows(output: &mut String, models: &[EstimateSnapshot]) {
  if models
    .iter()
    .any(|m| matches!(m.limited_outcome, Some(LimitedOutcomeDetails::Tobit { .. })))
  {
    row(output, "Tobit lower limit", models, |m| {
      match &m.limited_outcome {
        Some(LimitedOutcomeDetails::Tobit { lower_limit, .. }) => number(Some(*lower_limit)),
        _ => "NA".into(),
      }
    });
    row(output, "Left-censored rows", models, |m| {
      match &m.limited_outcome {
        Some(LimitedOutcomeDetails::Tobit {
          left_censored_count,
          ..
        }) => left_censored_count.to_string(),
        _ => "NA".into(),
      }
    });
    row(output, "Uncensored rows", models, |m| {
      match &m.limited_outcome {
        Some(LimitedOutcomeDetails::Tobit {
          uncensored_count, ..
        }) => uncensored_count.to_string(),
        _ => "NA".into(),
      }
    });
    row(output, "Tobit sigma", models, |m| {
      match &m.limited_outcome {
        Some(LimitedOutcomeDetails::Tobit { scale, .. }) => number(Some(scale.value)),
        _ => "NA".into(),
      }
    });
    row(output, "Tobit sigma standard error", models, |m| {
      match &m.limited_outcome {
        Some(LimitedOutcomeDetails::Tobit { scale, .. }) => number(Some(scale.standard_error)),
        _ => "NA".into(),
      }
    });
    row(
      output,
      "Tobit sigma / SE (descriptive)",
      models,
      |m| match &m.limited_outcome {
        Some(LimitedOutcomeDetails::Tobit { scale, .. }) => {
          number(Some(scale.value / scale.standard_error))
        }
        _ => "NA".into(),
      },
    );
    output.push_str("Tobit uses normal z for coefficients. Joint covariance includes log sigma. The scale ratio has no zero-null test.\n");
  }
  if !models.iter().any(|m| m.selection_stage().is_some()) {
    return;
  }
  row(output, "Selection outcome", models, |m| {
    m.selection_stage()
      .map_or_else(|| "NA".into(), |s| s.selection_outcome.clone())
  });
  row(output, "Selected rows", models, |m| {
    m.selection_stage()
      .map_or_else(|| "NA".into(), |s| s.selected_count.to_string())
  });
  row(output, "Unselected rows", models, |m| {
    m.selection_stage()
      .map_or_else(|| "NA".into(), |s| s.unselected_count.to_string())
  });
  row(output, "Selection log likelihood", models, |m| {
    number(m.selection_stage().and_then(|s| s.selection_log_likelihood))
  });
  row(output, "Selection exclusions", models, |m| {
    m.selection_stage().map_or_else(
      || "NA".into(),
      |s| {
        if s.excluded_selection_predictors.is_empty() {
          "none".into()
        } else {
          s.excluded_selection_predictors.join(", ")
        }
      },
    )
  });
  for name in EstimateSnapshot::selection_names(models) {
    for field in ["coefficient", "standard error", "statistic"] {
      row(output, &format!("Select {name} {field}"), models, |m| {
        number(
          m.selection_stage()
            .and_then(|s| s.selection_coefficients.iter().find(|c| c.name == name))
            .map(|c| match field {
              "coefficient" => c.value,
              "standard error" => c.standard_error,
              _ => c.statistic,
            }),
        )
      });
    }
  }
  if models.iter().any(|m| m.joint_selection().is_some()) {
    for (i, name) in ["lnsigma", "athrho"].iter().enumerate() {
      for field in ["coefficient", "standard error", "statistic"] {
        row(output, &format!("ML {name} {field}"), models, |m| {
          number(
            m.joint_selection()
              .and_then(|s| s.ancillary_coefficients.get(i))
              .map(|c| match field {
                "coefficient" => c.value,
                "standard error" => c.standard_error,
                _ => c.statistic,
              }),
          )
        });
      }
    }
    row(output, "ML sigma", models, |m| {
      number(m.joint_selection().map(|s| s.stage.sigma))
    });
    row(output, "ML rho", models, |m| {
      number(m.joint_selection().map(|s| s.stage.rho))
    });
    row(output, "ML lambda", models, |m| {
      number(m.joint_selection().map(|s| s.lambda))
    });
    row(output, "ML independence log likelihood", models, |m| {
      number(m.joint_selection().map(|s| s.independent_log_likelihood))
    });
    row(output, "ML independence LR chi2(1)", models, |m| {
      number(m.joint_selection().map(|s| s.independence_lr_chi_square))
    });
    row(output, "ML independence p-value", models, |m| {
      m.joint_selection().map_or_else(
        || "NA".into(),
        |s| format!("{:.6e}", s.independence_lr_p_value),
      )
    });
    output.push_str("Heckman ML uses the joint Gaussian likelihood and normal z. N counts eligible selection rows. The independence LR test constrains rho to zero on that sample.\n");
  }
  if !models.iter().any(|m| {
    matches!(
      m.limited_outcome,
      Some(LimitedOutcomeDetails::HeckmanTwoStep(_))
    )
  }) {
    return;
  }
  row(output, "Two-step sigma", models, |m| {
    number(
      m.selection_stage()
        .filter(|_| m.joint_selection().is_none())
        .map(|s| s.sigma),
    )
  });
  row(output, "Two-step rho", models, |m| {
    number(
      m.selection_stage()
        .filter(|_| m.joint_selection().is_none())
        .map(|s| s.rho),
    )
  });
  output.push_str("Heckman two-step N counts selection rows. The corrected outcome includes the Mills coefficient. Separate probit and outcome blocks use normal z. There is no joint likelihood or cross-equation test.\n");
}

fn linear_panel_rows(output: &mut String, models: &[EstimateSnapshot]) {
  use tabdat_domain::LinearPanelStatistics::{Between, GaussianMarginalMl, Within};

  if models
    .iter()
    .any(|m| matches!(m.linear_panel_statistics, Some(Between { .. })))
  {
    row(output, "Between mean rows", models, |m| {
      match m.linear_panel_statistics {
        Some(Between { fit_count, .. }) => fit_count.to_string(),
        _ => "NA".into(),
      }
    });
    for (i, label) in [
      "Between R-squared",
      "Between TSS",
      "Between RSS",
      "Between root MSE",
    ]
    .into_iter()
    .enumerate()
    {
      row(output, label, models, |m| {
        let Some(Between {
          r_squared,
          total_sum_of_squares,
          residual_sum_of_squares,
          root_mse,
          ..
        }) = m.linear_panel_statistics
        else {
          return number(None);
        };
        number(
          [
            r_squared,
            Some(total_sum_of_squares),
            Some(residual_sum_of_squares),
            Some(root_mse),
          ][i],
        )
      });
    }
  }

  if models
    .iter()
    .any(|m| matches!(m.linear_panel_statistics, Some(Within { .. })))
  {
    let labels = [
      "FE within R-squared",
      "FE within TSS",
      "FE within RSS",
      "FE root MSE",
    ];
    for (i, label) in labels.into_iter().enumerate() {
      row(output, label, models, |m| {
        let Some(Within {
          r_squared,
          total_sum_of_squares,
          residual_sum_of_squares,
          root_mse,
        }) = m.linear_panel_statistics
        else {
          return number(None);
        };
        number(
          [
            r_squared,
            Some(total_sum_of_squares),
            Some(residual_sum_of_squares),
            Some(root_mse),
          ][i],
        )
      });
    }
  }
  if models
    .iter()
    .any(|m| matches!(m.linear_panel_statistics, Some(GaussianMarginalMl { .. })))
  {
    for (label, unit) in [("ML sigma_u", true), ("ML sigma_e", false)] {
      let component = |m: &EstimateSnapshot| match m.linear_panel_statistics {
        Some(GaussianMarginalMl { sigma_u, sigma_e }) => Some(if unit { sigma_u } else { sigma_e }),
        _ => None,
      };
      row(output, label, models, |m| {
        number(component(m).map(|d| d.estimate))
      });
      row(output, &format!("{label} delta SE"), models, |m| {
        number(component(m).and_then(|d| d.standard_error))
      });
      row(output, &format!("{label} / SE"), models, |m| {
        number(component(m).and_then(|d| d.estimate_se_ratio))
      });
    }
  }
}

fn nls_identifier(name: &str) -> String {
  let mut bytes = name.bytes();
  let bare = bytes
    .next()
    .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
    && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_');
  if bare {
    name.into()
  } else {
    format!("`{}`", name.replace('`', "``"))
  }
}

fn nls_expression(
  expression: &tabdat_stats::NlsExpression,
  model: &tabdat_stats::NlsModel,
) -> String {
  use tabdat_stats::NlsExpression as E;
  let render = |e: &E| nls_expression(e, model);
  match expression {
    E::Constant(v) => v.to_string(),
    E::Predictor(i) => model
      .predictor_names
      .get(*i)
      .map(|name| nls_identifier(name))
      .unwrap_or_else(|| "?".into()),
    E::Parameter(i) => model
      .parameter_names
      .get(*i)
      .map(|name| nls_identifier(name))
      .unwrap_or_else(|| "?".into()),
    E::Negate(e) => format!("(-{})", render(e)),
    E::Add(a, b) => format!("({}+{})", render(a), render(b)),
    E::Subtract(a, b) => format!("({}-{})", render(a), render(b)),
    E::Multiply(a, b) => format!("({}*{})", render(a), render(b)),
    E::Divide(a, b) => format!("({}/{})", render(a), render(b)),
    E::Exp(e) => format!("exp({})", render(e)),
  }
}

pub fn render_estimate_table(table: &EstimateTableResult) -> String {
  let models = &table.models;
  let mut output = String::from("Stored fit comparison (reporting snapshots, no refits)\n");
  row(&mut output, "Estimate", models, |m| m.name.clone());
  row(&mut output, "Estimator", models, |m| m.estimator.clone());
  row(&mut output, "Outcome", models, |m| m.outcome.clone());
  row(&mut output, "Covariance", models, |m| m.covariance.clone());
  if models.iter().any(|m| m.linear_specification.is_some()) {
    row(&mut output, "Linear specification", models, |m| {
      match &m.linear_specification {
        Some(LinearReportSpecification::Wls { variable }) => format!("weight = {variable}"),
        Some(LinearReportSpecification::Gls { variable }) => format!("weight = 1/{variable}"),
        Some(
          LinearReportSpecification::TwoStageLeastSquares {
            exogenous,
            endogenous,
            instruments,
          }
          | LinearReportSpecification::TwoStepGmm {
            exogenous,
            endogenous,
            instruments,
            ..
          },
        ) => {
          format!(
            "exogenous({}) endog({}) iv({})",
            exogenous.join(" "),
            endogenous.join(" "),
            instruments.join(" ")
          )
        }
        None => "NA".into(),
      }
    });
  }
  if models.iter().any(|m| m.panel.is_some()) {
    row(&mut output, "Panel entity", models, |m| {
      m.panel
        .as_ref()
        .map_or("NA".into(), |p| p.entity_variable.clone())
    });
    row(&mut output, "Panel key", models, |m| {
      m.panel
        .as_ref()
        .and_then(|p| p.time_variable.clone())
        .unwrap_or("NA".into())
    });
    row(&mut output, "Panel groups", models, |m| {
      m.panel
        .as_ref()
        .map_or("NA".into(), |p| p.group_count.to_string())
    });
    row(&mut output, "Intercept convention", models, |m| {
      m.panel
        .as_ref()
        .map_or("NA".into(), |p| p.intercept_convention.clone())
    });
  }
  if models
    .iter()
    .any(|m| m.panel.as_ref().is_some_and(|p| p.pooled_pivot.is_some()))
  {
    row(&mut output, "GEE score rows", models, |m| {
      m.panel
        .as_ref()
        .and_then(|p| p.pooled_pivot.as_ref())
        .map_or("NA".into(), |d| d.score_observation_count.to_string())
    });
    row(&mut output, "Zero score weight at", models, |m| {
      m.panel
        .as_ref()
        .and_then(|p| p.pooled_pivot.as_ref())
        .map_or("NA".into(), |d| format!("{:?}", d.zero_weight_time_values))
    });
  }
  let linear_cluster = |m: &EstimateSnapshot| m.panel.as_ref().and_then(|p| p.linear_cluster);
  let has_linear_cluster = models.iter().any(|m| linear_cluster(m).is_some());
  let has_cluster_fe = models
    .iter()
    .any(|m| linear_cluster(m).is_some_and(|p| p.normalized_fe_intercept.is_some()));
  if has_linear_cluster {
    row(&mut output, "Linear cluster multiplier", models, |m| {
      number(linear_cluster(m).map(|p| p.finite_sample_multiplier))
    });
  }
  if has_cluster_fe {
    row(&mut output, "FE common intercept (no SE)", models, |m| {
      number(linear_cluster(m).and_then(|p| p.normalized_fe_intercept))
    });
  }
  let has_adjustment = models.iter().any(|m| {
    m.panel
      .as_ref()
      .is_some_and(|p| p.sandwich_adjustment.is_some())
  });
  if has_adjustment {
    row(&mut output, "GEE sandwich multiplier", models, |m| {
      if m.covariance == "unit_sandwich_uncorrected" {
        "1".into()
      } else {
        number(m.panel.as_ref().and_then(|p| p.sandwich_adjustment))
      }
    });
  }
  if models.iter().any(|m| m.gaussian_log_gee.is_some()) {
    row(&mut output, "Gaussian GEE scale (RSS/N)", models, |m| {
      number(m.gaussian_log_gee.as_ref().map(|d| d.working_scale))
    });
    row(
      &mut output,
      "Gaussian GEE covariance correction",
      models,
      |m| number(m.gaussian_log_gee.as_ref().map(|d| d.covariance_correction)),
    );
  }
  if models.iter().any(|m| m.panel_poisson.is_some()) {
    use tabdat_domain::PanelPoissonDetails::*;
    row(
      &mut output,
      "Zero-total groups before conditioning",
      models,
      |m| match &m.panel_poisson {
        Some(
          ConditionalFe {
            zero_total_group_count,
            ..
          }
          | SharedGammaRe {
            zero_total_group_count,
            ..
          }
          | NormalInterceptRe {
            zero_total_group_count,
            ..
          }
          | ExchangeableGee {
            zero_total_group_count,
            ..
          },
        ) => zero_total_group_count.to_string(),
        None => "NA".into(),
      },
    );
    row(
      &mut output,
      "Rows removed by conditioning",
      models,
      |m| match &m.panel_poisson {
        Some(ConditionalFe {
          zero_total_observation_count,
          ..
        }) => zero_total_observation_count.to_string(),
        Some(_) => "0".into(),
        None => "NA".into(),
      },
    );
    if models
      .iter()
      .any(|m| matches!(m.panel_poisson, Some(ExchangeableGee { .. })))
    {
      row(
        &mut output,
        "Poisson GEE working correlation",
        models,
        |m| {
          number(match m.panel_poisson {
            Some(ExchangeableGee { rho, .. }) => Some(rho),
            _ => None,
          })
        },
      );
    }
  }
  if models.iter().any(|m| m.nls_model.is_some()) {
    row(&mut output, "NLS covariance correction", models, |m| {
      number(m.nls_covariance_correction)
    });
    row(&mut output, "NLS mean", models, |m| {
      m.nls_model
        .as_ref()
        .map(|model| nls_expression(&model.expression, model))
        .unwrap_or_else(|| "NA".into())
    });
  }
  if models.iter().any(|m| m.estimator == "poisson") {
    row(&mut output, "Poisson offset (coefficient 1)", models, |m| {
      if m.estimator == "poisson" {
        m.poisson_offset_variable
          .clone()
          .unwrap_or_else(|| "none".into())
      } else {
        "NA".into()
      }
    });
    row(
      &mut output,
      "Poisson exposure (coefficient 1)",
      models,
      |m| {
        if m.estimator == "poisson" {
          m.poisson_exposure_variable
            .clone()
            .unwrap_or_else(|| "none".into())
        } else {
          "NA".into()
        }
      },
    );
    row(&mut output, "Poisson null model", models, |m| {
      m.poisson_null_model.clone().unwrap_or_else(|| "NA".into())
    });
    row(&mut output, "Poisson null log likelihood", models, |m| {
      number(m.poisson_null_log_likelihood)
    });
  }
  if models
    .iter()
    .any(|m| m.poisson_covariance_correction.is_some())
  {
    row(&mut output, "Poisson covariance correction", models, |m| {
      number(m.poisson_covariance_correction)
    });
  }
  if models.iter().any(|m| m.nb2.is_some()) {
    row(&mut output, "NB2 offset (coefficient 1)", models, |m| {
      m.nb2.as_ref().map_or("NA".into(), |nb2| {
        nb2.offset_variable.clone().unwrap_or_else(|| "none".into())
      })
    });
    row(&mut output, "NB2 exposure (coefficient 1)", models, |m| {
      m.nb2.as_ref().map_or("NA".into(), |nb2| {
        nb2
          .exposure_variable
          .clone()
          .unwrap_or_else(|| "none".into())
      })
    });
    row(&mut output, "NB2 null model", models, |m| {
      m.nb2
        .as_ref()
        .map_or("NA".into(), |nb2| nb2.null_model.clone())
    });
    row(&mut output, "NB2 covariance correction", models, |m| {
      number(m.nb2.as_ref().map(|nb2| nb2.covariance_correction))
    });
    row(&mut output, "NB2 alpha", models, |m| {
      number(m.nb2.as_ref().map(|nb2| nb2.alpha))
    });
    row(&mut output, "NB2 alpha standard error", models, |m| {
      number(m.nb2.as_ref().map(|nb2| nb2.alpha_standard_error))
    });
    row(&mut output, "NB2 alpha 95% lower", models, |m| {
      number(m.nb2.as_ref().and_then(|nb2| nb2.alpha_confidence_lower))
    });
    row(&mut output, "NB2 alpha 95% upper", models, |m| {
      number(m.nb2.as_ref().and_then(|nb2| nb2.alpha_confidence_upper))
    });
    row(&mut output, "NB2 null log likelihood", models, |m| {
      number(m.nb2.as_ref().map(|nb2| nb2.null_log_likelihood))
    });
    row(&mut output, "NB2 McFadden pseudo-R-squared", models, |m| {
      number(m.nb2.as_ref().map(|nb2| nb2.mcfadden_r_squared))
    });
    row(&mut output, "NB2 Poisson-boundary LR", models, |m| {
      number(
        m.nb2
          .as_ref()
          .and_then(|nb2| nb2.dispersion_test.as_ref())
          .map(|test| test.statistic),
      )
    });
    row(
      &mut output,
      "NB2 Poisson-boundary LR p-value",
      models,
      |m| {
        number(
          m.nb2
            .as_ref()
            .and_then(|nb2| nb2.dispersion_test.as_ref())
            .and_then(|test| test.p_value),
        )
      },
    );
  }
  row(&mut output, "Cluster variable", models, |m| {
    m.cluster_variable.clone().unwrap_or("NA".into())
  });
  row(&mut output, "Cluster groups", models, |m| {
    m.cluster_count.map_or("NA".into(), |g| g.to_string())
  });
  row(&mut output, "Coefficient reference", models, |m| {
    match m.inference_degrees_of_freedom {
      Some(df) => format!("{}({df})", m.reference_distribution),
      None => m.reference_distribution.clone(),
    }
  });
  if models.iter().any(|m| !m.linear_design_terms.is_empty()) {
    row(&mut output, "Factor reference levels", models, |m| {
      let factors = m
        .linear_design_terms
        .iter()
        .filter_map(tabdat_domain::LinearDesignTerm::factor)
        .map(|(variable, reference, levels)| {
          format!(
            "{variable}={} of {}",
            reference.unwrap_or("none"),
            levels.len()
          )
        })
        .collect::<Vec<_>>();
      if factors.is_empty() {
        "none".into()
      } else {
        factors.join("; ")
      }
    });
  }
  for name in &table.parameter_names {
    row(&mut output, &format!("{name} coefficient"), models, |m| {
      number(
        m.coefficients
          .iter()
          .find(|c| c.name == *name)
          .map(|c| c.value),
      )
    });
    row(
      &mut output,
      &format!("{name} standard error"),
      models,
      |m| {
        number(
          m.coefficients
            .iter()
            .find(|c| c.name == *name)
            .and_then(|c| c.standard_error),
        )
      },
    );
    row(&mut output, &format!("{name} statistic"), models, |m| {
      number(
        m.coefficients
          .iter()
          .find(|c| c.name == *name)
          .and_then(|c| c.statistic),
      )
    });
  }
  row(&mut output, "N", models, |m| {
    m.observation_count.to_string()
  });
  row(&mut output, "Candidate rows", models, |m| {
    m.sample.total_observations.to_string()
  });
  row(&mut output, "Dropped rows", models, |m| {
    m.sample.dropped_observations.to_string()
  });
  row(&mut output, "Log likelihood (descriptive)", models, |m| {
    number(m.log_likelihood)
  });
  row(&mut output, "Likelihood convention", models, |m| {
    m.log_likelihood_convention.clone().unwrap_or("NA".into())
  });
  row(&mut output, "OLS R-squared", models, |m| {
    number(m.r_squared.filter(|_| m.estimator == "ols"))
  });
  limited_rows(&mut output, models);
  if let Some(criteria) = &table.criteria {
    let item = |m: &EstimateSnapshot| criteria.iter().find(|c| c.name == m.name);
    row(&mut output, "Coefficient count", models, |m| {
      item(m).map_or_else(|| "NA".into(), |c| c.parameter_count.to_string())
    });
    row(&mut output, "AIC", models, |m| {
      number(item(m).and_then(|c| c.aic))
    });
    row(&mut output, "BIC", models, |m| {
      number(item(m).and_then(|c| c.bic))
    });
    output.push_str("Information criteria use the coefficient count. OLS excludes the profiled variance. Compare only like likelihoods on the same observations.\n");
  }
  if models.iter().any(|m| m.linear_sums_of_squares.is_some()) {
    row(&mut output, "Total SS", models, |m| {
      number(m.linear_sums_of_squares.map(|s| s.total))
    });
    row(&mut output, "Residual SS", models, |m| {
      number(m.linear_sums_of_squares.map(|s| s.residual))
    });
    row(&mut output, "Model SS", models, |m| {
      number(m.linear_sums_of_squares.map(|s| s.model))
    });
    row(&mut output, "Linear root MSE", models, |m| {
      number(m.linear_sums_of_squares.and(m.root_mse))
    });
    row(&mut output, "Linear residual df", models, |m| {
      m.linear_sums_of_squares
        .and(m.df_residual)
        .map_or_else(|| "NA".into(), |v| v.to_string())
    });
    output.push_str("Linear SS use fit-time weights where supplied. A constant centers total SS. Model SS equals total minus residual SS and can be negative for 2SLS.\n");
  }
  linear_panel_rows(&mut output, models);
  if models
    .iter()
    .any(|m| matches!(m.estimator.as_str(), "wls" | "gls"))
  {
    row(&mut output, "Weighted R-squared", models, |m| {
      number(
        m.r_squared
          .filter(|_| matches!(m.estimator.as_str(), "wls" | "gls")),
      )
    });
    output.push_str("WLS and diagonal GLS use effective analytic weights and Student t inference (clustered df G-1). Weighted fit measures depend on the weights.\n");
  }
  if models.iter().any(|m| {
    matches!(
      m.linear_specification,
      Some(LinearReportSpecification::TwoStepGmm { .. })
    )
  }) {
    fn test(model: &EstimateSnapshot) -> Option<&tabdat_domain::HansenJResult> {
      match &model.linear_specification {
        Some(LinearReportSpecification::TwoStepGmm { hansen_j, .. }) => hansen_j.as_ref(),
        _ => None,
      }
    }
    row(&mut output, "Hansen J", models, |m| {
      number(test(m).map(|r| r.statistic))
    });
    row(&mut output, "Hansen J df", models, |m| {
      test(m).map_or_else(|| "NA".into(), |r| r.degrees_of_freedom.to_string())
    });
    row(&mut output, "Hansen J p-value", models, |m| {
      number(test(m).map(|r| r.p_value))
    });
    output.push_str("GMM uses the fixed 2SLS pilot weight, uncorrected row or group scores and normal z. Hansen J uses chi-square with L-K df. Exactly identified models have no J test. Strong identification is assumed.\n");
  }
  if models.iter().any(|m| m.estimator == "2sls") {
    row(&mut output, "2SLS structural R-squared", models, |m| {
      number(m.r_squared.filter(|_| m.estimator == "2sls"))
    });
    output.push_str("2SLS uses structural residuals and conventional Student t inference (clustered df G-1). Weak instruments can invalidate this reference.\n");
  }
  if models.iter().any(|m| m.nls_model.is_some()) {
    row(&mut output, "NLS centered R-squared", models, |m| {
      number(m.nls_centered_r_squared)
    });
  }
  if models.iter().any(|m| m.estimator == "poisson") {
    row(
      &mut output,
      "Poisson McFadden pseudo-R-squared",
      models,
      |m| number(m.poisson_mcfadden_r_squared),
    );
  }
  row(
    &mut output,
    "Binary McFadden pseudo-R-squared",
    models,
    |m| number(m.mcfadden_r_squared),
  );
  output.push_str("Statistics use each model's selected covariance/reference: binary/Poisson/NB2 normal z; OLS Student t (clustered: G-1); NLS approximate t. NA means unavailable/absent, not zero.\nSamples/outcomes can differ; equal N does not establish equal rows. JSON retains fit-time candidate positions, not current-data identities.\nGaussian working-model RSS/N, Bernoulli and Poisson/NB2 count likelihoods are descriptive, not a cross-family or robust LR test. Reports cannot restore fits.\n");
  if models.iter().any(|m| m.estimator == "gaussian_nls") {
    output.push_str("Gaussian NLS uses joint observed information, normal z for the mean and ML variance RSS/N. The robust option uses independent joint scores with N/(N-1). Sigma is the positive scale and has no zero-null test.\n");
  }
  if models.iter().any(|m| m.nb2.is_some()) {
    output.push_str("NB2 covariance is the full joint beta/lnalpha matrix; the `lnalpha` coefficient is dispersion, not a mean predictor, and has no invented normal-Wald z/p. Alpha intervals exponentiate the log-alpha interval. The Poisson-boundary LR p-value uses a 50:50 chi-square(0)/chi-square(1) mixture and is unavailable for robust/clustered fits.\n");
  }
  if models.iter().any(|m| m.panel_poisson.is_some()) {
    output.push_str("Panel Poisson coefficients use asymptotic normal z. Conditional and integrated likelihoods cannot be combined in an LR test.\n");
    let has = |estimator| models.iter().any(|m| m.estimator == estimator);
    if has("conditional_poisson_fe") {
      output.push_str(
        "Conditional FE conditions on positive group totals and has no common intercept.\n",
      );
    }
    if has("shared_gamma_poisson_re") {
      output.push_str(
        "Gamma RE uses a mean-one multiplier. The lnalpha z statistic tests unit variance.\n",
      );
    }
    if has("normal_random_intercept_poisson_re") {
      output.push_str("Normal RE uses a mean-zero log effect. The population log mean adds variance/2. The lnsigma2 z statistic tests unit variance.\n");
    }
    if has("poisson_log_exchangeable_gee") {
      output.push_str("Poisson GEE estimates population means with working scale 1. Group sandwiches use G/(G-1). GEE has no joint likelihood.\n");
    }
  }
  if models.iter().any(|m| {
    matches!(
      m.linear_panel_statistics,
      Some(tabdat_domain::LinearPanelStatistics::GaussianMarginalMl { .. })
    )
  }) {
    if models
      .iter()
      .any(|m| m.covariance == "unit_cluster_joint_ml_scores_observed_bread")
    {
      output.push_str("ML sigma_u and sigma_e are unit and residual SDs. SD / SE is descriptive only. The unit-cluster model withholds the variance-component LR test.\n");
    } else {
      output.push_str("ML sigma_u and sigma_e are unit and residual SDs. SD / SE is descriptive only. Unit SD has no regular SE at zero. Use the fitted variance-component test for inference.\n");
    }
  }
  if models.iter().any(|m| m.estimator == "between_effects") {
    output.push_str("Between N counts retained source rows. Regression, Gaussian likelihood and Student t(G-p-1) inference use G equally weighted unit means and p slopes.\n");
  }
  if models.iter().any(|m| m.gaussian_log_gee.is_some()) {
    output.push_str("Gaussian log-link GEE uses working scale RSS/N, group sandwich G/(G-1) and normal z inference. The comparison has no Gaussian log-link GEE likelihood or residual df.\n");
  }
  if models
    .iter()
    .any(|m| m.panel.is_some() && m.panel_poisson.is_none() && m.gaussian_log_gee.is_none())
  {
    if has_linear_cluster {
      if has_cluster_fe {
        output.push_str("Unit-cluster FE reports slopes with Student t(G-1). The normalized common intercept has no cluster SE. Classical FE uses Student t(N-G-p).\n");
      }
      output.push_str("Clustered FE and RE GLS use G/(G-1) times (N-1)/(N-k) with k reported coefficients. Clustered RE ML uses joint unit scores and G/(G-1). RE and selected Gaussian GEE use normal z.\n");
    } else {
      output.push_str("Linear panel FE uses classical Student t(N-G-p); RE and selected Gaussian GEE use asymptotic normal z, not residual-DF t. ");
    }
    if has_adjustment {
      output.push_str("Adjusted Gaussian identity-link GEE multiplies the unit sandwich by G/(G-1). Normal inference still assumes many independent groups. ");
    } else if !has_linear_cluster
      || models.iter().any(|m| {
        m.estimator.ends_with("_gee") && m.panel_poisson.is_none() && m.gaussian_log_gee.is_none()
      })
    {
      output.push_str("Gaussian identity-link GEE unit-sandwich is uncorrected (multiplier 1), not CR1 or few-cluster inference. ");
    }
    if !has_linear_cluster || models.iter().any(|m| m.estimator.ends_with("_gee")) {
      output.push_str("Working GEE relies on its specified covariance.\n");
    }
    output.push_str("Panel keys do not assert calendar time. Linear FE common intercept uses observation-weighted zero effects; population-mean intercepts have a different convention. Panel within/conditional or quasi-GLS R-squared is not substituted for OLS R-squared. Only ML supplies the Gaussian random-intercept marginal likelihood, not quasi-GLS or GEE likelihood.\n");
  }
  if let Some(dataset) = &table.coefficient_table {
    writeln!(
      output,
      "Saved {} primary coefficient rows. Use `use {}` to activate the table.",
      dataset.row_count,
      dataset.source.display()
    )
    .unwrap();
  }
  output
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn nls_formula_distinguishes_non_bare_names() {
    use tabdat_stats::{NlsExpression as E, NlsModel};
    let model = NlsModel {
      outcome: "y".into(),
      predictor_names: vec!["x plus".into()],
      parameter_names: vec!["a".into()],
      expression: E::Add(Box::new(E::Parameter(0)), Box::new(E::Predictor(0))),
    };
    assert_eq!(nls_expression(&model.expression, &model), "(a+`x plus`)");
  }
}

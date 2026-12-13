use serde_json::{Value, json};

pub fn verify(events: &[Value], fits: &[&Value], clustered: &str) {
  let names = ["poisiid", "poishet", clustered];
  let stores: Vec<_> = events
    .iter()
    .filter(|e| e["result_type"] == "EstimateStoreResult")
    .collect();
  let tables: Vec<_> = events
    .iter()
    .filter(|e| e["result_type"] == "EstimateTableResult")
    .collect();
  assert_eq!(stores.len(), 3);
  assert_eq!(tables.len(), 1);
  let table = &tables[0]["data"];
  assert_eq!(
    table["parameter_names"],
    fits[0]["covariance_parameter_names"]
  );
  let reports = table["models"].as_array().unwrap();
  assert_eq!(reports.len(), 3);
  for (i, (report, fit)) in reports.iter().zip(fits).enumerate() {
    assert_eq!(
      stores[i]["data"],
      json!({"name":names[i],"estimator":"poisson","stored_count":i+1})
    );
    assert_eq!(report["name"], names[i]);
    for key in [
      "outcome",
      "estimator",
      "predictors",
      "include_intercept",
      "sample",
      "observation_count",
      "covariance",
      "covariance_parameter_names",
      "covariance_matrix",
      "reference_distribution",
      "df_residual",
      "log_likelihood",
      "log_likelihood_convention",
    ] {
      assert_eq!(report[key], fit[key], "{} {key}", names[i]);
    }
    for key in [
      "count_sum",
      "zero_count",
      "null_model",
      "null_log_likelihood",
      "mcfadden_r_squared",
    ] {
      assert_eq!(report[format!("poisson_{key}")], fit[key]);
    }
    for key in ["inference_degrees_of_freedom", "r_squared", "root_mse"] {
      assert_eq!(report.get(key), Some(&Value::Null));
    }
    assert_eq!(report["cluster_variable"], fit["cluster"]["variable"]);
    assert_eq!(report["cluster_count"], fit["cluster"]["group_count"]);
    let n = fit["observation_count"].as_f64().unwrap();
    let correction = match i {
      0 => 1.,
      1 => n / (n - 1.),
      _ => {
        let g = fit["cluster"]["group_count"].as_f64().unwrap();
        g / (g - 1.)
      }
    };
    assert_eq!(report["poisson_covariance_correction"], correction);
    let coefficients = fit["coefficients"].as_array().unwrap();
    assert_eq!(
      report["coefficients"].as_array().unwrap().len(),
      coefficients.len()
    );
    for (j, c) in coefficients.iter().enumerate() {
      for key in ["name", "value", "standard_error", "statistic", "p_value"] {
        assert_eq!(
          report["coefficients"][j][key], c[key],
          "{} {j} {key}",
          names[i]
        );
      }
    }
  }
}

pub fn verify_text(output: &[u8], clustered: &str) {
  let text = std::str::from_utf8(output).unwrap();
  let header = format!("poisiid\tpoishet\t{clustered}");
  assert!(text.contains(&header), "missing ordered comparison columns");
  assert!(text.contains("Poisson McFadden pseudo-R-squared"));
}

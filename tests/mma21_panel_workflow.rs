mod common;
use common::{TestDir, tabdat_bin};
use serde_json::Value;
use std::collections::BTreeMap;
use std::{fs, path::PathBuf, process::Command};

#[derive(Clone)]
struct Row {
  source: usize,
  id: i32,
  year: i32,
  y: Option<f64>,
  x: f64,
}

// Deliberately interleaved, reverse-time input with one gap and one missing y.
fn panel_fixture() -> (String, Vec<Row>) {
  let mut rows = Vec::new();
  let mut csv = String::from("source_row,lnhr,lnwg,kids,ageh,agesq,disab,id,year\n");
  for t in (0..4).rev() {
    for id in (1..=6).rev() {
      if id == 2 && t == 1 {
        continue;
      }
      let y = (id != 3 || t != 1).then_some(
        7.0 + 0.2 * f64::from(id) + 0.04 * f64::from(t) + 0.005 * f64::from((id * t + 1) % 7),
      );
      let x = 2.0 + 0.15 * f64::from(id) + 0.1 * f64::from(t) + 0.03 * f64::from((id * t + 2) % 5);
      let source = rows.len() + 1;
      let year = 1979 + t;
      csv.push_str(&format!(
        "{source},{},{x},0,30,900,0,{id},{year}\n",
        y.map(|v| v.to_string()).unwrap_or_default()
      ));
      rows.push(Row {
        source,
        id,
        year,
        y,
        x,
      });
    }
  }
  (csv, rows)
}

fn run(dir: &TestDir, script: &str, json: bool) -> std::process::Output {
  let mut command = tabdat_bin();
  command.current_dir(dir.path());
  command.arg(if json { "--json" } else { "--text" });
  command.arg("-f").arg(example(script)).output().unwrap()
}

fn numeric_csv(text: &str) -> Vec<BTreeMap<&str, Option<f64>>> {
  let mut lines = text.lines();
  let headers: Vec<_> = lines.next().unwrap().split(',').collect();
  lines
    .map(|line| {
      headers
        .iter()
        .copied()
        .zip(line.split(',').map(|v| {
          if v.is_empty() {
            None
          } else {
            Some(v.parse().unwrap())
          }
        }))
        .collect()
    })
    .collect()
}

fn example(name: &str) -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    .join("examples/mma21p1panel")
    .join(name)
}
fn convert(dir: &TestDir, text: &str) -> std::process::Output {
  fs::write(dir.path().join("raw input.dat"), text).unwrap();
  Command::new("sh")
    .arg(example("prepare.sh"))
    .arg(dir.path().join("raw input.dat"))
    .arg(dir.path().join("MOM.csv"))
    .output()
    .unwrap()
}
#[test]
fn converter_preserves_token_records_and_refuses_invalid_keys_and_partial_publication() {
  let d = TestDir::new();
  let out = convert(
    &d,
    "7.580 1.91 2 27\r\n729 0 1.00 1979.00\r\n7.750 1.89 2 28 784 0 1.00 1980.00",
  );
  assert!(out.status.success(), "{out:?}");
  let expected = "source_row,lnhr,lnwg,kids,ageh,agesq,disab,id,year\n1,7.580,1.91,2,27,729,0,1.00,1979.00\n2,7.750,1.89,2,28,784,0,1.00,1980.00\n";
  assert_eq!(
    fs::read_to_string(d.path().join("MOM.csv")).unwrap(),
    expected
  );
  let out = convert(&d, "bad");
  assert!(!out.status.success());
  assert_eq!(
    fs::read_to_string(d.path().join("MOM.csv")).unwrap(),
    expected
  );
  for input in [
    "",
    "7.58 1.91 2 27 729 0 1",
    "7.58 1.91 2 27 729 0 1 1979\n7.75 1.89 2",
    "bad 1.91 2 27 729 0 1 1979",
    "1e999 1.91 2 27 729 0 1 1979",
    "NaN 1.91 2 27 729 0 1 1979",
    "7.58 1.91 2 27 729 0 1.00000000000000001 1979",
    "7.58 1.91 2 27 729 0 533 1979",
    "7.58 1.91 2 27 729 0 1 1979.1",
    "7.58 1.91 2 27 729 0 1 1989",
  ] {
    let d = TestDir::new();
    let out = convert(&d, input);
    assert!(!out.status.success(), "{input}: {out:?}");
    assert!(!d.path().join("MOM.csv").exists());
    assert!(
      !fs::read_dir(d.path()).unwrap().any(|p| p
        .unwrap()
        .file_name()
        .to_string_lossy()
        .contains(".tmp."))
    );
  }
}

#[test]
fn native_panel_scripts_preserve_keys_differences_samples_and_text_json_exports() {
  let (csv, rows) = panel_fixture();
  for (script, case, total, n, df) in [
    ("pooled.td", "pols", 23, 22, 20),
    ("first_difference.td", "fd", 16, 14, 12),
  ] {
    let json_dir = TestDir::new();
    let text_dir = TestDir::new();
    for dir in [&json_dir, &text_dir] {
      fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
    }
    let out = run(&json_dir, script, true);
    assert!(out.status.success(), "{out:?}");
    let events: Vec<Value> = String::from_utf8(out.stdout)
      .unwrap()
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    assert!(
      events
        .iter()
        .all(|e| e["schema_version"] == 1 && e.get("error").is_none())
    );
    let fits: Vec<_> = events
      .iter()
      .filter(|e| e["result_type"] == "RegressionResult")
      .map(|e| &e["data"])
      .collect();
    assert_eq!(fits.len(), 3);
    for (fit, covariance) in fits.iter().zip(["nonrobust", "robust", "cluster(id)"]) {
      assert_eq!(fit["covariance"], covariance);
      assert_eq!(fit["observation_count"], n);
      assert_eq!(fit["df_residual"], df);
      assert_eq!(fit["sample"]["total_observations"], total);
      assert_eq!(fit["sample"]["dropped_observations"], total - n);
      assert_eq!(fit["include_intercept"], true);
    }
    for kind in ["TestResult", "LincomResult"] {
      let values: Vec<_> = events.iter().filter(|e| e["result_type"] == kind).collect();
      assert_eq!(values.len(), 3);
      for (event, reference_df) in values.iter().zip([df, df, 5]) {
        assert_eq!(event["data"]["df_residual"], reference_df);
      }
    }
    let out = run(&text_dir, script, false);
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains(&format!("{case}_cluster")), "{text}");
    let filename = if case == "pols" {
      "panel_pooled_predictions.csv"
    } else {
      "panel_fd_predictions.csv"
    };
    let exported = fs::read_to_string(json_dir.path().join(filename)).unwrap();
    assert_eq!(
      exported,
      fs::read_to_string(text_dir.path().join(filename)).unwrap()
    );
    let data = numeric_csv(&exported);
    assert_eq!(data.len(), total as usize);
    let beta: Vec<_> = fits[2]["coefficients"]
      .as_array()
      .unwrap()
      .iter()
      .map(|c| c["value"].as_f64().unwrap())
      .collect();
    let mut last_key = (0, 0);
    for (position, row) in data.into_iter().enumerate() {
      let source = row["source_row"].unwrap() as usize;
      let raw = &rows[source - 1];
      assert_eq!(row["id"], Some(f64::from(raw.id)));
      assert_eq!(row["year"], Some(f64::from(raw.year)));
      let (x, y) = if case == "fd" {
        assert!((raw.id, raw.year) > last_key);
        last_key = (raw.id, raw.year);
        let previous = rows
          .iter()
          .find(|p| p.id == raw.id && p.year == raw.year - 1)
          .unwrap();
        assert_eq!(row["previous_source_row"], Some(previous.source as f64));
        assert_eq!(row["previous_year"], Some(f64::from(previous.year)));
        let dx = raw.x - previous.x;
        let dy = raw.y.zip(previous.y).map(|(a, b)| a - b);
        assert!((row["dlnwg"].unwrap() - dx).abs() < 1e-12);
        if let Some(dy) = dy {
          assert!((row["dlnhr"].unwrap() - dy).abs() < 1e-12);
        } else {
          assert_eq!(row["dlnhr"], None);
        }
        (dx, dy)
      } else {
        assert_eq!(source, position + 1);
        (raw.x, raw.y)
      };
      let fitted = beta[0] + beta[1] * x;
      assert!((row[format!("{case}_fitted").as_str()].unwrap() - fitted).abs() < 1e-12);
      let residual = row[format!("{case}_residual").as_str()];
      if let Some(y) = y {
        assert!((residual.unwrap() - (y - fitted)).abs() < 1e-12);
      } else {
        assert_eq!(residual, None);
      }
    }
    assert_eq!(
      fs::read_to_string(json_dir.path().join("MOM.csv")).unwrap(),
      csv
    );
  }
}

#[test]
fn invalid_panel_keys_stop_before_fits_or_exports_and_existing_exports_are_not_replaced() {
  let (csv, _) = panel_fixture();
  let lines: Vec<_> = csv.lines().collect();
  for (kind, line) in [("duplicate", 4), ("missing", 4), ("fractional", 5)] {
    let dir = TestDir::new();
    let mut fields: Vec<_> = lines[1].split(',').collect();
    let bad = match kind {
      "duplicate" => format!("{csv}{}\n", lines[1]),
      "missing" => {
        fields[7] = "";
        format!(
          "{}\n{}\n{}\n",
          lines[0],
          fields.join(","),
          lines[2..].join("\n")
        )
      }
      _ => {
        fields[8] = "1982.5";
        format!(
          "{}\n{}\n{}\n",
          lines[0],
          fields.join(","),
          lines[2..].join("\n")
        )
      }
    };
    fs::write(dir.path().join("MOM.csv"), &bad).unwrap();
    let out = run(&dir, "first_difference.td", true);
    assert!(!out.status.success(), "{kind}: {out:?}");
    let events: Vec<Value> = String::from_utf8(out.stdout)
      .unwrap()
      .lines()
      .map(|s| serde_json::from_str(s).unwrap())
      .collect();
    assert_eq!(events.last().unwrap()["error"]["line"], line);
    assert!(
      !events
        .iter()
        .any(|e| e["result_type"] == "RegressionResult")
    );
    assert!(!dir.path().join("panel_fd_predictions.csv").exists());
    assert_eq!(fs::read_to_string(dir.path().join("MOM.csv")).unwrap(), bad);
  }
  let dir = TestDir::new();
  fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  let target = dir.path().join("panel_fd_predictions.csv");
  fs::write(&target, "do not replace\n").unwrap();
  let out = run(&dir, "first_difference.td", true);
  assert!(!out.status.success());
  assert_eq!(fs::read_to_string(target).unwrap(), "do not replace\n");
  assert_eq!(fs::read_to_string(dir.path().join("MOM.csv")).unwrap(), csv);
}

#[test]
fn within_script_reports_absorbed_and_inference_df_and_exports_conditional_predictions() {
  let (csv, source) = panel_fixture();
  let json_dir = TestDir::new();
  let text_dir = TestDir::new();
  for dir in [&json_dir, &text_dir] {
    fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  }
  let out = run(&json_dir, "within.td", true);
  assert!(out.status.success(), "{out:?}");
  assert!(out.stderr.is_empty());
  let events: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert!(
    events
      .iter()
      .all(|event| event["schema_version"] == 1 && event.get("error").is_none())
  );
  let fits: Vec<_> = events
    .iter()
    .filter(|e| e["result_type"] == "FixedEffectsResult")
    .map(|e| &e["data"])
    .collect();
  assert_eq!(fits.len(), 2);
  for (fit, covariance, inference_df) in [(fits[0], "nonrobust", 15), (fits[1], "cluster(id)", 5)] {
    assert_eq!(fit["estimator"], "within_fixed_effects");
    assert_eq!(fit["covariance"], covariance);
    assert_eq!(fit["observation_count"], 22);
    assert_eq!(fit["group_count"], 6);
    assert_eq!(fit["slope_count"], 1);
    assert_eq!(fit["absorbed_intercepts"], 6);
    assert_eq!(fit["df_residual"], 15);
    assert_eq!(fit["inference_df"], inference_df);
    assert_eq!(
      fit["sample"],
      serde_json::json!({"total_observations":23,"dropped_observations":1})
    );
    assert_eq!(
      fit["covariance_parameter_names"],
      serde_json::json!(["lnwg"])
    );
    assert_eq!(fit["coefficients"].as_array().unwrap().len(), 1);
    assert_eq!(
      fit["common_intercept_inference"],
      if covariance == "nonrobust" {
        "classical_student_t"
      } else {
        "normalization_point_only"
      }
    );
    assert!(fit.get("log_likelihood").is_none());
  }
  let effects_test = &fits[0]["unit_effects_f_test"];
  assert_eq!(effects_test["null"], "all unit intercepts are equal");
  assert_eq!(effects_test["df_num"], 5);
  assert_eq!(effects_test["df_denom"], 15);
  assert_eq!(
    effects_test["reference"],
    "classical_homoskedastic_pooled_vs_within"
  );
  assert_eq!(
    effects_test["exact_finite_sample_requires_normal_errors"],
    true
  );
  assert!(effects_test["f_statistic"].as_f64().unwrap() >= 0.0);
  assert!((0.0..=1.0).contains(&effects_test["p_value"].as_f64().unwrap()));
  assert!(fits[1].get("unit_effects_f_test").is_none());
  assert!(
    fits[1]["unit_effects_f_test_unavailable_reason"]
      .as_str()
      .unwrap()
      .contains("withheld for unit-clustered covariance")
  );
  for kind in ["TestResult", "LincomResult"] {
    let inference: Vec<_> = events.iter().filter(|e| e["result_type"] == kind).collect();
    assert_eq!(inference.len(), 2);
    assert_eq!(inference[0]["data"]["df_residual"], 15);
    assert_eq!(inference[1]["data"]["df_residual"], 5);
  }
  let out = run(&text_dir, "within.td", false);
  assert!(out.status.success(), "{out:?}");
  let text = String::from_utf8(out.stdout).unwrap();
  assert!(text.contains("Within fixed-effects regression"));
  assert!(text.contains("residual DF (N-G-p) = 15"));
  assert!(text.contains("F test all unit effects = 0 (classical pooled-vs-within)"));
  assert!(text.contains("Unit-effects F test unavailable:"));
  assert!(text.contains("normalization point only"));
  let filename = "panel_within_fe_predictions.csv";
  let exported = fs::read_to_string(json_dir.path().join(filename)).unwrap();
  assert_eq!(
    exported,
    fs::read_to_string(text_dir.path().join(filename)).unwrap()
  );
  let beta = fits[0]["coefficients"][0]["value"].as_f64().unwrap();
  let c = fits[0]["common_intercept"].as_f64().unwrap();
  assert_eq!(
    fits[0]["coefficients"][0]["value"],
    fits[1]["coefficients"][0]["value"]
  );
  let data = numeric_csv(&exported);
  assert_eq!(data.len(), source.len());
  for (position, row) in data.iter().enumerate() {
    let original = &source[position];
    assert_eq!(row["source_row"], Some(original.source as f64));
    assert_eq!(row["id"], Some(f64::from(original.id)));
    assert_eq!(row["year"], Some(f64::from(original.year)));
    let group: Vec<_> = source
      .iter()
      .filter(|r| r.id == original.id && r.y.is_some())
      .collect();
    let xmean = group.iter().map(|r| r.x).sum::<f64>() / group.len() as f64;
    let ymean = group.iter().map(|r| r.y.unwrap()).sum::<f64>() / group.len() as f64;
    let alpha = ymean - xmean * beta;
    let mu = alpha + original.x * beta;
    for prefix in ["fe_classical", "fe_cluster"] {
      assert!(
        (row[format!("{prefix}_xb").as_str()].unwrap() - (c + original.x * beta)).abs() < 1e-12
      );
      assert!((row[format!("{prefix}_xbu").as_str()].unwrap() - mu).abs() < 1e-12);
      assert!((row[format!("{prefix}_u").as_str()].unwrap() - (alpha - c)).abs() < 1e-12);
      let residual = row[format!("{prefix}_residual").as_str()];
      if let Some(y) = original.y {
        assert!((residual.unwrap() - (y - mu)).abs() < 1e-12);
      } else {
        assert_eq!(residual, None);
      }
    }
  }
  assert_eq!(
    fs::read_to_string(json_dir.path().join("MOM.csv")).unwrap(),
    csv
  );
  let out = run(&json_dir, "within.td", true);
  assert!(!out.status.success());
  assert_eq!(
    fs::read_to_string(json_dir.path().join(filename)).unwrap(),
    exported
  );
}

#[test]
fn between_script_uses_equal_weight_joint_case_means_and_exports_identically() {
  let (_, mut source) = panel_fixture();
  // One entirely excluded person, one singleton, and missing x in another
  // person distinguish joint-case means from separate-column SQL AVG samples.
  source.retain(|r| r.id != 6 || r.year == 1982);
  let mut csv = String::from("source_row,lnhr,lnwg,kids,ageh,agesq,disab,id,year\n");
  for row in &mut source {
    if row.id == 5 {
      row.y = None;
    }
    if row.id == 4 && row.year == 1980 {
      row.x = f64::NAN;
    }
    csv.push_str(&format!(
      "{},{},{},0,30,900,0,{},{}\n",
      row.source,
      row.y.map(|v| v.to_string()).unwrap_or_default(),
      if row.x.is_finite() {
        row.x.to_string()
      } else {
        String::new()
      },
      row.id,
      row.year
    ));
  }
  let json_dir = TestDir::new();
  let text_dir = TestDir::new();
  for dir in [&json_dir, &text_dir] {
    fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  }
  let out = run(&json_dir, "between.td", true);
  assert!(out.status.success(), "{out:?}");
  let events: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let fits: Vec<_> = events
    .iter()
    .filter(|e| e["result_type"] == "RegressionResult")
    .map(|e| &e["data"])
    .collect();
  assert_eq!(fits.len(), 2);
  for (fit, covariance) in fits.iter().zip(["nonrobust", "robust"]) {
    assert_eq!(fit["estimator"], "ols");
    assert_eq!(fit["covariance"], covariance);
    assert_eq!(fit["observation_count"], 5);
    assert_eq!(fit["df_residual"], 3);
    assert_eq!(
      fit["sample"],
      serde_json::json!({"total_observations":5,"dropped_observations":0})
    );
  }
  assert_eq!(
    fits[0]["coefficients"][1]["value"],
    fits[1]["coefficients"][1]["value"]
  );
  for kind in ["TestResult", "LincomResult"] {
    let inference: Vec<_> = events.iter().filter(|e| e["result_type"] == kind).collect();
    assert_eq!(inference.len(), 2);
    assert!(inference.iter().all(|e| e["data"]["df_residual"] == 3));
  }
  let out = run(&text_dir, "between.td", false);
  assert!(out.status.success(), "{out:?}");
  assert!(
    String::from_utf8(out.stdout)
      .unwrap()
      .contains("between_hc1")
  );
  let filename = "panel_between_predictions.csv";
  let exported = fs::read_to_string(json_dir.path().join(filename)).unwrap();
  assert_eq!(
    exported,
    fs::read_to_string(text_dir.path().join(filename)).unwrap()
  );
  let means = numeric_csv(&exported);
  assert_eq!(means.len(), 5);
  let mut xy = Vec::new();
  for (mean, id) in means.iter().zip([1, 2, 3, 4, 6]) {
    assert_eq!(mean["id"], Some(f64::from(id)));
    let selected: Vec<_> = source
      .iter()
      .filter(|r| r.id == id && r.y.is_some() && r.x.is_finite())
      .collect();
    let n = selected.len() as f64;
    let x = selected.iter().map(|r| r.x).sum::<f64>() / n;
    let y = selected.iter().map(|r| r.y.unwrap()).sum::<f64>() / n;
    assert_eq!(mean["model_rows"], Some(n));
    assert_eq!(
      mean["first_year"],
      Some(f64::from(selected.iter().map(|r| r.year).min().unwrap()))
    );
    assert_eq!(
      mean["last_year"],
      Some(f64::from(selected.iter().map(|r| r.year).max().unwrap()))
    );
    assert!((mean["mean_lnwg"].unwrap() - x).abs() < 1e-12);
    assert!((mean["mean_lnhr"].unwrap() - y).abs() < 1e-12);
    xy.push((x, y));
  }
  // Independent centered scalar formula also rules out weighting by T_i.
  let xbar = xy.iter().map(|r| r.0).sum::<f64>() / 5.0;
  let ybar = xy.iter().map(|r| r.1).sum::<f64>() / 5.0;
  let slope = xy.iter().map(|(x, y)| (x - xbar) * (y - ybar)).sum::<f64>()
    / xy.iter().map(|(x, _)| (x - xbar).powi(2)).sum::<f64>();
  assert!((fits[0]["coefficients"][1]["value"].as_f64().unwrap() - slope).abs() < 1e-12);
  for (mean, (x, y)) in means.iter().zip(xy) {
    let fitted = ybar + slope * (x - xbar);
    assert!((mean["between_fitted"].unwrap() - fitted).abs() < 1e-12);
    assert!((mean["between_residual"].unwrap() - (y - fitted)).abs() < 1e-12);
  }
  assert_eq!(
    fs::read_to_string(json_dir.path().join("MOM.csv")).unwrap(),
    csv
  );
  let out = run(&json_dir, "between.td", true);
  assert!(!out.status.success());
  assert_eq!(
    fs::read_to_string(json_dir.path().join(filename)).unwrap(),
    exported
  );
}

fn balanced_panel_summary_fixture() -> String {
  let mut csv = String::from("source_row,lnhr,lnwg,kids,ageh,agesq,disab,id,year\n");
  let mut source_row = 0;
  for id in 1..=532 {
    for year in 1979..=1988 {
      let t = year - 1979;
      let lnhr =
        6.5 + 0.01 * f64::from(id) + 0.04 * f64::from(t) + 0.001 * f64::from((id * t + 3) % 7);
      let lnwg =
        2.0 + 0.003 * f64::from(id) + 0.01 * f64::from(t) + 0.002 * f64::from((id + t) % 5);
      let kids = (id + t) % 7;
      let ageh = 22 + (id % 30) + t;
      let agesq = ageh * ageh;
      let disab = (id + t) % 2;
      source_row += 1;
      csv.push_str(&format!(
        "{source_row},{lnhr},{lnwg},{kids},{ageh},{agesq},{disab},{id},{year}\n"
      ));
    }
  }
  csv
}

#[test]
fn data_summary_script_reports_complete_panel_and_rejects_changed_cohorts() {
  let csv = balanced_panel_summary_fixture();
  let dir = TestDir::new();
  fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  let out = run(&dir, "data_summary.td", true);
  assert!(out.status.success(), "{out:?}");
  let events: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  assert!(
    events
      .iter()
      .all(|e| e["schema_version"] == 1 && e.get("error").is_none())
  );
  assert_eq!(
    events
      .iter()
      .filter(|event| event["result_type"] == "GenerateResult")
      .count(),
    10
  );
  let describe = &events
    .iter()
    .find(|event| event["result_type"] == "DescribeResult")
    .unwrap()["data"]["dataset"]["columns"];
  let names: Vec<_> = describe
    .as_array()
    .unwrap()
    .iter()
    .map(|column| column["name"].as_str().unwrap())
    .collect();
  assert_eq!(names.len(), 18);
  assert_eq!(names[8], "dyear1");
  assert_eq!(names[17], "dyear10");
  assert!(
    describe.as_array().unwrap()[8..]
      .iter()
      .all(|column| column["data_type"] == "TINYINT")
  );
  let summary = &events
    .iter()
    .find(|event| event["result_type"] == "SummarizeResult")
    .unwrap()["data"]["rows"];
  assert_eq!(summary.as_array().unwrap().len(), 18);
  let years = events
    .iter()
    .find(|event| event["result_type"] == "TabulateResult")
    .unwrap();
  assert_eq!(years["data"]["rows"].as_array().unwrap().len(), 10);
  assert!(
    years["data"]["rows"]
      .as_array()
      .unwrap()
      .iter()
      .all(|row| row[1] == 532)
  );

  let tables: Vec<_> = events
    .iter()
    .filter(|event| event["result_type"] == "TableResult")
    .map(|event| &event["data"])
    .collect();
  assert_eq!(tables.len(), 1);
  let xtdes = events
    .iter()
    .find(|event| event["result_type"] == "XtDesResult")
    .unwrap();
  assert_eq!(xtdes["data"]["observation_count"], 5320);
  assert_eq!(xtdes["data"]["panel_count"], 532);
  assert_eq!(xtdes["data"]["period_count"], 10);
  assert_eq!(xtdes["data"]["panel_min"], 1);
  assert_eq!(xtdes["data"]["panel_max"], 532);
  assert_eq!(xtdes["data"]["time_min"], 1979);
  assert_eq!(xtdes["data"]["time_max"], 1988);
  assert_eq!(xtdes["data"]["balanced"], true);
  assert_eq!(xtdes["data"]["distinct_pattern_count"], 1);
  assert_eq!(xtdes["data"]["patterns"][0]["panel_count"], 532);
  assert_eq!(
    xtdes["data"]["patterns"][0]["counts_by_period"]
      .as_array()
      .unwrap()
      .len(),
    10
  );
  let xtsum = events
    .iter()
    .find(|event| event["result_type"] == "XtSumResult")
    .unwrap();
  assert_eq!(xtsum["data"]["id_variable"], "id");
  assert_eq!(xtsum["data"]["rows"].as_array().unwrap().len(), 6);
  assert_eq!(xtsum["data"]["rows"][0]["variable"], "lnhr");
  assert_eq!(xtsum["data"]["rows"][0]["overall_n"], 5320);
  assert_eq!(xtsum["data"]["rows"][0]["between_n"], 532);
  assert_eq!(xtsum["data"]["rows"][0]["within_n"], 5320);
  assert_eq!(xtsum["data"]["rows"][0]["mean_t"], 10.0);
  assert_eq!(fs::read_to_string(dir.path().join("MOM.csv")).unwrap(), csv);

  let mut variants = Vec::new();
  let mut duplicate = csv.lines().map(str::to_owned).collect::<Vec<_>>();
  let mut fields = duplicate[2]
    .split(',')
    .map(str::to_owned)
    .collect::<Vec<_>>();
  fields[8] = "1979".to_owned();
  duplicate[2] = fields.join(",");
  variants.push(("duplicate key", duplicate.join("\n") + "\n"));

  let mut missing_year = csv.lines().map(str::to_owned).collect::<Vec<_>>();
  missing_year.pop();
  variants.push(("missing year", missing_year.join("\n") + "\n"));

  let mut extra_year = csv.lines().map(str::to_owned).collect::<Vec<_>>();
  let last = extra_year.len() - 1;
  let mut fields = extra_year[last]
    .split(',')
    .map(str::to_owned)
    .collect::<Vec<_>>();
  fields[8] = "1989".to_owned();
  extra_year[last] = fields.join(",");
  variants.push(("extra year", extra_year.join("\n") + "\n"));

  let mut nonfinite = csv.lines().map(str::to_owned).collect::<Vec<_>>();
  let mut fields = nonfinite[1]
    .split(',')
    .map(str::to_owned)
    .collect::<Vec<_>>();
  fields[1] = "NaN".to_owned();
  nonfinite[1] = fields.join(",");
  let nonfinite = nonfinite.join("\n") + "\n";
  variants.push(("nonfinite field", nonfinite));

  let mut short_panel = csv.lines().map(str::to_owned).collect::<Vec<_>>();
  short_panel.drain(short_panel.len() - 10..);
  variants.push(("wrong row count", short_panel.join("\n") + "\n"));

  for (kind, bad) in variants {
    let dir = TestDir::new();
    fs::write(dir.path().join("MOM.csv"), &bad).unwrap();
    let out = run(&dir, "data_summary.td", true);
    assert!(!out.status.success(), "{kind}: {out:?}");
    let events: Vec<Value> = String::from_utf8(out.stdout)
      .unwrap()
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    assert!(
      events.last().unwrap().get("error").is_some(),
      "{kind}: {events:?}"
    );
    assert_eq!(fs::read_to_string(dir.path().join("MOM.csv")).unwrap(), bad);
    assert_eq!(
      fs::read_dir(dir.path()).unwrap().count(),
      1,
      "{kind} created an artifact"
    );
  }
}

#[test]
fn between_script_rejects_bad_keys_or_unusable_samples_before_export() {
  let (csv, _) = panel_fixture();
  for kind in [
    "duplicate",
    "missing_key",
    "fractional_key",
    "no_model_cases",
    "singular",
  ] {
    let dir = TestDir::new();
    let mut lines: Vec<String> = csv.lines().map(str::to_owned).collect();
    if kind == "duplicate" {
      lines.push(lines[1].clone());
    } else {
      for line in &mut lines[1..] {
        let mut fields: Vec<_> = line.split(',').map(str::to_owned).collect();
        match kind {
          "missing_key" => fields[7] = String::new(),
          "fractional_key" => fields[8] = "1982.5".into(),
          "no_model_cases" => fields[1] = String::new(),
          "singular" => fields[2] = "2".into(),
          _ => unreachable!(),
        }
        *line = fields.join(",");
      }
    }
    let bad = lines.join("\n") + "\n";
    fs::write(dir.path().join("MOM.csv"), &bad).unwrap();
    let out = run(&dir, "between.td", true);
    assert!(!out.status.success(), "{kind}: {out:?}");
    let events: Vec<Value> = String::from_utf8(out.stdout)
      .unwrap()
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    assert!(
      events.last().unwrap().get("error").is_some(),
      "{kind}: {events:?}"
    );
    assert!(
      !events
        .iter()
        .any(|e| e["result_type"] == "RegressionResult")
    );
    assert!(!dir.path().join("panel_between_predictions.csv").exists());
    assert_eq!(fs::read_to_string(dir.path().join("MOM.csv")).unwrap(), bad);
  }
}

#[test]
fn random_effects_scripts_report_normal_gls_and_preserve_order_and_exports() {
  for (script, filename, covariance, fit_count, prefix) in [
    (
      "random_effects.td",
      "panel_re_gls_predictions.csv",
      "nonrobust",
      1,
      "re",
    ),
    (
      "random_effects_cluster.td",
      "panel_re_cluster_predictions.csv",
      "cluster(id)",
      2,
      "re_cluster",
    ),
  ] {
    let (_, source) = panel_fixture();
    let source: Vec<_> = source.into_iter().filter(|r| r.id != 2).collect();
    let mut csv = String::from("source_row,lnhr,lnwg,kids,ageh,agesq,disab,id,year\n");
    for row in &source {
      csv.push_str(&format!(
        "{},{},{},0,30,900,0,{},{}\n",
        row.source,
        row.y.unwrap_or(7.8),
        row.x,
        row.id,
        row.year
      ));
    }
    let json_dir = TestDir::new();
    let text_dir = TestDir::new();
    for dir in [&json_dir, &text_dir] {
      fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
    }
    let out = run(&json_dir, script, true);
    assert!(out.status.success(), "{out:?}");
    let events: Vec<Value> = String::from_utf8(out.stdout)
      .unwrap()
      .lines()
      .map(|s| serde_json::from_str(s).unwrap())
      .collect();
    let fits: Vec<_> = events
      .iter()
      .filter(|e| e["result_type"] == "RandomEffectsResult")
      .map(|e| &e["data"])
      .collect();
    assert_eq!(fits.len(), fit_count);
    assert_eq!(fits[0]["covariance"], covariance);
    if fit_count == 2 {
      assert_eq!(fits[0], fits[1]);
    }
    let fit = fits[0];
    assert_eq!(fit["observation_count"], 20);
    assert_eq!(fit["group_count"], 5);
    assert_eq!(fit["group_size"], 4);
    assert_eq!(fit["df_residual"], 18);
    assert_eq!(fit["reference_distribution"], "normal");
    assert_eq!(fit["wald_df"], 1);
    assert_eq!(fit["wald_reference"], "chi_square");
    assert_eq!(
      fit["sample"],
      serde_json::json!({"total_observations":20,"dropped_observations":0})
    );
    assert_eq!(fit["coefficients"][0]["ci_level"], 95);
    assert!(fit.get("log_likelihood").is_none());
    assert!(fit.get("r_squared").is_none());
    let out = run(&text_dir, script, false);
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("Balanced one-way random-effects GLS"));
    assert!(text.contains("normal inference"));
    let exported = fs::read_to_string(json_dir.path().join(filename)).unwrap();
    assert_eq!(
      exported,
      fs::read_to_string(text_dir.path().join(filename)).unwrap()
    );
    let data = numeric_csv(&exported);
    assert_eq!(data.len(), 20);
    let intercept = fit["coefficients"][0]["value"].as_f64().unwrap();
    let slope = fit["coefficients"][1]["value"].as_f64().unwrap();
    for (row, original) in data.iter().zip(&source) {
      assert_eq!(row["source_row"], Some(original.source as f64));
      assert_eq!(row["id"], Some(f64::from(original.id)));
      assert_eq!(row["year"], Some(f64::from(original.year)));
      let fitted = intercept + slope * original.x;
      assert!((row[format!("{prefix}_xb").as_str()].unwrap() - fitted).abs() < 1e-12);
      assert!(
        (row[format!("{prefix}_residual").as_str()].unwrap()
          - (original.y.unwrap_or(7.8) - fitted))
          .abs()
          < 1e-12
      );
    }
    assert_eq!(
      fs::read_to_string(json_dir.path().join("MOM.csv")).unwrap(),
      csv
    );
    let out = run(&json_dir, script, true);
    assert!(!out.status.success());
    assert_eq!(
      fs::read_to_string(json_dir.path().join(filename)).unwrap(),
      exported
    );
    // Ragged retained samples now use the unbalanced Swamy-Arora path.
    let unequal_dir = TestDir::new();
    fs::write(unequal_dir.path().join("MOM.csv"), panel_fixture().0).unwrap();
    let out = run(&unequal_dir, script, true);
    assert!(out.status.success(), "{out:?}");
    let events: Vec<Value> = String::from_utf8(out.stdout)
      .unwrap()
      .lines()
      .map(|line| serde_json::from_str(line).unwrap())
      .collect();
    let fits: Vec<_> = events
      .iter()
      .filter(|event| event["result_type"] == "UnbalancedRandomEffectsGlsResult")
      .map(|event| &event["data"])
      .collect();
    assert_eq!(fits.len(), fit_count);
    assert_eq!(fits[0]["covariance"], covariance);
    assert_eq!(fits[0]["observation_count"], 22);
    assert_eq!(fits[0]["group_count"], 6);
    assert_eq!(fits[0]["group_size"], Value::Null);
    assert_eq!(fits[0]["minimum_group_size"], 3);
    assert_eq!(fits[0]["maximum_group_size"], 4);
    assert_eq!(
      fits[0]["sample"],
      serde_json::json!({"total_observations":23,"dropped_observations":1})
    );
    if fit_count == 2 {
      assert_eq!(fits[0], fits[1]);
    }
    assert_eq!(
      numeric_csv(&fs::read_to_string(unequal_dir.path().join(filename)).unwrap()).len(),
      23
    );
  }
}

#[test]
fn singular_cluster_wald_is_explicitly_unavailable_in_json_and_text_without_losing_fit() {
  let dir = TestDir::new();
  let mut csv = String::from("id,year,y,x,z\n");
  for id in 1..=6 {
    for t in 0..4 {
      let g = if id <= 2 { 1 } else { id };
      let x = f64::from(t) + 0.2 * f64::from(g);
      let z = f64::from(t * t) + 0.05 * f64::from(g * g);
      let sign = if id == 1 {
        1.0
      } else if id == 2 {
        -1.0
      } else {
        0.0
      };
      let y = 1.0 + 0.7 * x - 0.3 * z + sign * (0.01 + f64::from(t) - 1.5);
      csv.push_str(&format!("{id},{t},{y},{x},{z}\n"));
    }
  }
  fs::write(dir.path().join("rank.csv"), csv).unwrap();
  for json in [true, false] {
    let out = tabdat_bin()
      .current_dir(dir.path())
      .arg(if json { "--json" } else { "--text" })
      .args([
        "-c",
        "use rank.csv",
        "-c",
        "xtreg y x z, re id(id) time(year) cluster(id)",
        "-c",
        "predict fitted, xb",
      ])
      .output()
      .unwrap();
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    if json {
      let events: Vec<Value> = text
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
      let fit = &events
        .iter()
        .find(|e| e["result_type"] == "RandomEffectsResult")
        .unwrap()["data"];
      assert_eq!(fit["wald_df"], 2);
      assert_eq!(fit["wald_statistic"], Value::Null);
      assert_eq!(fit["wald_p_value"], Value::Null);
      assert_eq!(fit["wald_unavailable_reason"], "singular_slope_covariance");
      assert_eq!(events.last().unwrap()["result_type"], "PredictionResult");
    } else {
      assert!(text.contains("Slope Wald unavailable: singular_slope_covariance"));
    }
  }
}

fn interleaved_mom() -> String {
  let mut csv = String::from("source_row,id,year,lnhr,lnwg\n");
  for t in (0..10).rev() {
    for id in (1..=532).rev() {
      let source = t * 532 + id;
      let x = 1.0 + f64::from((17 * source + t * id) % 137) / 100.0;
      let y =
        6.0 + f64::from(id % 19) / 50.0 + 0.12 * x + f64::from((23 * source + t * t) % 67) / 100.0;
      csv.push_str(&format!("{source},{id},{},{y},{x}\n", 1979 + t));
    }
  }
  csv
}

#[test]
fn mom_comparisons_align_all_cohorts_and_leave_initial_differences_blank() {
  let csv = interleaved_mom();
  let dir = TestDir::new();
  fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  let out = run(&dir, "comparisons.td", true);
  assert!(
    out.status.success(),
    "{}",
    String::from_utf8_lossy(&out.stderr)
  );
  let events: Vec<Value> = String::from_utf8(out.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let tables: Vec<_> = events
    .iter()
    .filter(|v| v["result_type"] == "EstimateTableResult")
    .map(|v| v["data"]["models"].as_array().unwrap())
    .collect();
  assert_eq!(
    tables.iter().map(|t| t.len()).collect::<Vec<_>>(),
    [5, 5, 1]
  );
  let grouped = &tables[0][2];
  assert_eq!(grouped["inference_degrees_of_freedom"], 531);
  assert_eq!(grouped["df_residual"], 5318);
  assert_eq!(tables[0][3]["observation_count"], 532);
  assert_eq!(tables[0][4]["df_residual"], 4787);
  let retained: Vec<_> = (0..5320).filter(|i| i % 10 != 0).collect();
  for model in &tables[1][..3] {
    assert_eq!(model["observation_count"], 4788);
    assert_eq!(
      model["sample"]["retained_indices"],
      serde_json::json!(retained)
    );
    assert_eq!(model["sample"]["dropped_observations"], 532);
  }
  assert!(tables[1][3]["log_likelihood"].is_null());
  assert!(tables[1][4]["log_likelihood"].is_number());
  assert_eq!(tables[2][0]["covariance"], "working_gaussian_exchangeable");
  let sums = &events[events.len() - 2]["data"]["rows"];
  assert_eq!(sums[1][1], 5320);
  assert_eq!(sums[1][2], 532);
  assert_eq!(sums[2][5], sums[0][6]);
  assert!(sums[2][5].as_f64().unwrap() > sums[2][6].as_f64().unwrap());
  let export = fs::read_to_string(dir.path().join("panel_comparison_predictions.csv")).unwrap();
  let rows = numeric_csv(&export);
  assert_eq!(rows.len(), 5320);
  for (i, row) in rows.iter().enumerate() {
    assert_eq!(
      row["source_row"],
      Some(((i % 10) * 532 + i / 10 + 1) as f64)
    );
    for field in ["dlnhr", "dlnwg", "fd_xb", "fd_e"] {
      assert_eq!(row[field].is_none(), i % 10 == 0);
    }
    if i % 10 > 0 {
      let diff = row["lnhr"].unwrap() - rows[i - 1]["lnhr"].unwrap();
      assert!((row["fd_xb"].unwrap() + row["fd_e"].unwrap() - diff).abs() < 1e-12);
    }
  }
}

#[test]
fn mom_comparisons_require_complete_finite_year_pairs_before_any_estimation() {
  let valid = balanced_panel_summary_fixture();
  for input in [
    valid.lines().take(5320).collect::<Vec<_>>().join("\n"),
    valid.replacen(",1979\n", ",1980\n", 1),
    valid.replacen(",1979\n", ",1978\n", 1),
    valid.replacen("\n1,6.", "\n1,26.", 1),
  ] {
    let dir = TestDir::new();
    fs::write(dir.path().join("MOM.csv"), input).unwrap();
    let out = run(&dir, "comparisons.td", true);
    assert!(!out.status.success());
    let events = String::from_utf8(out.stdout).unwrap();
    assert!(events.contains("\"error\"") && !events.contains("RegressionResult"));
    assert!(!dir.path().join("panel_comparison_predictions.csv").exists());
  }
}

#[test]
fn native_between_compares_both_covariances_with_explicit_means_and_closes_export_on_failure() {
  let csv = balanced_panel_summary_fixture();
  let dir = TestDir::new();
  fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  let output = run(&dir, "native_between.td", true);
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let events: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|s| serde_json::from_str(s).unwrap())
    .collect();
  let data = |name: &str| {
    events
      .iter()
      .filter(|v| v["result_type"] == name)
      .map(|v| &v["data"])
      .collect::<Vec<_>>()
  };
  let fits = data("BetweenEffectsResult");
  let reports = data("EstimateTableResult");
  assert_eq!(fits.len(), 2);
  assert_eq!(reports.len(), 2);
  for (i, fit) in fits.iter().enumerate() {
    assert_eq!(fit["observation_count"], 5320);
    assert_eq!(fit["mean_fit"]["observation_count"], 532);
    assert_eq!(fit["inference_degrees_of_freedom"], 530);
    assert_eq!(fit["units"].as_array().unwrap().len(), 532);
    assert_eq!(fit["mean_fitted_values"].as_array().unwrap().len(), 532);
    assert_eq!(fit["mean_residuals"].as_array().unwrap().len(), 532);
    assert_eq!(fit["confidence_intervals_95"].as_array().unwrap().len(), 2);
    let models = &reports[i]["models"];
    assert_eq!(models[0]["sample"], fit["sample"]);
    assert_eq!(models[0]["linear_panel_statistics"]["fit_count"], 532);
    assert_eq!(models[1]["observation_count"], 532);
    for j in 0..2 {
      for k in ["value", "standard_error"] {
        let a = fit["coefficients"][j][k].as_f64().unwrap();
        let b = models[1]["coefficients"][j][k].as_f64().unwrap();
        assert!((a - b).abs() < 1e-10);
      }
    }
  }
  let path = dir.path().join("panel_native_between.csv");
  let original = fs::read(&path).unwrap();
  assert!(!run(&dir, "native_between.td", false).status.success());
  assert_eq!(fs::read(&path).unwrap(), original);
  let other = TestDir::new();
  fs::write(other.path().join("MOM.csv"), csv).unwrap();
  let output = run(&other, "native_between.td", false);
  assert!(output.status.success());
  let text = String::from_utf8(output.stdout).unwrap();
  assert!(text.contains("Source rows = 5320 of 5320    Mean rows (G) = 532"));
  assert!(text.contains("Between mean rows\t532\tNA\tNA\n"));
  assert!(text.contains("HC1 on unit means"));
  assert_eq!(
    fs::read(other.path().join("panel_native_between.csv")).unwrap(),
    original
  );
}

#[test]
fn manual_panel_comparisons_keep_fitted_weights_samples_and_source_design_labels() {
  let csv = balanced_panel_summary_fixture();
  let dir = TestDir::new();
  fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  let output = run(&dir, "manual_comparisons.td", true);
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let events: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let data = |kind: &str| {
    events
      .iter()
      .filter(|e| e["result_type"] == kind)
      .map(|e| &e["data"])
      .collect::<Vec<_>>()
  };
  assert_eq!(
    data("SummarizeResult")
      .iter()
      .map(|d| d["rows"].as_array().unwrap().len())
      .collect::<Vec<_>>(),
    [8, 21, 14]
  );
  let tables = data("EstimateTableResult");
  assert_eq!(tables.len(), 5);
  let names = [
    ["fextreg", "febyols", "fehet", "fepanel"],
    ["reglsxtreg", "reglsbyols", "reglshet", "reglspanel"],
    ["remlextreg", "remlebyols", "remlehet", "remlepanel"],
  ];
  for (table, row) in tables[2..].iter().zip(names) {
    let models = table["models"].as_array().unwrap();
    assert_eq!(models.len(), 4);
    for (m, name) in models.iter().zip(row) {
      assert_eq!(m["name"], name);
      assert_eq!(m["observation_count"], 5320);
      assert_eq!(
        m["sample"]["retained_indices"].as_array().unwrap().len(),
        5320
      );
    }
    assert_eq!(models[2]["covariance"], "robust");
    assert_eq!(models[3]["covariance"], "cluster(id)");
    assert_eq!(models[3]["df_residual"], 5318);
    assert_eq!(models[3]["inference_degrees_of_freedom"], 531);
  }
  assert_eq!(tables[2]["models"][0]["df_residual"], 4787);
  assert_eq!(tables[4]["models"][2]["outcome"], "reglsdlnhr");
  assert_eq!(
    tables[4]["models"][2]["covariance_matrix"],
    tables[3]["models"][2]["covariance_matrix"]
  );
  assert_eq!(tables[4]["models"][3]["outcome"], "remledlnhr");
  let tests = data("TestResult");
  assert_eq!(tests.len(), 4);
  let diag = &events.last().unwrap()["data"]["rows"][0];
  assert_eq!(diag[0], 0.0);
  assert!(diag[1].as_f64().unwrap() > 0.0);
  for i in 2..4 {
    assert_eq!(tests[i]["df_residual"], if i == 2 { 5317 } else { 531 });
    let f = tests[i]["statistic"].as_f64().unwrap();
    assert!((diag[i].as_f64().unwrap() - f).abs() <= 1e-9 * f.abs());
  }
  let prepared = fs::read_to_string(dir.path().join("MOM2.csv")).unwrap();
  let rows = numeric_csv(&prepared);
  assert_eq!(rows.len(), 5320);
  for (i, r) in rows.iter().enumerate() {
    let x = |name: &str| r[name].unwrap();
    assert_eq!(r.len(), 17);
    assert_eq!(x("id"), (i / 10 + 1) as f64);
    assert_eq!(x("year"), (1979 + i % 10) as f64);
    assert_eq!(x("source_row"), (i + 1) as f64);
    assert_eq!((x("_est_behet"), x("_est_bebyols")), (1.0, 1.0));
    assert_eq!(x("lamdaregls"), 0.0);
    assert_eq!(x("lamdaremle"), diag[1].as_f64().unwrap());
    for key in ["lnhr", "lnwg"] {
      let mean = x(&format!("ave{key}"));
      assert_eq!(x(&format!("md{key}")), x(key) - mean);
      assert_eq!(x(&format!("reglsd{key}")), x(key));
      assert!((x(&format!("remled{key}")) - (x(key) - mean * x("lamdaremle"))).abs() < 1e-12);
    }
  }
  let other = TestDir::new();
  fs::write(other.path().join("MOM.csv"), &csv).unwrap();
  let text = run(&other, "manual_comparisons.td", false);
  assert!(text.status.success());
  let text = String::from_utf8(text.stdout).unwrap();
  assert!(
    text.contains("remlehet uses GLS theta") && text.contains("Centered auxiliary intercept")
  );
  for file in ["MOM.csv", "MOM2.csv", "panel_native_between.csv"] {
    assert_eq!(
      fs::read(dir.path().join(file)).unwrap(),
      fs::read(other.path().join(file)).unwrap()
    );
  }
}

#[test]
fn manual_panel_rejects_incomplete_keys_and_preserves_existing_mom2() {
  let csv = balanced_panel_summary_fixture();
  let dir = TestDir::new();
  let input = dir.path().join("MOM.csv");
  let prepared = dir.path().join("MOM2.csv");
  let between = dir.path().join("panel_native_between.csv");
  let short = csv.lines().take(5320).collect::<Vec<_>>().join("\n");
  fs::write(&input, &short).unwrap();
  assert!(!run(&dir, "manual_comparisons.td", true).status.success());
  assert!(!prepared.exists() && !between.exists());
  assert_eq!(fs::read_to_string(&input).unwrap(), short);
  fs::write(&input, &csv).unwrap();
  fs::write(&prepared, "owner").unwrap();
  assert!(!run(&dir, "manual_comparisons.td", true).status.success());
  assert_eq!(fs::read_to_string(&prepared).unwrap(), "owner");
  assert_eq!(fs::read_to_string(&input).unwrap(), csv);
  assert_eq!(fs::read_to_string(&between).unwrap().lines().count(), 533);
}

#[test]
fn manual_matrices_use_mean_rows_then_whole_people_with_fixed_weights() {
  let dir = TestDir::new();
  let csv = balanced_panel_summary_fixture();
  fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  let output = run(&dir, "manual_bootstrap_matrices.td", true);
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let e: Vec<Value> = String::from_utf8(output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let reports: Vec<_> = e
    .iter()
    .filter(|v| v["data"].get("coefficient_draws").is_some())
    .collect();
  assert_eq!(reports.len(), 4);
  let summary = &e[e.len() - 2]["data"]["rows"];
  let draws = fs::read_to_string(dir.path().join("panel_manual_bootstrap_draws.csv")).unwrap();
  let mut rows = draws.lines().skip(1);
  let matrix = fs::read_to_string(dir.path().join("panel_manual_bootstrap_matrices.csv")).unwrap();
  let mut entries = matrix.lines().skip(1);
  for (i, (name, key, index)) in [
    ("bebootse", "avelnwg", 0),
    ("febootse", "mdlnwg", 1),
    ("remlebootse", "remledlnwg", 3),
    ("reglsbootse", "reglsdlnwg", 2),
  ]
  .into_iter()
  .enumerate()
  {
    let r = &reports[index]["data"];
    let reps = if i == 0 { 200 } else { 500 };
    let n = if i == 0 { 532 } else { 5320 };
    assert_eq!(r["coefficient_draws"]["dataset"]["row_count"], reps * 2);
    assert_eq!(r["coefficients"][1]["name"], key);
    assert_eq!(r["replications"], reps);
    assert_eq!(r["observation_count"], n);
    assert_eq!(r["seed"], "10001");
    if i > 0 {
      assert_eq!(r["cluster_count"], 532);
      assert!(
        r["cluster_sizes"]
          .as_array()
          .unwrap()
          .iter()
          .all(|n| n == 10)
      );
    }
    let mut b = [Vec::new(), Vec::new()];
    for j in 1..=reps {
      let row = rows.next().unwrap().split(',').collect::<Vec<_>>();
      assert_eq!(
        &row[..5],
        &[
          (i + 1).to_string(),
          name.into(),
          j.to_string(),
          n.to_string(),
          key.into()
        ]
      );
      b[0].push(row[5].parse::<f64>().unwrap());
      b[1].push(row[6].parse::<f64>().unwrap());
    }
    let entry = entries.next().unwrap().split(',').collect::<Vec<_>>();
    assert_eq!((entry[0], entry[3]), (name, key));
    assert_eq!(summary[i][0], name);
    assert_eq!(summary[i][3], key);
    assert_eq!(summary[i][4], n);
    assert_eq!(summary[i][5], reps);
    for (j, values) in b.iter().enumerate() {
      let mean = values.iter().sum::<f64>() / values.len() as f64;
      let se =
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() - 1) as f64).sqrt();
      let reference = &r["coefficients"][1 - j];
      assert!((mean - reference["bootstrap_mean"].as_f64().unwrap()).abs() < 1e-10);
      assert!((se - reference["standard_error"].as_f64().unwrap()).abs() < 1e-10);
      assert!((se - summary[i][j + 1].as_f64().unwrap()).abs() < 1e-10);
      assert!((se - entry[j + 1].parse::<f64>().unwrap()).abs() < 1e-10);
    }
  }
  assert!(rows.next().is_none() && entries.next().is_none());
  assert_eq!(fs::read_to_string(dir.path().join("MOM.csv")).unwrap(), csv);
}

#[test]
fn compact_panel_uses_the_two_requested_axes_and_preserves_the_fit_basis() {
  let dir = TestDir::new();
  let csv = interleaved_mom();
  fs::write(dir.path().join("MOM.csv"), &csv).unwrap();
  let output = run(&dir, "compact_fits.td", true);
  assert!(
    output.status.success(),
    "{}",
    String::from_utf8_lossy(&output.stderr)
  );
  let events: Vec<Value> = std::str::from_utf8(&output.stdout)
    .unwrap()
    .lines()
    .map(|line| serde_json::from_str(line).unwrap())
    .collect();
  let tables: Vec<_> = events
    .iter()
    .filter_map(|event| {
      let data = &event["data"];
      data.get("coefficient_table").map(|_| data)
    })
    .collect();
  assert_eq!(tables.len(), 2);
  for (table, name) in tables.iter().zip(["model_terms", "sandwich_terms"]) {
    assert_eq!(table["coefficient_table"]["source"], name);
    assert_eq!(table["coefficient_table"]["row_count"], 12);
  }
  let compact = &events.last().unwrap()["data"]["rows"];
  let close = |value: &Value, target: &Value| {
    assert!(
      (value.as_f64().unwrap() - target.as_f64().unwrap()).abs() < 1e-10,
      "{value} {target}"
    );
  };
  for (i, name) in ["pols", "bextreg", "within", "fd", "gls", "ml"]
    .iter()
    .enumerate()
  {
    let m = &tables[0]["models"][i];
    let r = &tables[1]["models"][i];
    let row = &compact[i];
    assert_eq!(m["name"], *name);
    assert_eq!(row[0], *name);
    close(&row[1], &m["coefficients"][0]["value"]);
    close(&row[2], &m["coefficients"][1]["value"]);
    close(&row[2], &r["coefficients"][1]["value"]);
    close(&row[3], &r["coefficients"][1]["standard_error"]);
    close(&row[4], &m["coefficients"][1]["standard_error"]);
    let basis = match i {
      1 | 2 => &m["linear_panel_statistics"],
      4 | 5 => r,
      _ => m,
    };
    close(&row[5], &basis["r_squared"]);
    close(&row[6], &basis["root_mse"]);
    let ss = &basis["linear_sums_of_squares"];
    if i == 1 || i == 2 {
      close(&row[7], &basis["residual_sum_of_squares"]);
      close(&row[8], &basis["total_sum_of_squares"]);
    } else {
      close(&row[7], &ss["residual"]);
      close(&row[8], &ss["total"]);
    }
    for field in 9..=11 {
      assert_eq!(row[field].is_null(), i == 1 || i == 3);
    }
    assert_eq!(row[12], [5320, 532, 5320, 4788, 5320, 5320][i]);
    assert_eq!(m["observation_count"], if i == 3 { 4788 } else { 5320 });
  }
  assert_eq!(fs::read_to_string(dir.path().join("MOM.csv")).unwrap(), csv);
}

#[test]
fn compact_panel_stops_on_incomplete_or_nonunique_keys_before_any_refits() {
  let csv = interleaved_mom();
  let duplicate = csv.replacen(",532,1988,", ",531,1988,", 1);
  assert_ne!(csv, duplicate);
  for bad in [
    duplicate,
    csv.lines().take(5320).collect::<Vec<_>>().join("\n"),
  ] {
    let dir = TestDir::new();
    fs::write(dir.path().join("MOM.csv"), &bad).unwrap();
    let output = run(&dir, "compact.td", true);
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("EstimateTableResult"));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
  }
}

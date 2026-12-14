use std::{
  collections::BTreeMap,
  fmt::Write,
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};
use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
fn cells(line: &str) -> Vec<&str> {
  line.split(',').map(|v| v.trim_matches('"')).collect()
}
impl Fixture {
  fn new(case: &str) -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-heckman-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let mut csv = String::from("row,d,y,x,w,z,unused\n0,,0,0,0,0,NaN\n");
    for line in include_str!("../../tabdat-stats/tests/fixtures/heckman_data.csv")
      .lines()
      .skip(1)
    {
      let c = cells(line);
      if c[0] != case {
        continue;
      }
      writeln!(
        csv,
        "{},{},{},{},{},{},NaN",
        c[1],
        c[2],
        c[3],
        if c[2] == "0" { "" } else { c[4] },
        c[4],
        c[5]
      )
      .unwrap();
    }
    csv.push_str("361,1,,0,0,0,NaN\n362,1,0,,0,0,NaN\n363,0,,,,,NaN\n");
    fs::write(path.join("data.csv"), csv).unwrap();
    Self(path)
  }
  fn load(&self) -> Session {
    let mut s = Session::new();
    run(
      &mut s,
      &format!("use \"{}\"", self.0.join("data.csv").display()),
    );
    s
  }
}
impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}
fn run(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap()).unwrap()
}
fn fail(s: &mut Session, text: &str) -> RuntimeError {
  s.execute(parse_command(text).unwrap()).unwrap_err()
}
fn fit(s: &mut Session, constant: bool) -> Box<tabdat_stats::HeckmanTwoStepResult> {
  let text = format!(
    "heckman y x, selectdep(d) select(w z) twostep{}",
    if constant { "" } else { " noconstant" }
  );
  let ExecutionResult::HeckmanTwoStep(f) = run(s, &text) else {
    panic!()
  };
  f
}
fn rows(s: &mut Session) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Head(h) = run(s, "head 1000") else {
    panic!()
  };
  h.rows
}
fn unchanged(s: &mut Session, before: &[Vec<CellValue>]) {
  assert_eq!(format!("{before:?}"), format!("{:?}", rows(s)));
}
fn number(c: &CellValue) -> f64 {
  let CellValue::Float(v) = c else {
    panic!("not DOUBLE: {c:?}")
  };
  *v
}
fn close(a: f64, b: f64) {
  assert!(
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-9 + 1e-8 * b.abs(),
    "{a:.16e}!={b:.16e}"
  );
}
fn reference(case: &str) -> BTreeMap<(String, usize, usize), f64> {
  include_str!("../../tabdat-stats/tests/fixtures/heckman_reference.csv")
    .lines()
    .skip(1)
    .filter_map(|line| {
      let c = cells(line);
      (c[0] == case).then(|| {
        (
          (c[1].into(), c[2].parse().unwrap(), c[3].parse().unwrap()),
          c[4].parse().unwrap(),
        )
      })
    })
    .collect()
}

#[test]
fn two_stage_r_reference_covariances_and_asymmetric_missingness_preserve_exact_samples() {
  for case in ["exclusion", "no_constant"] {
    let fixture = Fixture::new(case);
    let mut s = fixture.load();
    run(&mut s, "label variable x \"outcome regressor\"");
    let before = s.state();
    let data = rows(&mut s);
    let f = fit(&mut s, case == "exclusion");
    let r = reference(case);
    assert_eq!(f.selection.observation_count, 360);
    assert_eq!(
      f.selection.sample.as_ref().unwrap().retained_indices,
      (1..=360).collect::<Vec<_>>()
    );
    assert_eq!(f.selection.sample.as_ref().unwrap().total_observations, 364);
    assert_eq!(f.selection.sample.as_ref().unwrap().dropped_observations, 4);
    let selected: Vec<usize> = include_str!("../../tabdat-stats/tests/fixtures/heckman_data.csv")
      .lines()
      .skip(1)
      .filter_map(|line| {
        let c = cells(line);
        (c[0] == case && c[2] == "1").then(|| c[1].parse().unwrap())
      })
      .collect();
    assert_eq!(f.sample.as_ref().unwrap().retained_indices, selected);
    assert_eq!(f.selected_count, selected.len());
    for (stage, coefs, covariance) in [
      (
        "selection",
        &f.selection.coefficients,
        &f.selection.covariance,
      ),
      ("outcome", &f.coefficients, &f.covariance),
    ] {
      for (i, c) in coefs.iter().enumerate() {
        for (name, value) in [
          ("value", c.value),
          ("standard_error", c.standard_error),
          ("statistic", c.statistic),
          ("confidence_lower", c.confidence_lower),
          ("confidence_upper", c.confidence_upper),
        ] {
          close(value, r[&(format!("{stage}_{name}"), i + 1, 0)]);
        }
        let p = r[&(format!("{stage}_p_value"), i + 1, 0)];
        assert!(c.p_value > 0.0 && (c.p_value - p).abs() <= 1e-8 * p);
        for (j, v) in covariance[i].iter().enumerate() {
          close(*v, r[&(format!("{stage}_covariance"), i + 1, j + 1)]);
        }
      }
    }
    close(f.sigma, r[&("sigma".into(), 0, 0)]);
    close(f.rho, r[&("rho".into(), 0, 0)]);
    assert_eq!(s.state().active_dataset, before.active_dataset);
    assert_eq!(s.state().labels, before.labels);
    unchanged(&mut s, &data);
    assert!(matches!(
      s.state().estimation,
      Some(EstimationState::HeckmanTwoStepFit(_))
    ));
    assert_eq!(
      s.state().estimation.unwrap().family(),
      EstimationFamily::Heckman
    );
  }
}

#[test]
fn five_current_projections_ignore_outcomes_require_only_relevant_equations_and_retain_owned_fit() {
  let fixture = Fixture::new("exclusion");
  let mut s = fixture.load();
  let f = fit(&mut s, true);
  run(&mut s, "label variable x \"outcome regressor\"");
  let owned = s.state().estimation;
  let labels = s.state().labels;
  for (kind, target) in [
    ("xb", "latent"),
    ("pr", "prob"),
    ("mills", "imr"),
    ("ycond", "conditional"),
    ("yexpected", "contribution"),
  ] {
    run(&mut s, &format!("predict {target}, {kind}"));
    assert_eq!(s.state().estimation, owned);
    assert_eq!(s.state().labels, labels);
  }
  let data = rows(&mut s);
  assert_eq!(data.len(), 364);
  for line in include_str!("../../tabdat-stats/tests/fixtures/heckman_predictions.csv")
    .lines()
    .skip(1)
  {
    let c = cells(line);
    if c[0] != "exclusion" {
      continue;
    }
    let i = c[1].parse::<usize>().unwrap();
    for j in 0..5 {
      if matches!(j, 0 | 3 | 4) && data[i][3] == CellValue::Null {
        assert_eq!(data[i][7 + j], CellValue::Null);
      } else {
        close(number(&data[i][7 + j]), c[2 + j].parse().unwrap());
      }
    }
  }
  run(&mut s, "replace w = w + 0.3");
  run(&mut s, "drop y d x");
  run(&mut s, "predict fresh, pr");
  assert_eq!(s.state().estimation, owned);
  let changed = rows(&mut s);
  // Remaining columns: row,w,z,unused, five predictions,fresh.
  for row in changed.iter().skip(1).take(360) {
    let z = [number(&row[1]), number(&row[2])];
    let expected =
      tabdat_stats::heckman_predict_row(&f, &[], &z, tabdat_stats::HeckmanPredictionKind::Pr)
        .unwrap();
    close(number(row.last().unwrap()), expected);
  }
  let before = s.state();
  let data = rows(&mut s);
  assert!(matches!(
    fail(&mut s, "predict absent, ycond"),
    RuntimeError::PredictUnknownVariable { .. }
  ));
  assert_eq!(s.state(), before);
  unchanged(&mut s, &data);
}

#[test]
fn bare_heckman_fits_joint_ml_and_explicit_twostep_remains_distinct() {
  let fixture = Fixture::new("exclusion");
  let mut session = fixture.load();
  let data = rows(&mut session);
  let ExecutionResult::HeckmanMl(ml) = run(&mut session, "heckman y x, selectdep(d) select(w z)")
  else {
    panic!("bare heckman must select maximum likelihood")
  };
  assert_eq!(ml.observation_count, 360);
  assert_eq!(ml.selected_count, 156);
  assert_eq!(ml.unselected_count, 204);
  assert!(ml.independence_lr_chi_square > 0.0);
  assert!(ml.log_likelihood > ml.independent_log_likelihood);
  assert_eq!(ml.covariance.len(), ml.covariance_parameter_names.len());
  assert_eq!(
    session.state().estimation,
    Some(EstimationState::HeckmanMlFit(ml.clone()))
  );
  assert_eq!(
    session.state().estimation.unwrap().family(),
    EstimationFamily::Heckman
  );
  unchanged(&mut session, &data);
  let owned = session.state().estimation;
  for (kind, target) in [
    ("xb", "ml_latent"),
    ("pr", "ml_probability"),
    ("mills", "ml_mills"),
    ("ycond", "ml_conditional"),
    ("yexpected", "ml_contribution"),
  ] {
    run(&mut session, &format!("predict {target}, {kind}"));
    assert_eq!(session.state().estimation, owned);
  }
  let predicted = rows(&mut session);
  assert_eq!(predicted.len(), data.len());
  for (before, after) in data.iter().zip(&predicted) {
    assert_eq!(format!("{:?}", &before[..7]), format!("{:?}", &after[..7]));
  }
  assert_eq!(
    session.state().active_dataset.as_ref().unwrap().row_count,
    data.len() as u64
  );
  assert!(matches!(
    run(
      &mut session,
      "heckman y x, selectdep(d) select(w z) twostep"
    ),
    ExecutionResult::HeckmanTwoStep(_)
  ));
}

#[test]
fn failed_default_ml_clears_stale_state_without_mutating_data_or_labels() {
  let fixture = Fixture::new("exclusion");
  let mut session = fixture.load();
  run(&mut session, "heckman y x, selectdep(d) select(w z)");
  run(&mut session, "replace d = 2");
  let before = session.state();
  let data = rows(&mut session);
  assert!(matches!(
    fail(&mut session, "heckman y x, selectdep(d) select(w z)"),
    RuntimeError::HeckmanFailed(_)
  ));
  assert!(session.state().estimation.is_none());
  assert_eq!(session.state().active_dataset, before.active_dataset);
  assert_eq!(session.state().labels, before.labels);
  unchanged(&mut session, &data);
}

#[test]
fn unsupported_new_fit_clears_stale_state_without_mutating_data_or_labels() {
  let fixture = Fixture::new("exclusion");
  for command in [
    "heckman y x, selectdep(d) select(w z) twostep robust",
    "heckman y x, selectdep(d) select(w z) twostep cluster(row)",
  ] {
    let mut s = fixture.load();
    fit(&mut s, true);
    run(&mut s, "label variable x \"preserve me\"");
    let before = s.state();
    let data = rows(&mut s);
    assert!(matches!(
      fail(&mut s, command),
      RuntimeError::HeckmanFailed(_)
    ));
    assert!(s.state().estimation.is_none());
    assert_eq!(s.state().active_dataset, before.active_dataset);
    assert_eq!(s.state().labels, before.labels);
    unchanged(&mut s, &data);
  }
  let mut s = fixture.load();
  fit(&mut s, true);
  run(&mut s, "replace d = 2");
  let before = s.state();
  let data = rows(&mut s);
  assert!(
    fail(&mut s, "heckman y x, selectdep(d) select(w z) twostep")
      .to_string()
      .contains("exactly0 or1")
  );
  assert!(s.state().estimation.is_none());
  assert_eq!(s.state().active_dataset, before.active_dataset);
  unchanged(&mut s, &data);
}

#[test]
fn exact_decimal_selection_codes_are_checked_before_float_rounding() {
  let fixture = Fixture::new("exclusion");
  for (value, valid) in [
    ("1", true),
    ("1.000000000000000001", false),
    ("0.999999999999999999", false),
  ] {
    let mut s = fixture.load();
    run(
      &mut s,
      &format!(
        "sql \"\"\"SELECT row,CASE WHEN d=1 THEN CAST('{value}' AS DECIMAL(38,18)) ELSE CAST(d AS DECIMAL(38,18)) END AS d,y,x,w,z,unused FROM active\"\"\" into coded"
      ),
    );
    let before = s.state();
    let data = rows(&mut s);
    let result = s.execute(parse_command("heckman y x, selectdep(d) select(w z) twostep").unwrap());
    assert_eq!(result.is_ok(), valid, "{value}: {result:?}");
    if !valid {
      assert!(s.state().estimation.is_none());
    }
    assert_eq!(s.state().active_dataset, before.active_dataset);
    unchanged(&mut s, &data);
  }
}

#[test]
fn prediction_failures_are_atomic_and_preserve_owned_fit_and_labels() {
  let fixture = Fixture::new("exclusion");
  let mut s = fixture.load();
  fit(&mut s, true);
  run(&mut s, "label variable z \"selection regressor\"");
  for command in [
    "predict x, pr",
    "predict invalid, residuals",
    "predict invalid, posterior_predictive std",
    "predict invalid, posterior_predictive interval",
    "predict invalid, n",
    "predict invalid, mean",
    "estat margins",
  ] {
    let before = s.state();
    let data = rows(&mut s);
    fail(&mut s, command);
    assert_eq!(s.state(), before);
    unchanged(&mut s, &data);
  }
  // Raw API requests must also reject auxiliary point-inference options;
  // the CLI parser rejects several combinations before execution.
  for mode in 0..4 {
    let tabdat_domain::Command::Predict { mut command } =
      parse_command("predict invalid, pr").unwrap()
    else {
      panic!()
    };
    match mode {
      0 => command.std = true,
      1 => command.interval = true,
      2 => command.level = "90".into(),
      _ => command.saving = Some(fixture.0.join("not-written.csv").display().to_string()),
    }
    let before = s.state();
    let data = rows(&mut s);
    assert!(matches!(
      s.execute(tabdat_domain::Command::Predict { command }),
      Err(RuntimeError::HeckmanFailed(_))
    ));
    assert_eq!(s.state(), before);
    unchanged(&mut s, &data);
    assert!(!fixture.0.join("not-written.csv").exists());
  }
  run(&mut s, "replace z = -1000000");
  let before = s.state();
  let data = rows(&mut s);
  assert!(matches!(
    fail(&mut s, "predict invalid, mills"),
    RuntimeError::HeckmanFailed(_)
  ));
  assert_eq!(s.state(), before);
  unchanged(&mut s, &data);
  run(&mut s, "predict zero, pr");
  assert_eq!(s.state().estimation, before.estimation);
}

#[test]
fn two_step_reports_preserve_distinct_samples_inference_and_selection_equation() {
  for case in ["exclusion", "no_constant"] {
    let fixture = Fixture::new(case);
    let mut s = fixture.load();
    let f = fit(&mut s, case == "exclusion");
    let before = s.state();
    run(&mut s, "estimates store selected");
    let mut after = s.state();
    after.stored_estimates.clear();
    assert_eq!(before, after);
    let ExecutionResult::EstimateTable(table) = run(&mut s, "estimates table selected") else {
      panic!("table")
    };
    let r = &table.models[0];
    assert_eq!(r.observation_count, 360);
    assert_eq!(r.include_intercept, case == "exclusion");
    assert_eq!(r.sample, *f.selection.sample.as_ref().unwrap());
    assert_eq!(r.covariance_matrix, f.covariance);
    assert_eq!(r.coefficients.last().unwrap().name, "mills_coefficient");
    assert!(r.log_likelihood.is_none() && r.inference_degrees_of_freedom.is_none());
    let Some(tabdat_domain::LimitedOutcomeDetails::HeckmanTwoStep(detail)) = &r.limited_outcome
    else {
      panic!("two-step")
    };
    assert_eq!(detail.selection_predictors, ["w", "z"]);
    assert_eq!(detail.selection_coefficients, f.selection.coefficients);
    assert_eq!(detail.selection_covariance_matrix, f.selection.covariance);
    assert_eq!(detail.selected_sample, *f.sample.as_ref().unwrap());
    assert_eq!(detail.selected_count, f.selected_count);
    assert_eq!(
      detail.excluded_selection_predictors,
      f.excluded_selection_predictors
    );
    assert_eq!(detail.rho, f.rho);
    assert_eq!(detail.sigma, f.sigma);
    let serialized = serde_json::to_value(r).unwrap();
    assert_eq!(serialized["limited_outcome"]["method"], "heckman_two_step");
    assert_eq!(
      serde_json::from_value::<tabdat_domain::EstimateSnapshot>(serialized).unwrap(),
      *r
    );
    run(&mut s, "predict mills_saved, mills");
    let before = s.state();
    fail(&mut s, "estimates store selected");
    fail(&mut s, "estimates store wrong, covariance(sandwich)");
    assert_eq!(s.state(), before);
    fail(
      &mut s,
      "heckman y x, selectdep(d) select(w z) twostep robust",
    );
    fail(&mut s, "estimates store stale");
    let ExecutionResult::EstimateTable(saved) = run(&mut s, "estimates table selected") else {
      panic!("table")
    };
    assert_eq!(saved, table);
  }
}

#[test]
fn selection_terms_count_separately_toward_the_comparison_union_bound() {
  let fixture = Fixture::new("exclusion");
  let mut s = fixture.load();
  fit(&mut s, true);
  run(&mut s, "estimates store first");
  run(&mut s, "heckman y x, selectdep(d) select(w z)");
  run(&mut s, "estimates store full_ml");
  let cols: Vec<_> = (0..59).map(|i| format!("c{i}")).collect();
  let mut csv = format!("out,{}\n", cols.join(","));
  for i in 0..70 {
    let values: Vec<_> = (0..59).map(|j| if i == j { "1" } else { "0" }).collect();
    csv.push_str(&format!("{},{}\n", i % 7 + 1, values.join(",")));
  }
  let path = fixture.0.join("wide.csv");
  fs::write(&path, csv).unwrap();
  run(&mut s, &format!("use \"{}\"", path.display()));
  for (n, label) in [(58, "exact"), (59, "over")] {
    run(
      &mut s,
      &format!("regress out {}, noconstant", cols[..n].join(" ")),
    );
    run(&mut s, &format!("estimates store {label}"));
  }
  let before = s.state();
  assert!(
    fail(&mut s, "estimates table over first")
      .to_string()
      .contains("64 coefficients")
  );
  // 58 distinct OLS terms, two outcome terms, three selection terms
  // and both transformed ML coordinates exceed the limit by one.
  assert!(
    fail(&mut s, "estimates table exact full_ml, criteria")
      .to_string()
      .contains("64 coefficients")
  );
  let ExecutionResult::EstimateTable(table) = run(&mut s, "estimates table exact first") else {
    panic!("table")
  };
  assert_eq!(table.parameter_names.len(), 61);
  assert_eq!(
    tabdat_domain::EstimateSnapshot::selection_names(&table.models),
    ["intercept", "w", "z"]
  );
  assert_eq!(s.state(), before);
}

#[test]
fn joint_ml_snapshot_and_selection_criteria_keep_equations_samples_and_dependence() {
  for case in ["exclusion", "no_constant"] {
    let fixture = Fixture::new(case);
    let mut s = fixture.load();
    let intercept = case == "exclusion";
    fit(&mut s, intercept);
    run(&mut s, "estimates store step");
    let command = if intercept {
      "heckman y x, selectdep(d) select(w z)"
    } else {
      "heckman y x, selectdep(d) select(w z) noconstant"
    };
    let ExecutionResult::HeckmanMl(ml) = run(&mut s, command) else {
      panic!()
    };
    let before = s.state();
    run(&mut s, "estimates store joint");
    let mut after = s.state();
    after.stored_estimates.remove("joint").unwrap();
    assert_eq!(before, after);
    let before = s.state();
    let ExecutionResult::EstimateTable(plain) = run(&mut s, "estimates table step joint") else {
      panic!()
    };
    assert!(
      serde_json::to_value(&plain)
        .unwrap()
        .get("criteria")
        .is_none()
    );
    let ExecutionResult::EstimateTable(table) = run(&mut s, "estimates table step joint, criteria")
    else {
      panic!()
    };
    assert_eq!(s.state(), before);
    assert_eq!(plain.models, table.models);
    let saved = &table.models[1];
    assert_eq!(saved.sample, *ml.selection_sample.as_ref().unwrap());
    assert_eq!(
      saved.covariance_parameter_names,
      ml.covariance_parameter_names
    );
    assert_eq!(saved.covariance_matrix, ml.covariance);
    assert_eq!(saved.log_likelihood, Some(ml.log_likelihood));
    assert_eq!(saved.reference_distribution, "asymptotic_standard_normal");
    let detail = saved.joint_selection().unwrap();
    assert_eq!(
      detail.stage.selected_sample,
      *ml.outcome_sample.as_ref().unwrap()
    );
    assert_eq!(
      detail.stage.selection_coefficients,
      ml.selection_coefficients
    );
    assert!(detail.stage.selection_log_likelihood.is_none());
    assert_eq!(detail.ancillary_coefficients, ml.ancillary_coefficients);
    assert_eq!(
      detail.independence_lr_chi_square,
      ml.independence_lr_chi_square
    );
    assert_eq!(detail.independence_lr_p_value, ml.independence_lr_p_value);
    assert_eq!(detail.lambda_standard_error, ml.lambda_standard_error);
    assert_eq!(detail.stage.sigma, ml.sigma);
    assert_eq!(detail.stage.rho, ml.rho);
    let offset = ml.outcome_coefficients.len();
    for (i, row) in detail.stage.selection_covariance_matrix.iter().enumerate() {
      assert_eq!(
        row,
        &ml.covariance[i + offset][offset..offset + ml.selection_coefficients.len()]
      );
    }
    let v = serde_json::to_value(&table).unwrap();
    assert_eq!(v["models"][1]["limited_outcome"]["method"], "heckman_ml");
    assert_eq!(
      serde_json::from_value::<tabdat_domain::EstimateTableResult>(v).unwrap(),
      table
    );
    let c = table.criteria.as_ref().unwrap();
    let k = if intercept { 7 } else { 5 };
    assert_eq!(c[0].parameter_count, k - 1);
    assert_eq!(c[1].parameter_count, k);
    assert!(c[0].aic.is_none() && c[0].bic.is_none());
    close(c[1].aic.unwrap(), 2.0 * k as f64 - 2.0 * ml.log_likelihood);
    close(
      c[1].bic.unwrap(),
      360_f64.ln() * k as f64 - 2.0 * ml.log_likelihood,
    );
    run(&mut s, "predict current, pr");
    let before = s.state();
    fail(&mut s, "estimates store duplicate, covariance(working)");
    assert_eq!(s.state(), before);
    run(&mut s, "sort row");
    assert_eq!(
      run(&mut s, "estimates table step joint, criteria"),
      ExecutionResult::EstimateTable(table)
    );
  }
}

#[test]
fn original_scale_predictions_are_current_row_point_estimates_for_both_heckman_fits() {
  for method in ["", " twostep"] {
    let fixture = Fixture::new("exclusion");
    let mut s = fixture.load();
    let sigma = match run(
      &mut s,
      &format!("heckman y x, selectdep(d) select(w z){method}"),
    ) {
      ExecutionResult::HeckmanMl(r) => r.sigma,
      ExecutionResult::HeckmanTwoStep(r) => r.sigma,
      _ => panic!(),
    };
    let owned = s.state().estimation;
    run(&mut s, "drop y d");
    run(&mut s, "label variable x \"log outcome input\"");
    let labels = s.state().labels;
    for command in [
      "predict p, pr",
      "predict positive, expcond",
      "predict overall, expall",
    ] {
      run(&mut s, command);
      assert_eq!(s.state().estimation, owned);
      assert_eq!(s.state().labels, labels);
    }
    let data = rows(&mut s);
    for row in &data {
      if [1, 2, 3].into_iter().any(|j| row[j] == CellValue::Null) {
        assert_eq!(row[6], CellValue::Null);
        assert_eq!(row[7], CellValue::Null);
      } else {
        let positive = number(&row[6]);
        assert!(positive > 0.0);
        assert!((number(&row[7]) / (number(&row[5]) * positive) - 1.0).abs() < 1e-12);
      }
    }
    run(&mut s, "replace x = 1000000");
    let before = s.state();
    let prior = rows(&mut s);
    for command in ["predict overflow, expall", "predict overflow, expcond"] {
      assert!(matches!(
        fail(&mut s, command),
        RuntimeError::HeckmanFailed(_)
      ));
      assert_eq!(s.state(), before);
      unchanged(&mut s, &prior);
    }
    run(&mut s, "drop x w z");
    run(&mut s, "predict scale, sigma");
    assert_eq!(s.state().estimation, owned);
    for row in rows(&mut s) {
      assert_eq!(number(row.last().unwrap()), sigma);
    }
    let before = s.state();
    for command in [
      "predict missing, expall",
      "predict missing, expcond",
      "predict scale, sigma",
    ] {
      fail(&mut s, command);
      assert_eq!(before, s.state());
    }
  }
}

#[test]
fn selection_level_predictions_never_use_a_different_model_family() {
  let fixture = Fixture::new("exclusion");
  let mut s = fixture.load();
  run(&mut s, "regress y x");
  let before = s.state();
  for kind in ["expall", "expcond", "sigma"] {
    assert!(matches!(
      fail(&mut s, &format!("predict bad, {kind}")),
      RuntimeError::HeckmanFailed(_)
    ));
    assert_eq!(before, s.state());
  }
}

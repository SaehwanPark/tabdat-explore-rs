use std::{
  fs,
  path::PathBuf,
  sync::atomic::{AtomicU64, Ordering},
};
use tabdat_domain::{CellValue, EstimationState, ExecutionResult, RandomEffectsState};
use tabdat_language::parse_command;
use tabdat_runtime::Session;
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
  fn new() -> Self {
    let path = std::env::temp_dir().join(format!(
      "tabdat-re-{}-{}",
      std::process::id(),
      NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).unwrap();
    let mut csv = String::from("id,year,y,x\n");
    for t in (0..4).rev() {
      for id in (1..=7).rev() {
        let x = 0.3 * f64::from(id) + 0.2 * f64::from(t) + 0.07 * f64::from((id * t + 2) % 5);
        let y = 1.0 + 0.4 * f64::from(id) + 0.7 * x + 0.11 * f64::from((id * t + 3) % 7);
        // Exclude one row per usable unit and all rows from unit seven.
        let y = if id == 7 || t == 3 {
          String::new()
        } else {
          y.to_string()
        };
        csv.push_str(&format!("{id},{},{y},{x}\n", 1979 + t));
      }
    }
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
  s.execute(parse_command(text).unwrap())
    .unwrap_or_else(|e| panic!("{text}: {e}"))
}
fn rows(s: &mut Session, query: &str) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Table(t) = run(s, &format!("sql \"\"\"{query}\"\"\"")) else {
    panic!("wrong result")
  };
  t.rows
}
fn number(c: &CellValue) -> Option<f64> {
  match c {
    CellValue::Float(v) => Some(*v),
    CellValue::SignedInteger(v) => Some(*v as f64),
    CellValue::UnsignedInteger(v) => Some(*v as f64),
    CellValue::Null => None,
    _ => panic!("{c:?}"),
  }
}
fn fit(s: &mut Session) -> RandomEffectsState {
  let ExecutionResult::RandomEffects(r) = run(s, "xtreg y x, re id(id) time(year)") else {
    panic!("wrong result")
  };
  *r
}

const HT: &str = "xtreg y x education, ht id(id) time(year) correlated(education)";

#[test]
fn hausman_taylor_retains_balanced_joint_sample_and_predicts_population_values() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "generate education = id * id");
  let signature = run(&mut session, "datasignature");
  let ExecutionResult::HausmanTaylor(model) = run(&mut session, HT) else {
    panic!("expected Hausman–Taylor");
  };
  assert_eq!(run(&mut session, "datasignature"), signature);
  let fit = &model.fit;
  assert_eq!(
    (fit.group_count, fit.group_size, fit.residual_df),
    (6, 3, 15)
  );
  assert_eq!(
    fit.sample.retained_indices,
    (7..28).filter(|i| i % 7 != 0).collect::<Vec<_>>()
  );
  assert!(fit.predictor_roles[0].varies_within_unit);
  assert!(!fit.predictor_roles[0].correlated_with_unit_effect);
  assert!(!fit.predictor_roles[1].varies_within_unit);
  assert!(fit.predictor_roles[1].correlated_with_unit_effect);
  assert_eq!(fit.instrument_names, ["intercept", "within:x", "mean:x"]);
  assert!(fit.overidentification.is_none());
  let error = session
    .execute(parse_command("estat overid").unwrap())
    .unwrap_err();
  assert!(error.to_string().contains("needs excess instruments"));
  run(&mut session, "predict panel_xb, xb");
  run(&mut session, "predict panel_error, residuals");
  for (index, row) in rows(&mut session, "SELECT y, panel_xb, panel_error FROM active")
    .iter()
    .enumerate()
  {
    if let Ok(retained) = fit.sample.retained_indices.binary_search(&index) {
      assert!((number(&row[1]).unwrap() - fit.fitted_level[retained]).abs() < 1e-12);
      assert!((number(&row[2]).unwrap() - fit.residual_level[retained]).abs() < 1e-12);
    } else {
      assert!(number(&row[1]).is_some());
      assert_eq!(row[2], CellValue::Null);
    }
  }
  assert_eq!(
    session.state().estimation,
    Some(EstimationState::HausmanTaylor(model))
  );
}

#[test]
fn hausman_taylor_checks_period_support_and_identification_without_mutating_data() {
  let fixture = Fixture::new();
  let mut session = fixture.load();
  run(&mut session, "generate education = id * id");
  run(&mut session, HT);
  let signature = run(&mut session, "datasignature");
  let underidentified = HT.replace("correlated(education)", "correlated(x education)");
  let error = session
    .execute(parse_command(&underidentified).unwrap())
    .unwrap_err();
  assert!(
    error
      .to_string()
      .contains("requires a time-varying uncorrelated predictor")
  );
  assert!(session.state().estimation.is_none());
  assert_eq!(run(&mut session, "datasignature"), signature);
  run(&mut session, HT);
  run(&mut session, "replace year = year + id");
  let shifted_signature = run(&mut session, "datasignature");
  let error = session.execute(parse_command(HT).unwrap()).unwrap_err();
  assert!(
    error
      .to_string()
      .contains("requires identical retained periods")
  );
  assert!(session.state().estimation.is_none());
  assert_eq!(run(&mut session, "datasignature"), shifted_signature);
}

#[test]
fn joint_sample_balanced_counts_predictions_and_retained_state_are_explicit() {
  let f = Fixture::new();
  let mut s = f.load();
  let data = rows(&mut s, "SELECT * FROM active");
  let r = fit(&mut s);
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  let sample = r.result.gls.sample.as_ref().unwrap();
  assert_eq!(sample.total_observations, 28);
  assert_eq!(sample.dropped_observations, 10);
  assert_eq!(
    sample.retained_indices,
    (7..28).filter(|i| i % 7 != 0).collect::<Vec<_>>()
  );
  assert_eq!(r.result.group_count, 6);
  assert_eq!(r.result.group_size, 3);
  assert_eq!(r.result.gls.fit_statistics.degrees_of_freedom, 16);
  run(&mut s, "predict xb");
  run(&mut s, "predict residual, residuals");
  let b = &r.result.gls.coefficients;
  for row in rows(&mut s, "SELECT y,x,xb,residual FROM active") {
    let expected = b[0].value + b[1].value * number(&row[1]).unwrap();
    assert!((number(&row[2]).unwrap() - expected).abs() < 1e-12);
    if let Some(y) = number(&row[0]) {
      assert!((number(&row[3]).unwrap() - (y - expected)).abs() < 1e-12);
    } else {
      assert_eq!(row[3], CellValue::Null);
    }
  }
  run(&mut s, "replace x = x + 1");
  run(&mut s, "drop id year");
  run(&mut s, "predict current, xb");
  for row in rows(&mut s, "SELECT xb,current FROM active") {
    assert!((number(&row[1]).unwrap() - number(&row[0]).unwrap() - b[1].value).abs() < 1e-12);
  }
  let Some(EstimationState::RandomEffects(retained)) = s.state().estimation else {
    panic!("lost fit")
  };
  assert_eq!(*retained, r);
}

#[test]
fn prediction_and_restriction_failures_are_atomic_and_new_fit_failures_clear_only_fit() {
  let f = Fixture::new();
  let mut s = f.load();
  fit(&mut s);
  for text in [
    "predict y, xb",
    "predict x, xbu",
    "predict id, u",
    "predict year, e",
    "predict y, theta",
    "predict bad, pr",
    "predict bad, posterior_predictive interval",
    "lincom x - x",
    "test x x",
  ] {
    let before = s.state();
    let data = rows(&mut s, "SELECT * FROM active");
    assert!(s.execute(parse_command(text).unwrap()).is_err(), "{text}");
    assert_eq!(s.state(), before);
    assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  }
  let before = s.state();
  assert!(parse_command("xtreg y x, re id(id)").is_err());
  assert_eq!(s.state(), before);
  for options in ["cluster(year)", "cluster(unknown)"] {
    fit(&mut s);
    let mut expected = s.state();
    expected.estimation = None;
    let data = rows(&mut s, "SELECT * FROM active");
    assert!(
      s.execute(parse_command(&format!("xtreg y x, re id(id) time(year) {options}")).unwrap())
        .is_err()
    );
    assert_eq!(s.state(), expected);
    assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  }
  fit(&mut s);
  run(&mut s, "replace x = NULL");
  run(&mut s, "predict nulls, xb");
  assert!(
    rows(&mut s, "SELECT nulls FROM active")
      .iter()
      .all(|r| r[0] == CellValue::Null)
  );
}

#[test]
fn raw_key_errors_and_unbalanced_retained_samples_stop_without_mutating_data() {
  for change in [
    "replace year = year + 0.5",
    "replace year = 1979",
    "replace id = NULL",
    "replace y = NULL if id == 1",
  ] {
    let f = Fixture::new();
    let mut s = f.load();
    fit(&mut s);
    run(&mut s, change);
    // Removing every case of one unit is allowed if the remaining units balance.
    if change == "replace y = NULL if id == 1" {
      let r = fit(&mut s);
      assert_eq!(r.result.group_count, 5);
      continue;
    }
    let data = rows(&mut s, "SELECT * FROM active");
    assert!(
      s.execute(parse_command("xtreg y x, re id(id) time(year)").unwrap())
        .is_err()
    );
    assert!(s.state().estimation.is_none());
    assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  }
  let f = Fixture::new();
  let mut s = f.load();
  fit(&mut s);
  run(
    &mut s,
    "sql \"\"\"SELECT * FROM active WHERE NOT (id=1 AND year=1979)\"\"\" into unbalanced",
  );
  let data = rows(&mut s, "SELECT * FROM active");
  let r = fit(&mut s);
  assert_eq!(r.result.group_size, 0);
  assert_eq!(r.result.group_size_range(), Some((2, 3)));
  assert_eq!(r.result.group_count, 6);
  assert_eq!(
    r.result.gls.sample.as_ref().unwrap().retained_indices.len(),
    17
  );
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
}

#[test]
fn unbalanced_gls_cluster_predictions_and_failed_refits_preserve_the_data_contract() {
  let f = Fixture::new();
  let mut s = f.load();
  run(
    &mut s,
    "sql \"\"\"SELECT * FROM active WHERE NOT (id=1 AND year=1979)\"\"\" into unequal",
  );
  let original = rows(&mut s, "SELECT * FROM active");
  let classical = fit(&mut s);
  assert_eq!(classical.result.group_size_range(), Some((2, 3)));
  assert_eq!(
    classical.result.theta_range().unwrap().0,
    classical.result.theta
  );
  assert_eq!(rows(&mut s, "SELECT * FROM active"), original);
  run(&mut s, "predict fitted, xb");
  run(&mut s, "predict residual, residuals");
  let beta = &classical.result.gls.coefficients;
  for row in rows(&mut s, "SELECT y,x,fitted,residual FROM active") {
    let fitted = beta[0].value + beta[1].value * number(&row[1]).unwrap();
    assert!((number(&row[2]).unwrap() - fitted).abs() < 1e-12);
    if let Some(y) = number(&row[0]) {
      assert!((number(&row[3]).unwrap() - (y - fitted)).abs() < 1e-12);
    } else {
      assert_eq!(row[3], CellValue::Null);
    }
  }
  let before = s.state();
  let data = rows(&mut s, "SELECT * FROM active");
  assert!(s.execute(parse_command("predict x, xb").unwrap()).is_err());
  assert_eq!(s.state(), before);
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);

  let ExecutionResult::RandomEffects(cluster) =
    run(&mut s, "xtreg y x, re id(id) time(year) cluster(id)")
  else {
    panic!("wrong result")
  };
  let ExecutionResult::RandomEffects(robust) =
    run(&mut s, "xtreg y x, re id(id) time(year) robust")
  else {
    panic!("wrong result")
  };
  assert_eq!(cluster, robust);
  assert_eq!(cluster.result.group_size_range(), Some((2, 3)));
  assert_eq!(
    cluster.result.sigma_e_squared,
    classical.result.sigma_e_squared
  );
  assert_eq!(
    cluster.result.sigma_u_squared,
    classical.result.sigma_u_squared
  );
  assert_eq!(
    cluster.result.gls.coefficients[1].value,
    classical.result.gls.coefficients[1].value
  );
  assert_ne!(
    cluster.result.gls.covariance.matrix,
    classical.result.gls.covariance.matrix
  );

  run(&mut s, "replace y = NULL");
  let data = rows(&mut s, "SELECT * FROM active");
  assert!(
    s.execute(parse_command("xtreg y x, re id(id) time(year)").unwrap())
      .is_err()
  );
  assert!(s.state().estimation.is_none());
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
}

#[test]
fn robust_alias_equals_unit_clustering_with_unchanged_sample_and_predictions() {
  let f = Fixture::new();
  let mut s = f.load();
  let classical = fit(&mut s);
  let ExecutionResult::RandomEffects(cluster) =
    run(&mut s, "xtreg y x, re id(id) time(year) cluster(id)")
  else {
    panic!("wrong result")
  };
  run(&mut s, "predict cluster_xb, xb");
  let ExecutionResult::RandomEffects(robust) =
    run(&mut s, "xtreg y x, re id(id) time(year) robust")
  else {
    panic!("wrong result")
  };
  assert_eq!(cluster, robust);
  assert_eq!(cluster.result.theta, classical.result.theta);
  assert_eq!(cluster.result.gls.sample, classical.result.gls.sample);
  assert_eq!(
    cluster.result.gls.coefficients[1].value,
    classical.result.gls.coefficients[1].value
  );
  assert_ne!(
    cluster.result.gls.covariance.matrix,
    classical.result.gls.covariance.matrix
  );
  run(&mut s, "predict robust_xb, xb");
  for row in rows(&mut s, "SELECT cluster_xb,robust_xb FROM active") {
    assert_eq!(row[0], row[1]);
  }
  run(&mut s, "predict robust_conditional, xbu");
  run(&mut s, "predict robust_effect, u");
  assert_eq!(cluster.unit_predictions, classical.unit_predictions);
  for row in rows(
    &mut s,
    "SELECT id,robust_xb,robust_effect,robust_conditional FROM active",
  ) {
    if number(&row[0]) == Some(7.0) {
      assert_eq!(&row[2..], &[CellValue::Null, CellValue::Null]);
    } else {
      assert_eq!(
        number(&row[3]).unwrap(),
        number(&row[1]).unwrap() + number(&row[2]).unwrap()
      );
    }
  }
}

#[test]
fn ml_joint_sample_predictions_and_failure_state_preserve_data() {
  let f = Fixture::new();
  let mut s = f.load();
  run(
    &mut s,
    "sql \"\"\"SELECT * EXCLUDE(y), y + 0.3*((id*id+1)%5) AS y FROM active\"\"\" into ml_input",
  );
  let original = rows(&mut s, "SELECT * FROM active");
  let ExecutionResult::RandomEffects(r) = run(&mut s, "xtreg y x, mle id(id) time(year)") else {
    panic!()
  };
  let ml = r.result.ml.as_ref().unwrap();
  assert!(ml.profile_score.abs() < 1e-9);
  assert_eq!(ml.joint_parameter_names.len(), 4);
  assert_eq!(r.result.group_count, 6);
  assert_eq!(r.result.group_size, 3);
  assert_eq!(
    r.result.gls.sample.as_ref().unwrap().retained_indices,
    (7..28).filter(|i| i % 7 != 0).collect::<Vec<_>>()
  );
  assert_eq!(rows(&mut s, "SELECT * FROM active"), original);
  run(&mut s, "predict ml_xb");
  run(&mut s, "predict ml_residual, residuals");
  let b = &r.result.gls.coefficients;
  for row in rows(&mut s, "SELECT y,x,ml_xb,ml_residual FROM active") {
    let xb = b[0].value + b[1].value * number(&row[1]).unwrap();
    assert!((number(&row[2]).unwrap() - xb).abs() < 1e-12);
    if let Some(y) = number(&row[0]) {
      assert!((number(&row[3]).unwrap() - (y - xb)).abs() < 1e-12);
    } else {
      assert_eq!(row[3], CellValue::Null);
    }
  }
  for text in [
    "predict ml_xb, xbu",
    "predict bad, posterior_predictive std",
    "lincom x - x",
    "test x x",
  ] {
    let before = s.state();
    let data = rows(&mut s, "SELECT * FROM active");
    assert!(s.execute(parse_command(text).unwrap()).is_err());
    assert_eq!(s.state(), before);
    assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  }
  run(&mut s, "replace x = x + 1");
  run(&mut s, "drop id year");
  run(&mut s, "predict current");
  for row in rows(&mut s, "SELECT ml_xb,current FROM active") {
    assert!((number(&row[1]).unwrap() - number(&row[0]).unwrap() - b[1].value).abs() < 1e-12);
  }
  let mut expected = s.state();
  expected.estimation = None;
  let data = rows(&mut s, "SELECT * FROM active");
  assert!(
    s.execute(parse_command("xtreg y x, mle id(id) time(year)").unwrap())
      .is_err()
  );
  assert_eq!(s.state(), expected);
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
}

#[test]
fn ml_boundary_success_replaces_fit_and_degenerate_failure_preserves_the_dataset() {
  let f = Fixture::new();
  let mut s = f.load();
  fit(&mut s);
  run(
    &mut s,
    "sql \"\"\"SELECT * EXCLUDE(y), 0.7*x + CASE WHEN year IN (1979,1982) THEN -0.2 ELSE 0.2 END AS y FROM active\"\"\" into boundary_input",
  );
  let data = rows(&mut s, "SELECT * FROM active");
  let ExecutionResult::RandomEffects(r) = run(&mut s, "xtreg y x, mle id(id) time(year)") else {
    panic!()
  };
  assert!(r.result.ml.as_ref().unwrap().unit_variance_boundary());
  assert_eq!(r.result.sigma_u_squared, 0.0);
  assert_eq!(r.result.theta, 0.0);
  assert_eq!(r.result.rho, 0.0);
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  run(&mut s, "predict boundary_xb");
  run(&mut s, "predict boundary_xbu, xbu");
  run(&mut s, "predict boundary_effect, u");
  run(&mut s, "predict boundary_theta, theta");
  run(&mut s, "predict boundary_e, e");
  run(&mut s, "predict boundary_residual, residuals");
  for row in rows(
    &mut s,
    "SELECT boundary_xb,boundary_xbu,boundary_effect,boundary_theta,boundary_e,boundary_residual FROM active",
  ) {
    assert_eq!(row[0], row[1]);
    assert_eq!(number(&row[2]), Some(0.0));
    assert_eq!(number(&row[3]), Some(0.0));
    assert_eq!(row[4], row[5]);
  }
  let b = &r.result.gls.coefficients;
  for row in rows(&mut s, "SELECT x,boundary_xb FROM active") {
    assert!(
      (number(&row[1]).unwrap() - b[0].value - b[1].value * number(&row[0]).unwrap()).abs() < 1e-12
    );
  }
  run(&mut s, "replace y = 0");
  assert!(s.state().estimation.is_some());
  let data = rows(&mut s, "SELECT * FROM active");
  let error = s
    .execute(parse_command("xtreg y x, mle id(id) time(year)").unwrap())
    .unwrap_err();
  assert!(error.to_string().contains("degenerate"), "{error}");
  assert!(s.state().estimation.is_none());
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
}

#[test]
fn unbalanced_ml_uses_joint_case_counts_and_retains_them_after_current_data_changes() {
  let f = Fixture::new();
  let mut s = f.load();
  run(
    &mut s,
    "sql \"\"\"SELECT * FROM active WHERE NOT (id=1 AND year=1979)\"\"\" into unequal",
  );
  let before = rows(&mut s, "SELECT * FROM active");
  let ExecutionResult::RandomEffects(r) = run(&mut s, "xtreg y x, mle id(id) time(year)") else {
    panic!()
  };
  assert_eq!(r.result.group_size, 0);
  assert_eq!(r.result.group_size_range(), Some((2, 3)));
  assert_eq!(r.result.group_count, 6);
  let sample = r.result.gls.sample.as_ref().unwrap();
  assert_eq!(sample.total_observations, 27);
  assert_eq!(sample.dropped_observations, 10);
  assert_eq!(sample.retained_indices.len(), 17);
  assert_eq!(rows(&mut s, "SELECT * FROM active"), before);
  run(&mut s, "drop id year");
  run(&mut s, "predict ub_current");
  for row in rows(&mut s, "SELECT x,ub_current FROM active") {
    assert!(
      (number(&row[1]).unwrap()
        - r.result.gls.coefficients[0].value
        - r.result.gls.coefficients[1].value * number(&row[0]).unwrap())
      .abs()
        < 1e-12
    );
  }
  let Some(EstimationState::RandomEffects(model)) = s.state().estimation else {
    panic!()
  };
  assert_eq!(model.result.group_size_range(), Some((2, 3)));
  let data = rows(&mut s, "SELECT * FROM active");
  assert!(
    s.execute(parse_command("xtreg y x, mle id(id) time(year)").unwrap())
      .is_err()
  );
  assert!(s.state().estimation.is_none());
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
}

#[test]
fn ml_unit_scores_preserve_joint_sample_predictions_and_failed_refit_state() {
  for unequal in [false, true] {
    let f = Fixture::new();
    let mut s = f.load();
    run(
      &mut s,
      "sql SELECT * EXCLUDE(y), y + 0.3*((id*id+1)%5) AS y FROM active into ml_input",
    );
    if unequal {
      run(
        &mut s,
        "sql SELECT * FROM active WHERE NOT (id=1 AND year=1979) into unequal",
      );
    }
    let original = rows(&mut s, "SELECT * FROM active");
    let ExecutionResult::RandomEffects(model) = run(&mut s, "xtreg y x, mle id(id) time(year)")
    else {
      panic!()
    };
    let ExecutionResult::RandomEffects(cluster) =
      run(&mut s, "xtreg y x, mle id(id) time(year) cluster(id)")
    else {
      panic!()
    };
    let ExecutionResult::RandomEffects(robust) =
      run(&mut s, "xtreg y x, mle id(id) time(year) robust")
    else {
      panic!()
    };
    assert_eq!(cluster, robust);
    assert_eq!(cluster.result.gls.sample, model.result.gls.sample);
    assert_eq!(
      cluster.result.gls.fitted_values,
      model.result.gls.fitted_values
    );
    assert_eq!(cluster.result.gls.residuals, model.result.gls.residuals);
    assert_eq!(
      cluster.result.gls.sample.as_ref().unwrap().retained_indices,
      rows(&mut s, "SELECT y FROM active")
        .iter()
        .enumerate()
        .filter_map(|(i, row)| number(&row[0]).is_some().then_some(i))
        .collect::<Vec<_>>()
    );
    assert_eq!(rows(&mut s, "SELECT * FROM active"), original);
    run(&mut s, "predict ml_cluster_xb");
    run(&mut s, "predict ml_cluster_residual, residuals");
    let b = &cluster.result.gls.coefficients;
    for row in rows(
      &mut s,
      "SELECT y,x,ml_cluster_xb,ml_cluster_residual FROM active",
    ) {
      let expected = b[0].value + b[1].value * number(&row[1]).unwrap();
      assert!((number(&row[2]).unwrap() - expected).abs() < 1e-12);
      if let Some(y) = number(&row[0]) {
        assert!((number(&row[3]).unwrap() - (y - expected)).abs() < 1e-12);
      } else {
        assert!(number(&row[3]).is_none());
      }
    }
    run(&mut s, "drop id year");
    run(&mut s, "replace x = x + 1");
    run(&mut s, "predict changed_xb");
    for row in rows(&mut s, "SELECT x,changed_xb FROM active") {
      assert!(
        (number(&row[1]).unwrap() - b[0].value - b[1].value * number(&row[0]).unwrap()).abs()
          < 1e-12
      );
    }
    let data = rows(&mut s, "SELECT * FROM active");
    assert!(
      s.execute(parse_command("xtreg y x, mle id(id) time(year) robust").unwrap())
        .is_err()
    );
    assert!(s.state().estimation.is_none());
    assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  }
  let f = Fixture::new();
  let mut s = f.load();
  run(
    &mut s,
    "sql SELECT * EXCLUDE(y), y + 0.3*((id*id+1)%5) AS y FROM active into ml_input",
  );
  run(&mut s, "xtreg y x, mle id(id) time(year) robust");
  for command in [
    "xtreg y x, mle id(id) time(year) cluster(year)",
    "xtreg y x, mle id(id) time(year) cluster(unknown)",
  ] {
    let data = rows(&mut s, "SELECT * FROM active");
    assert!(s.execute(parse_command(command).unwrap()).is_err());
    assert!(s.state().estimation.is_none());
    assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  }
  run(
    &mut s,
    "sql SELECT * EXCLUDE(y), 0.7*x + CASE WHEN year IN (1979,1982) THEN -0.2 ELSE 0.2 END AS y FROM active into boundary_input",
  );
  run(&mut s, "xtreg y x, mle id(id) time(year)");
  let data = rows(&mut s, "SELECT * FROM active");
  let error = s
    .execute(parse_command("xtreg y x, mle id(id) time(year) robust").unwrap())
    .unwrap_err();
  assert!(
    error
      .to_string()
      .contains("interior positive unit variance"),
    "{error}"
  );
  assert!(s.state().estimation.is_none());
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
}

#[test]
fn equal_group_method_sample_predictions_and_owned_comparison_are_explicit() {
  let f = Fixture::new();
  let mut s = f.load();
  let ExecutionResult::RandomEffects(fit) = run(
    &mut s,
    "xtreg y x, re id(id) time(year) vcmethod(equal_group_between)",
  ) else {
    panic!()
  };
  assert_eq!(
    fit.result.component_method,
    tabdat_stats::RandomEffectsComponentMethod::EqualGroupBetween
  );
  assert_eq!(
    fit.result.gls.sample.as_ref().unwrap().dropped_observations,
    10
  );
  assert_eq!(fit.result.group_count, 6);
  assert!(fit.hausman_problem.is_some());
  run(&mut s, "predict equal_xb, xb");
  run(&mut s, "predict equal_residual, residuals");
  for row in rows(&mut s, "SELECT y,x,equal_xb,equal_residual FROM active") {
    let b = &fit.result.gls.coefficients;
    let expected = b[0].value + b[1].value * number(&row[1]).unwrap();
    assert!((number(&row[2]).unwrap() - expected).abs() < 1e-12);
    if let Some(y) = number(&row[0]) {
      assert!((number(&row[3]).unwrap() - (y - expected)).abs() < 1e-12);
    } else {
      assert_eq!(row[3], CellValue::Null);
    }
  }
  let state = s.state();
  let ExecutionResult::JointPanelHausman(comparison) = run(&mut s, "estat hausman") else {
    panic!("equal-group comparison must use the additive joint result type")
  };
  assert_eq!(comparison.observation_count, 18);
  assert_eq!(comparison.candidate_observation_count, 28);
  assert_eq!(comparison.dropped_observation_count, 10);
  assert_eq!(comparison.group_count, 6);
  assert_eq!(comparison.df, 1);
  assert_eq!(
    comparison.re_component_method,
    tabdat_stats::RandomEffectsComponentMethod::EqualGroupBetween
  );
  assert_eq!(s.state(), state);
  let Some(EstimationState::RandomEffects(retained)) = state.estimation else {
    panic!()
  };
  assert_eq!(*retained, *fit);
}

#[test]
fn equal_group_runtime_guards_and_rank_failure_clear_fit_but_preserve_data() {
  let f = Fixture::new();
  let mut s = f.load();
  for cluster in [false, true] {
    fit(&mut s);
    let data = rows(&mut s, "SELECT * FROM active");
    let tabdat_domain::Command::XtReg { mut command } =
      parse_command("xtreg y x, re id(id) time(year) vcmethod(equal_group_between)").unwrap()
    else {
      panic!()
    };
    if cluster {
      command.cluster_variable = Some("id".into());
    } else {
      command.robust = true;
    }
    let error = s
      .execute(tabdat_domain::Command::XtReg { command })
      .unwrap_err();
    assert!(error.to_string().contains("model-based covariance only"));
    assert!(s.state().estimation.is_none());
    assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
  }
  run(
    &mut s,
    "xtreg y x, re id(id) time(year) vcmethod(equal_group_between)",
  );
  run(&mut s, "replace x = 1");
  let data = rows(&mut s, "SELECT * FROM active");
  assert!(
    s.execute(
      parse_command("xtreg y x, re id(id) time(year) vcmethod(equal_group_between)").unwrap()
    )
    .is_err()
  );
  assert!(s.state().estimation.is_none());
  assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
}

#[test]
fn re_unit_predictions_follow_retained_keys_across_edits_without_reestimating() {
  let f = Fixture::new();
  for mode in [
    "re",
    "re vcmethod(equal_group_between)",
    "mle",
    "mle robust",
  ] {
    let mut s = f.load();
    run(
      &mut s,
      "sql SELECT (CAST(9007199254740992 AS BIGINT)+id)::DECIMAL(22,1) AS id,year,x,y + 0.3*((id*id+1)%5) AS y FROM active WHERE NOT (id=1 AND year=1979) into ragged",
    );
    let ExecutionResult::RandomEffects(model) =
      run(&mut s, &format!("xtreg y x, {mode} id(id) time(year)"))
    else {
      panic!()
    };
    let state = s.state().estimation;
    let b = &model.result.gls.coefficients;
    assert_eq!(model.unit_predictions.len(), 6);
    assert_eq!(model.unit_predictions[0].key, "90071992547409980e-1");
    assert_eq!(model.unit_predictions[5].observation_count, 2);
    let [lo, hi] = model.result.theta_range().map(|(lo, hi)| [lo, hi]).unwrap();
    assert!(hi > lo, "{mode}");
    run(&mut s, "predict original_u, u");
    run(&mut s, "predict original_theta, theta");
    run(
      &mut s,
      "sql SELECT CASE WHEN year=1980 THEN NULL ELSE id END AS id, x+1 AS x, y-0.5 AS y,original_u,original_theta FROM active ORDER BY year,id into edited",
    );
    for kind in ["xbu", "e", "theta", "u", "xb", "residuals"] {
      run(&mut s, &format!("predict current_{kind}, {kind}"));
    }
    let data = rows(
      &mut s,
      "SELECT id::VARCHAR,x,y,original_u,original_theta,current_xbu,current_e,current_theta,current_u,current_xb,current_residuals FROM active",
    );
    assert_eq!(data.len(), 27);
    let mut counts = [0, 0, 0];
    for row in data {
      let xb = b[0].value + b[1].value * number(&row[1]).unwrap();
      assert_eq!(number(&row[9]), Some(xb));
      let y = number(&row[2]);
      assert_eq!(number(&row[10]), y.map(|y| y - xb));
      if row[0] == CellValue::Null || row[0] == CellValue::Text("9007199254740999.0".into()) {
        assert!(row[5..9].iter().all(|v| *v == CellValue::Null));
        counts[0] += 1;
      } else {
        assert_eq!(row[3], row[8]);
        assert_eq!(row[4], row[7]);
        let xbu = xb + number(&row[3]).unwrap();
        assert_eq!(number(&row[5]), Some(xbu));
        assert_eq!(number(&row[6]), y.map(|y| y - xbu));
        let short = row[0] == CellValue::Text("9007199254740993.0".into());
        assert_eq!(number(&row[7]), Some(if short { lo } else { hi }));
        counts[1 + usize::from(short)] += 1;
      }
    }
    assert_eq!(counts, [10, 15, 2]);
    run(&mut s, "drop x y");
    run(&mut s, "predict key_u, u");
    run(&mut s, "predict key_theta, theta");
    for row in rows(
      &mut s,
      "SELECT key_u,current_u,key_theta,current_theta FROM active",
    ) {
      assert_eq!(row[0], row[1]);
      assert_eq!(row[2], row[3]);
    }
    assert_eq!(s.state().estimation, state);
    for change in [
      "sql SELECT id::VARCHAR AS id FROM active into bad_type",
      "rename id other",
    ] {
      run(&mut s, change);
      for kind in ["e", "xbu", "u", "theta"] {
        let before = s.state();
        let data = rows(&mut s, "SELECT * FROM active");
        assert!(
          s.execute(parse_command(&format!("predict bad, {kind}")).unwrap())
            .is_err()
        );
        assert_eq!(s.state(), before);
        assert_eq!(rows(&mut s, "SELECT * FROM active"), data);
      }
    }
  }
}

#[test]
fn new_panel_selectors_require_the_corresponding_fit() {
  let f = Fixture::new();
  let mut s = f.load();
  for estimator in [
    "regress y x",
    "xtreg y x, be id(id) time(year)",
    "xtreg y x, fe id(id) time(year)",
  ] {
    run(&mut s, estimator);
    for kind in ["theta", "e"] {
      if estimator.contains(", fe") && kind == "e" {
        continue;
      }
      let before = s.state();
      assert!(
        s.execute(parse_command(&format!("predict bad, {kind}")).unwrap())
          .is_err()
      );
      assert_eq!(s.state(), before);
    }
  }
}

#[test]
fn panel_declaration_and_explicit_linear_keys_produce_identical_fits_and_state() {
  let fixture = Fixture::new();
  let mut s = fixture.load();
  run(&mut s, "generate education = id * id");
  let _ = fit(&mut s);
  let previous = s.state();
  for cmd in ["xtreg y x, re", "xtreg y x, mle"] {
    let err = s.execute(parse_command(cmd).unwrap()).unwrap_err();
    assert!(err.to_string().contains("declare panel keys"));
    assert_eq!(s.state(), previous);
  }
  run(&mut s, "panel id year");
  for cmd in [
    HT,
    "xtreg y x, be id(id) time(year) robust",
    "xtreg y x, fe id(id) time(year) cluster(id)",
    "xtreg y x, re id(id) time(year)",
    "xtreg y x, mle id(id) time(year)",
    "xtreg y x, re id(id) time(year) vcmethod(equal_group_between)",
  ] {
    let explicit = run(&mut s, cmd);
    let state = s.state();
    let inferred = run(&mut s, &cmd.replace(" id(id) time(year)", ""));
    assert_eq!(inferred, explicit, "{cmd}");
    assert_eq!(s.state(), state);
  }
  run(&mut s, "panel year id");
  // A different declaration cannot override explicit options or be changed by them.
  assert_eq!(fit(&mut s).time_variable, "year");
  assert_eq!(s.state().panel.unwrap().id_variable(), "year");
}

#[test]
fn population_intervals_follow_current_predictors_after_dropping_outcome_and_keys() {
  let f = Fixture::new();
  for model in [
    "be",
    "be robust",
    "fe",
    "re",
    "re robust",
    "re vcmethod(equal_group_between)",
    "mle",
    "mle cluster(id)",
  ] {
    let mut s = f.load();
    run(&mut s, "panel id year");
    run(&mut s, "label variable x \"current predictor\"");
    if model == "mle cluster(id)" {
      // This sample has a zero-variance ML solution. Keep its rejection,
      // then use a nonlinear unit shift for the interior sandwich check.
      assert!(
        s.execute(parse_command("xtreg y x, mle cluster(id)").unwrap())
          .unwrap_err()
          .to_string()
          .contains("boundary")
      );
      run(&mut s, "replace y = y + id * id");
    }
    run(&mut s, &format!("xtreg y x, {model}"));
    let before = s.state();
    let ExecutionResult::Lincom(c) = run(&mut s, "lincom _cons + 2 * x") else {
      panic!()
    };
    let ExecutionResult::Test(t) = run(&mut s, "test _cons = -2 * x") else {
      panic!()
    };
    assert!((c.p_value - t.p_value).abs() < 1e-10);
    let df = match model {
      "fe" => Some(11),
      "be" | "be robust" => Some(4),
      _ => None,
    };
    assert_eq!((c.df_residual, t.df_residual), (df, df));
    assert_eq!(t.is_chi2, df.is_none());
    assert_eq!(s.state(), before);
    run(&mut s, "drop y id year");
    run(&mut s, "replace x = 2");
    run(&mut s, "predict xb_hat, xb interval");
    run(&mut s, "predict uncertainty, stdp");
    run(&mut s, "predict alt, xb se");
    let data = rows(
      &mut s,
      "SELECT xb_hat,xb_hat_lower,xb_hat_upper,uncertainty,alt FROM active",
    );
    assert_eq!(data.len(), 28);
    for row in data {
      for (cell, expected) in row.iter().zip([
        c.estimate,
        c.ci_lower,
        c.ci_upper,
        c.standard_error,
        c.standard_error,
      ]) {
        assert!((number(cell).unwrap() - expected).abs() < 1e-10, "{model}");
      }
    }
    assert_eq!(s.state().estimation, before.estimation);
    assert_eq!(s.state().labels, before.labels);
    let after = s.state();
    for command in [
      "lincom sigma_u_squared",
      "test x x",
      "predict alt, xb interval",
      "predict X, stdp",
    ] {
      assert!(
        s.execute(parse_command(command).unwrap()).is_err(),
        "{command}"
      );
      assert_eq!(s.state(), after);
    }
    run(&mut s, "drop x");
    let after = s.state();
    assert!(
      s.execute(parse_command("predict missing, xb se").unwrap())
        .is_err()
    );
    assert_eq!(s.state(), after);
    assert_eq!(
      run(&mut s, "lincom _cons + 2 * x"),
      ExecutionResult::Lincom(c)
    );
  }
}

#[test]
fn clustered_fe_never_fills_in_a_missing_level_covariance() {
  let f = Fixture::new();
  let mut s = f.load();
  run(&mut s, "xtreg y x, fe id(id) time(year) cluster(id)");
  run(&mut s, "predict point, xb");
  run(&mut s, "lincom x");
  let before = s.state();
  for line in ["predict p, xb interval", "predict se, stdp", "lincom _cons"] {
    assert!(s.execute(parse_command(line).unwrap()).is_err(), "{line}");
    assert_eq!(s.state(), before);
  }
}

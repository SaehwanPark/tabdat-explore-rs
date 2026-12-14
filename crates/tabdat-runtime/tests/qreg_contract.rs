use std::{fs, path::PathBuf};
use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

fn execute(s: &mut Session, text: &str) -> ExecutionResult {
  s.execute(parse_command(text).unwrap()).unwrap()
}
fn fail(s: &mut Session, text: &str) -> RuntimeError {
  s.execute(parse_command(text).unwrap()).unwrap_err()
}
struct Fixture(PathBuf);
impl Fixture {
  fn new(missing: bool) -> Self {
    let path =
      std::env::temp_dir().join(format!("tabdat-qreg-{}-{missing}.csv", std::process::id()));
    let input = include_str!("../../tabdat-stats/tests/fixtures/quantile/inputs.csv");
    let mut text = input.to_owned();
    if missing {
      text.push_str(",0,0\n1,,0\n1,NaN,0\nInf,0,0\n");
    }
    fs::write(&path, text).unwrap();
    Self(path)
  }
  fn load(&self) -> Session {
    let mut s = Session::new();
    execute(&mut s, &format!("use {}", self.0.display()));
    s
  }
}
impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_file(&self.0);
  }
}
#[test]
fn joint_finite_sample_state_and_current_row_predictions_preserve_contracts() {
  let f = Fixture::new(true);
  let mut s = f.load();
  execute(&mut s, "label variable x \"predictor label\"");
  let before = s.state();
  let ExecutionResult::Quantile(fit) = execute(&mut s, "qreg y x z") else {
    panic!("fit")
  };
  let sample = fit.sample.as_ref().unwrap();
  assert_eq!(sample.retained_indices, (0..120).collect::<Vec<_>>());
  assert_eq!(sample.total_observations, 124);
  assert_eq!(sample.dropped_observations, 4);
  assert_eq!(s.state().active_dataset, before.active_dataset);
  assert_eq!(s.state().labels, before.labels);
  assert!(matches!(
    s.state().estimation,
    Some(EstimationState::QuantileFit(_))
  ));
  assert_eq!(
    s.state().estimation.as_ref().unwrap().family(),
    EstimationFamily::Quantile
  );
  assert!(s.last_regression().is_none());
  let fitted_state = s.state();
  for command in [
    "predict x",
    "predict bad, posterior_predictive std",
    "predict bad, posterior_predictive interval",
    "lincom x - x",
    "test absent = 0",
  ] {
    assert!(
      s.execute(parse_command(command).unwrap()).is_err(),
      "{command}"
    );
    assert_eq!(s.state(), fitted_state);
  }
  execute(&mut s, "replace x = 2");
  execute(&mut s, "predict fitted");
  execute(&mut s, "predict residual, residuals");
  let ExecutionResult::Head(p) = execute(&mut s, "head 200") else {
    panic!("rows")
  };
  assert_eq!(p.rows.len(), 124);
  for row in &p.rows {
    let expected = fit.coefficients[0].value + 2. * fit.coefficients[1].value;
    let CellValue::Float(actual) = row[3] else {
      panic!("prediction")
    };
    let CellValue::Float(z) = row[2] else {
      panic!("z")
    };
    assert!((actual - expected - z * fit.coefficients[2].value).abs() < 1e-10);
  }
  assert_eq!(p.rows[120][4], CellValue::Null);
  let model = s.state().estimation;
  assert!(
    fail(&mut s, "predict fitted")
      .to_string()
      .contains("exists")
  );
  assert_eq!(s.state().estimation, model);
}
#[test]
fn failed_new_fit_clears_inference_but_preserves_data_and_labels() {
  let f = Fixture::new(false);
  let mut s = f.load();
  for command in [
    "qreg y x z, cluster(absent)",
    "qreg y x z, quantile(0.01)",
    "qreg y missing",
    "qreg y x x",
  ] {
    execute(&mut s, "qreg y x z");
    let before = s.state();
    assert!(
      s.execute(parse_command(command).unwrap()).is_err(),
      "{command}"
    );
    assert!(s.state().estimation.is_none());
    assert_eq!(s.state().active_dataset, before.active_dataset);
    assert_eq!(s.state().labels, before.labels);
  }
}

#[test]
fn qregplot_reports_pointwise_bands_and_preserves_fit_data_and_no_clobber() {
  let input = Fixture::new(false);
  let path = std::env::temp_dir().join(format!(
    "tabdat-qregplot-{}-{}.svg",
    std::process::id(),
    std::thread::current().name().unwrap_or("test")
  ));
  let _ = fs::remove_file(&path);
  let mut s = input.load();
  execute(&mut s, "regress y x z");
  let before = s.state();
  let command = format!(
    "qregplot y x z, coefficient(x) quantiles(.2 .5 .8) seed(7) reps(40) saving(\"{}\") noopen",
    path.display()
  );
  let ExecutionResult::QuantileSlopePlot(result) = execute(&mut s, &command) else {
    panic!("quantile slope plot")
  };
  assert_eq!(result.analysis.observation_count, 120);
  assert_eq!(result.analysis.points.len(), 3);
  assert_eq!(result.analysis.coefficient, "x");
  assert_eq!(result.analysis.seed, 7);
  assert!(!result.analysis.simultaneous_coverage);
  assert_eq!(
    result.analysis.sample.as_ref().unwrap().retained_indices,
    (0..120).collect::<Vec<_>>()
  );
  assert_eq!(s.state(), before);
  let svg = fs::read_to_string(&path).unwrap();
  assert!(svg.contains("class=\"quantile-slope-series\""));
  assert!(svg.contains("data-simultaneous-coverage=\"false\""));

  fs::write(&path, "keep existing figure").unwrap();
  let err = fail(&mut s, &command).to_string();
  assert!(err.contains("already exists"), "{err}");
  assert_eq!(fs::read_to_string(&path).unwrap(), "keep existing figure");
  assert_eq!(s.state(), before);

  for invalid in [
    "qregplot y absent, coefficient(absent) quantiles(.2 .5) seed(7) saving(out.svg) noopen",
    "qregplot y x x, coefficient(x) quantiles(.2 .5) seed(7) saving(out.svg) noopen",
  ] {
    assert!(
      s.execute(parse_command(invalid).unwrap()).is_err(),
      "{invalid}"
    );
    assert_eq!(s.state(), before);
  }

  execute(&mut s, "replace z = 2 * x");
  let rank_deficient_state = s.state();
  let rank_path = path.with_file_name(format!("tabdat-qregplot-rank-{}.svg", std::process::id()));
  let _ = fs::remove_file(&rank_path);
  let rank_deficient = format!(
    "qregplot y x z, coefficient(x) quantiles(.2 .5 .8) seed(7) reps(40) saving(\"{}\") noopen",
    rank_path.display()
  );
  let error = fail(&mut s, &rank_deficient).to_string();
  let error = error.to_ascii_lowercase();
  assert!(
    error.contains("rank") || error.contains("singular") || error.contains("linearly dependent"),
    "{error}"
  );
  assert!(!rank_path.exists());
  assert_eq!(s.state(), rank_deficient_state);
  fs::remove_file(path).unwrap();
}

fn clustered_session() -> Session {
  let mut s = Session::new();
  let input = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv"
  );
  execute(&mut s, &format!("use \"{input}\""));
  s
}

#[test]
fn quantile_sandwich_uses_joint_keys_and_predicts_after_dropping_the_key() {
  let mut s = clustered_session();
  execute(&mut s, "regress y x z");
  execute(&mut s, "estimates store original");
  execute(&mut s, "label variable x \"predictor label\"");
  let ExecutionResult::Quantile(fit) = execute(&mut s, "qreg y x z, robust") else {
    panic!("robust fit")
  };
  // The final row lacks a cluster key only.
  assert_eq!(fit.observation_count, 101);
  assert_eq!(fit.sample.unwrap().retained_indices.last(), Some(&102));
  let mut before = s.state();
  let ExecutionResult::Quantile(fit) = execute(&mut s, "qreg y x z, cluster(group)") else {
    panic!("cluster fit")
  };
  let sample = fit.sample.as_ref().unwrap();
  assert_eq!(sample.retained_indices, (0..100).collect::<Vec<_>>());
  assert_eq!(
    (sample.total_observations, sample.dropped_observations),
    (103, 3)
  );
  assert_eq!(fit.sandwich.as_ref().unwrap().cluster_count, Some(20));
  assert!((fit.coefficients[1].standard_error - 0.12981506486025424).abs() < 1e-10);
  before.estimation = Some(EstimationState::QuantileFit(fit.clone()));
  assert_eq!(s.state(), before);
  assert!(fail(&mut s, "predict x").to_string().contains("exists"));
  assert_eq!(s.state(), before);
  execute(&mut s, "drop group");
  execute(&mut s, "predict fitted");
  execute(&mut s, "predict residual, residuals");
  let ExecutionResult::Head(table) = execute(&mut s, "head 200") else {
    panic!("predictions")
  };
  assert_eq!(table.rows.len(), 103);
  assert_eq!(table.rows[100][5], CellValue::Null);
  assert_eq!(table.rows[101][4], CellValue::Null);
  let CellValue::Float(last) = table.rows[102][4] else {
    panic!("fitted")
  };
  let CellValue::Float(residual) = table.rows[102][5] else {
    panic!("residual")
  };
  assert!((last - fit.coefficients[0].value).abs() < 1e-12);
  assert!((residual - (1.0 - last)).abs() < 1e-12);
  assert_eq!(s.state().estimation, before.estimation);
}

#[test]
fn quantile_sandwich_preserves_exact_disjoint_groups_and_clears_failed_fits() {
  let mut s = clustered_session();
  execute(
    &mut s,
    r#"sql """SELECT y,x,z,"group" AS g,
    CAST('9007199254740993.' || lpad("group"::VARCHAR,2,'0') AS DECIMAL(38,2)) AS exact_key,
    'key ' || "group"::VARCHAR AS text_key,
    CASE WHEN "group" IS NULL THEN CAST('NaN' AS DOUBLE) ELSE "group" END AS double_key,
    "group" < 11 AS bool_key, 1 AS single_key, DATE '2020-01-01' AS invalid_key
    FROM active ORDER BY x""" into keys"#,
  );
  let ExecutionResult::Quantile(base) = execute(&mut s, "qreg y x z, cluster(g)") else {
    panic!("base")
  };
  for key in ["exact_key", "text_key", "double_key"] {
    let ExecutionResult::Quantile(check) = execute(&mut s, &format!("qreg y x z, cluster({key})"))
    else {
      panic!("key {key}")
    };
    assert_eq!(check.sandwich.as_ref().unwrap().cluster_count, Some(20));
    assert_eq!(check.covariance_matrix, base.covariance_matrix);
  }
  let ExecutionResult::Quantile(binary) = execute(&mut s, "qreg y x z, cluster(bool_key)") else {
    panic!("binary")
  };
  assert_eq!(binary.sandwich.unwrap().cluster_count, Some(2));
  for (key, expected) in [
    ("single_key", "two retained clusters"),
    ("invalid_key", "numeric, text or boolean"),
  ] {
    execute(&mut s, "qreg y x z, robust");
    let mut before = s.state();
    let message = fail(&mut s, &format!("qreg y x z, cluster({key})")).to_string();
    assert!(
      message.contains(expected) && !message.contains("bootstrap"),
      "{message}"
    );
    before.estimation = None;
    assert_eq!(s.state(), before);
  }
}

#[test]
fn clustered_quantile_contrasts_are_read_only_and_intervals_use_current_x() {
  let mut s = clustered_session();
  execute(&mut s, "label variable x \"current x\"");
  let ExecutionResult::Quantile(fit) = execute(&mut s, "qreg y x z, cluster(group)") else {
    panic!("fit")
  };
  let before = s.state();
  for command in ["lincom _cons", "lincom intercept"] {
    let ExecutionResult::Lincom(c) = execute(&mut s, command) else {
      panic!("lincom")
    };
    assert_eq!(c.df_residual, None);
    assert_eq!(c.estimate, fit.coefficients[0].value);
    assert_eq!(c.standard_error, fit.coefficients[0].standard_error);
  }
  let ExecutionResult::Test(wald) = execute(&mut s, "test x z") else {
    panic!("test")
  };
  assert!(wald.is_chi2);
  assert_eq!((wald.df, wald.df_residual), (2, None));
  for command in [
    "test x x",
    "lincom z, hr",
    "predict X, stdp",
    "lincom absent",
  ] {
    fail(&mut s, command);
  }
  assert_eq!(s.state(), before);
  execute(&mut s, "drop group y");
  execute(&mut s, "replace z = 2");
  execute(&mut s, "predict p, xb interval level(90)");
  execute(&mut s, "predict se, stdp");
  execute(&mut s, "predict alt, xb se");
  assert_eq!(s.state().estimation, before.estimation);
  assert_eq!(s.state().labels, before.labels);
  let ExecutionResult::Head(rows) = execute(&mut s, "head 200") else {
    panic!("head")
  };
  assert_eq!(rows.rows.len(), 103);
  for i in [100, 102] {
    let x = &rows.rows[i];
    let c = fit.lincom(&[1., 0., 2.], 0., 90.).unwrap();
    for (cell, expected) in x[3..].iter().zip([
      c.estimate,
      c.ci_lower,
      c.ci_upper,
      c.standard_error,
      c.standard_error,
    ]) {
      let CellValue::Float(value) = cell else {
        panic!("expected number")
      };
      assert!((value - expected).abs() < 1e-12);
    }
    assert_eq!(x.len(), 8);
  }
  assert_eq!(rows.rows[101][3..], vec![CellValue::Null; 5]);
  execute(&mut s, "generate taken_lower = 1");
  let before = s.state();
  fail(&mut s, "predict taken, xb interval");
  assert_eq!(s.state(), before);
  execute(&mut s, "drop x");
  let before = s.state();
  fail(&mut s, "predict newse, stdp");
  assert_eq!(s.state(), before);
}

#[test]
fn quantile_without_a_constant_and_real_cons_regressor_are_unambiguous() {
  let mut s = clustered_session();
  execute(&mut s, "qreg y x z, cluster(group) noconstant");
  fail(&mut s, "lincom _cons");
  execute(&mut s, "test x = 0");
  execute(&mut s, "predict se, stdp");
  execute(&mut s, "generate _cons = x");
  let ExecutionResult::Quantile(fit) = execute(&mut s, "qreg y _cons z, cluster(group)") else {
    panic!("fit")
  };
  let ExecutionResult::Lincom(c) = execute(&mut s, "lincom _cons") else {
    panic!("name collision")
  };
  assert_eq!(c.estimate, fit.coefficients[1].value);
  let ExecutionResult::Lincom(c) = execute(&mut s, "lincom intercept") else {
    panic!("intercept")
  };
  assert_eq!(c.estimate, fit.coefficients[0].value);
}

#[test]
fn cluster_grid_preserves_quantile_state_on_publication_failure_and_success() {
  let path = std::env::temp_dir().join(format!(
    "tabdat-grid-{}-{:?}.svg",
    std::process::id(),
    std::thread::current().id()
  ));
  let _ = fs::remove_file(&path);
  let mut s = Session::new();
  let input = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv"
  );
  execute(&mut s, &format!("use \"{input}\""));
  execute(&mut s, "label variable z \"control\"");
  execute(
    &mut s,
    "sqreg y x z, quantiles(.25 .75) seed(918273) reps(4) cluster(group)",
  );
  let before = s.state();
  let cmd = format!(
    "qregplot y x z, coefficient(z) quantiles(.25 .5 .75) cluster(group) seed(918273) reps(20) simultaneous saving(\"{}\") noopen",
    path.display()
  );
  fail(&mut s, &cmd.replace("cluster(group)", "cluster(absent)"));
  assert!(!path.exists());
  assert_eq!(s.state(), before);
  let ExecutionResult::QuantileSlopePlot(plot) = execute(&mut s, &cmd) else {
    panic!()
  };
  assert_eq!(s.state(), before);
  let a = plot.analysis;
  assert_eq!(
    a.sample.unwrap().retained_indices,
    (0..100).collect::<Vec<_>>()
  );
  assert_eq!(a.cluster_count, Some(20));
  assert!(a.simultaneous_coverage);
  let svg = fs::read_to_string(&path).unwrap();
  assert!(svg.contains("95% simultaneous"));
  fail(&mut s, &cmd);
  assert_eq!(s.state(), before);
  assert_eq!(fs::read_to_string(&path).unwrap(), svg);
  fs::remove_file(&path).unwrap();
}

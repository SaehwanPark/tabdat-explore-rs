use std::fs;
use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn sample() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/bayesian_ridge/inputs.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}

#[test]
fn tuning_requires_data_before_report_creation() {
  for command in ["cvlasso", "cvridge", "cvelasticnet"] {
    let mut s = Session::new();
    assert_eq!(
      s.execute(parse_command(&format!("{command} linear y x")).unwrap())
        .unwrap_err(),
      RuntimeError::NoActiveDataset { command }
    );
  }
}

#[test]
fn bad_samples_or_options_clear_active_fit_and_preserve_saved_estimates() {
  let mut s = sample();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store reference");
  for line in [
    "cvlasso linear y x, cv(17)",
    "cvridge linear y x, cv(21)",
    "cvelasticnet linear y x z, l1_ratio(0 1 0 1 0 1 0 1 0 1 0 1 0 1 0 1 0)",
    "cvlasso linear y x x",
    "cvelasticnet linear y y",
    "cvridge linear y x unseen",
  ] {
    run(&mut s, "ridge linear y x");
    let mut before = s.state();
    before.estimation = None;
    assert!(matches!(
      s.execute(parse_command(line).unwrap()),
      Err(RuntimeError::RegularizedFailed { .. })
    ));
    assert_eq!(s.state(), before);
  }
}

#[test]
fn cv_publication_and_retained_prediction() {
  // Test the real default path without changing the runner's working
  // directory or sharing artifacts between concurrently running tests.
  if std::env::var_os("TABDAT_TEST_CV_CHILD").is_none() {
    let dir = std::env::temp_dir().join(format!("tabdat-runtime-cv-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
      .args([
        "--exact",
        "cv_publication_and_retained_prediction",
        "--nocapture",
      ])
      .current_dir(&dir)
      .env("TABDAT_TEST_CV_CHILD", "1")
      .output()
      .unwrap();
    let entries = fs::read_dir(&dir).unwrap().count();
    fs::remove_dir_all(&dir).unwrap();
    assert!(
      result.status.success(),
      "{} {}",
      String::from_utf8_lossy(&result.stdout),
      String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(entries, 1);
    return;
  }
  let mut s = sample();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store base");
  let mut before = s.state();
  before.estimation = None;
  std::io::Write::write_all(
    &mut fs::File::create_new("artifacts").unwrap(),
    b"unchanged",
  )
  .unwrap();
  let err = s
    .execute(parse_command("cvridge linear y x z w").unwrap())
    .unwrap_err();
  assert!(err.to_string().contains("could not publish tuning report"));
  assert_eq!(s.state(), before);
  assert_eq!(fs::read_to_string("artifacts").unwrap(), "unchanged");
  fs::remove_file("artifacts").unwrap();

  for (kind, family) in [
    ("cvlasso", EstimationFamily::Cvlasso),
    ("cvridge", EstimationFamily::Cvridge),
    ("cvelasticnet", EstimationFamily::Cvelasticnet),
  ] {
    let mut s = sample();
    run(
      &mut s,
      r#"sql """SELECT * FROM (
      SELECT row_number() OVER () AS i,y,x,z,w FROM active
      UNION ALL SELECT 0,NULL,2,5,1
      UNION ALL SELECT 17,1,NULL,2,0
      UNION ALL SELECT 18,1,2,'Inf'::DOUBLE,0
      UNION ALL SELECT 19,'NaN'::DOUBLE,2,5,1
    ) ORDER BY i""" into inputs"#,
    );
    let mut before = s.state();
    let ExecutionResult::RegularizedCv {
      result,
      report_path,
    } = run(&mut s, &format!("{kind} linear y x z w"))
    else {
      panic!()
    };
    assert_eq!(s.state().estimation.as_ref().unwrap().family(), family);
    let sample = result.fit.sample.as_ref().unwrap();
    assert_eq!(sample.retained_indices, (1..=16).collect::<Vec<_>>());
    assert_eq!(sample.dropped_observations, 4);
    assert_eq!(result.fold_sizes, [4, 3, 3, 3, 3]);
    assert_eq!(
      result.grid.len(),
      if kind == "cvelasticnet" { 56 } else { 8 }
    );
    assert!(report_path.is_file());
    before.estimation = Some(EstimationState::RegularizedCvFit(result.clone()));
    assert_eq!(s.state(), before);
    run(&mut s, "predict fit");
    run(&mut s, "predict resid, residuals");
    let ExecutionResult::Head(t) = run(&mut s, "head 20") else {
      panic!()
    };
    let b = &result.fit.coefficients;
    let expected = b[0].value + 2. * b[1].value + 5. * b[2].value + b[3].value;
    for i in [0, 1, 19] {
      let CellValue::Float(value) = t.rows[i][5] else {
        panic!()
      };
      assert!((value - expected).abs() < 1e-12);
    }
    for i in [0, 17, 18, 19] {
      assert_eq!(t.rows[i][6], CellValue::Null);
    }
    for i in [17, 18] {
      assert_eq!(t.rows[i][5], CellValue::Null);
    }
    let fixed = s.state();
    assert!(s.execute(parse_command("predict no, pr").unwrap()).is_err());
    assert_eq!(s.state(), fixed);
    run(&mut s, "drop w");
    let fixed = s.state();
    assert!(
      s.execute(parse_command("predict missing_input").unwrap())
        .is_err()
    );
    assert_eq!(s.state(), fixed);
  }
}

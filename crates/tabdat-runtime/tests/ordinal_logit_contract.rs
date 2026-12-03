use std::{fmt::Write, fs, path::PathBuf};
use tabdat_domain::{CellValue, EstimationFamily, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

fn run(session: &mut Session, command: &str) -> ExecutionResult {
  session.execute(parse_command(command).unwrap()).unwrap()
}

fn rows(session: &mut Session) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Head(result) = run(session, "head 100") else {
    panic!("expected current rows");
  };
  result.rows
}

struct Fixture(PathBuf);

impl Fixture {
  fn load(case: &str) -> (Self, Session) {
    let path =
      std::env::temp_dir().join(format!("tabdat-ologit-{}-{case}.csv", std::process::id()));
    let mut csv = String::from("id,choice,x\n0,,0\n");
    let mut id = 1;
    for (x, counts) in [[1, 2, 1], [5, 16, 14]].into_iter().enumerate() {
      for (code, count) in [-2, 3, 9].into_iter().zip(counts) {
        for _ in 0..count {
          writeln!(csv, "{id},{code},{x}").unwrap();
          id += 1;
        }
      }
    }
    writeln!(csv, "{id},3.5,").unwrap();
    fs::write(&path, csv).unwrap();
    let mut session = Session::new();
    run(&mut session, &format!("use \"{}\"", path.display()));
    (Self(path), session)
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_file(&self.0);
  }
}

#[test]
fn ordered_logit_fits_the_joint_sample_and_predicts_from_current_rows() {
  let (_file, mut session) = Fixture::load("predict");
  let ExecutionResult::OrdinalLogit(result) = run(&mut session, "ologit choice x") else {
    panic!("expected ordered logit fit");
  };
  assert_eq!(result.category_levels, [-2, 3, 9]);
  assert_eq!(result.category_counts, [6, 18, 15]);
  let sample = result.sample.as_ref().unwrap();
  assert_eq!(sample.total_observations, 41);
  assert_eq!(sample.dropped_observations, 2);
  assert_eq!(sample.retained_indices, (1..40).collect::<Vec<_>>());
  assert!((result.coefficients[0].value - 2.0_f64.ln()).abs() < 1e-10);
  assert_eq!(result.cutpoints[0].lower_category, -2);
  assert_eq!(result.cutpoints[0].upper_category, 3);
  assert_eq!(
    session.state().estimation.unwrap().family(),
    EstimationFamily::OrdinalLogit
  );

  let fit = session.state().estimation;
  run(&mut session, "drop choice");
  run(&mut session, "predict mid, pr outcome(3)");
  run(&mut session, "predict first, pr outcome(-2)");
  run(&mut session, "predict last, pr outcome(9)");
  run(&mut session, "predict index, xb");
  let predicted = rows(&mut session);
  assert_eq!(predicted.len(), 41);
  assert!(matches!(predicted[0][2], CellValue::Float(p) if (p - 0.5).abs() < 1e-10));
  assert!(matches!(predicted[5][2], CellValue::Float(p) if (p - 16.0 / 35.0).abs() < 1e-10));
  assert!(matches!(predicted[5][5], CellValue::Float(xb) if (xb - 2.0_f64.ln()).abs() < 1e-10));
  assert!(
    predicted[40][2..]
      .iter()
      .all(|cell| *cell == CellValue::Null)
  );
  assert_eq!(session.state().estimation, fit);
  for command in [
    "predict bad, pr outcome(2)",
    "predict index, xb",
    "predict bad, pr",
  ] {
    let before = session.state();
    assert!(
      session.execute(parse_command(command).unwrap()).is_err(),
      "{command}"
    );
    assert_eq!(session.state(), before);
    assert_eq!(rows(&mut session), predicted);
  }
}

#[test]
fn exact_noninteger_code_is_rejected_after_joint_exclusion_without_mutating_data() {
  let (_file, mut session) = Fixture::load("invalid");
  run(&mut session, "ologit choice x");
  run(
    &mut session,
    r#"sql """SELECT id, CASE WHEN id = 1 THEN CAST('1.00000000000000000001' AS DECIMAL(38,20)) ELSE CAST(choice AS DECIMAL(38,20)) END AS choice, x FROM active ORDER BY id""" into exact_codes"#,
  );
  let before = session.state().active_dataset;
  let current_rows = rows(&mut session);
  let error = session
    .execute(parse_command("ologit choice x").unwrap())
    .unwrap_err();
  assert!(
    matches!(error, RuntimeError::OlogitFailed { message } if message.contains("exact integer"))
  );
  assert!(session.state().estimation.is_none());
  assert_eq!(session.state().active_dataset, before);
  assert_eq!(rows(&mut session), current_rows);
}

#[test]
fn ordered_logit_rejects_unsupported_fit_options() {
  for command in [
    "ologit y",
    "ologit y x, robust",
    "ologit y x if x > 0",
    "ologit y x [fw=w]",
  ] {
    assert!(parse_command(command).is_err(), "{command}");
  }
}

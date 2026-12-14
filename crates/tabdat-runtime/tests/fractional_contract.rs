use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::{RuntimeError, Session};

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn fail(s: &mut Session, line: &str) -> RuntimeError {
  s.execute(parse_command(line).unwrap()).unwrap_err()
}

fn sample() -> Session {
  let mut s = Session::new();
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/fractional/design.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  s
}

fn number(v: &CellValue) -> f64 {
  let CellValue::Float(x) = v else {
    panic!("{v:?}")
  };
  *x
}

#[test]
fn joint_sample_preserves_endpoints_order_and_predictor_only_current_projections() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER () AS id, y, x, d, g FROM active
    UNION ALL SELECT 0,NULL,0.5,1,0
    UNION ALL SELECT 44,1.5,NULL,0,0
    UNION ALL SELECT 45,'Inf'::DOUBLE,0.5,1,0
    UNION ALL SELECT 46,-1,0.5,1,NULL
  ) ORDER BY id""" into prep"#,
  );
  let before = s.state();
  let ExecutionResult::Fractional(f) = run(&mut s, "fracreg logit y x d, cluster(g)") else {
    panic!()
  };
  let sample = f.sample.as_ref().unwrap();
  assert_eq!(
    (sample.total_observations, sample.dropped_observations),
    (47, 4)
  );
  assert_eq!(sample.retained_indices, (1..=43).collect::<Vec<_>>());
  assert_eq!(f.cluster.as_ref().unwrap().group_count, 7);
  assert_eq!((f.zero_count, f.one_count), (1, 3));
  let mut after = s.state();
  let state = after.estimation.take().unwrap();
  assert_eq!(state.family(), EstimationFamily::Fractional);
  let EstimationState::Fractional(retained) = state else {
    panic!()
  };
  assert_eq!(retained.result, *f);
  assert_eq!(after, before);
  run(&mut s, "drop y g");
  run(&mut s, "predict share, mean");
  run(&mut s, "predict index_value, xb");
  run(&mut s, "predict uncertainty, pr se");
  run(&mut s, "predict p, pr interval");
  let ExecutionResult::Head(t) = run(&mut s, "head 47") else {
    panic!()
  };
  assert_eq!(t.rows.len(), 47);
  for i in [45, 46] {
    assert_eq!(t.rows[0][3..], t.rows[i][3..]);
  }
  assert!(t.rows[44][3..].iter().all(|v| *v == CellValue::Null));
  for (row, want) in t.rows[1..44].iter().zip(&f.fitted_means) {
    let predicted = number(&row[3]);
    assert!((predicted - want).abs() < 1e-13);
    assert!((predicted - 1. / (1. + (-number(&row[4])).exp())).abs() < 1e-13);
    assert!(number(&row[5]) > 0.);
    assert!((number(&row[6]) - predicted).abs() < 1e-13);
    assert!(number(&row[7]) < predicted && predicted < number(&row[8]));
  }
}

#[test]
fn factor_product_predictions_use_fit_levels_and_publish_only_complete_outputs() {
  let mut s = sample();
  run(
    &mut s,
    "sql SELECT y,x,CASE WHEN d=1 THEN 'second' ELSE 'first' END AS grp FROM active into prep",
  );
  let ExecutionResult::Fractional(f) = run(&mut s, "fracreg probit y i.grp##c.x, robust") else {
    panic!()
  };
  assert_eq!(f.coefficients.len(), 4);
  assert!(f.cluster.is_none());
  run(&mut s, "predict first_mean, pr");
  run(&mut s, "predict second_mean, pr interval level(90)");
  let ExecutionResult::Head(t) = run(&mut s, "head 43") else {
    panic!()
  };
  for (r, p) in t.rows.iter().zip(&f.fitted_means) {
    assert!((number(&r[3]) - p).abs() < 1e-12);
    assert!((number(&r[4]) - p).abs() < 1e-12);
    assert!(number(&r[5]) < *p && *p < number(&r[6]));
  }
  run(&mut s, "generate blocked_upper = 0");
  for line in [
    "predict blocked, pr interval",
    "predict X, pr",
    "predict bad, residuals",
    "predict bad, pmf(1)",
    "predict bad, class",
  ] {
    let before = s.state();
    fail(&mut s, line);
    assert_eq!(s.state(), before);
  }
  run(&mut s, "replace grp = 'third' if x > 1");
  run(&mut s, "predict unseen, mean");
  run(&mut s, "predict uncertainty, pr se");
  run(&mut s, "predict bounds, pr interval");
  let ExecutionResult::Head(t) = run(&mut s, "head 43") else {
    panic!()
  };
  let mut unseen = 0;
  for row in t.rows {
    let missing = number(&row[1]) > 1.;
    unseen += usize::from(missing);
    assert_eq!(row[8..].len(), 5);
    assert!(row[8..].iter().all(|c| (*c == CellValue::Null) == missing));
  }
  assert!(unseen > 0);
  run(&mut s, "replace grp = 'first'");
  run(&mut s, "predict bad, pr interval");
  run(&mut s, "drop x");
  assert!(matches!(
    fail(&mut s, "predict other, pr"),
    RuntimeError::PredictUnknownVariable { .. }
  ));
}

#[test]
fn endpoint_rounding_invalid_rows_and_identification_failures_clear_only_the_current_fit() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *, 1 AS single, 'bad' AS text_col,
    CASE WHEN x > 1 THEN 1.0000000000000000001 ELSE 0.25 END::DECIMAL(25,19) AS invalid,
    CASE WHEN x > 1 THEN 0.9999999999999999999 ELSE 0.25 END::DECIMAL(25,19) AS rounded,
    CASE WHEN x > 1 THEN 1.0000000000000000000 ELSE y END::DECIMAL(25,19) AS valid
    FROM active""" into prep"#,
  );
  let good = "fracreg probit valid x d, noconstant";
  let ExecutionResult::Fractional(f) = run(&mut s, good) else {
    panic!()
  };
  assert!(!f.include_intercept);
  assert!(f.one_count > 3);
  run(&mut s, "regress y x d");
  run(&mut s, "estimates store reference");
  for line in [
    "fracreg logit invalid x",
    "fracreg logit rounded x",
    "fracreg probit single x",
    "fracreg logit x d",
    "fracreg probit y x, cluster(single)",
    "fracreg logit y x text_col",
    "fracreg probit y missing_column",
    "fracreg logit y x single",
  ] {
    run(&mut s, good);
    let mut before = s.state();
    before.estimation = None;
    let error = fail(&mut s, line);
    assert!(
      matches!(error, RuntimeError::FractionalFailed(_)),
      "{line}: {error}"
    );
    assert_eq!(s.state(), before);
  }
  assert_eq!(
    fail(&mut Session::new(), good),
    RuntimeError::NoActiveDataset { command: "fracreg" }
  );
}

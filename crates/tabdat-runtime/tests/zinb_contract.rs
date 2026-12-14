mod zero_inflated;
use tabdat_domain::{CellValue, ExecutionResult};
use zero_inflated::{execute, fail, loaded};

#[test]
fn eight_current_row_predictions_match_r_and_preserve_the_fit() {
  for (model, reference) in [
    (
      "zip",
      include_str!("../../tabdat-stats/tests/fixtures/zero_inflated/poisson_pred.csv"),
    ),
    (
      "zinb",
      include_str!("../../tabdat-stats/tests/fixtures/zero_inflated/negbin_pred.csv"),
    ),
  ] {
    let mut s = loaded();
    execute(
      &mut s,
      &format!("{model} y x w, inflate(z x) cluster(unit)"),
    );
    let fit = s.state().estimation;
    let gof = execute(&mut s, "estat gof");
    execute(&mut s, "drop unit");
    for (i, kind) in [
      "",
      ", n",
      ", pr",
      ", pmf(0)",
      ", pmf(2)",
      ", cdf(2)",
      ", residuals",
      ", pearson",
    ]
    .iter()
    .enumerate()
    {
      execute(&mut s, &format!("predict result{i}{kind}"));
    }
    let ExecutionResult::Head(table) = execute(&mut s, "head 500") else {
      panic!("rows")
    };
    assert_eq!(table.rows.len(), 480);
    for row in reference.lines().skip(1) {
      let fields: Vec<_> = row.split(',').collect();
      let i: usize = fields[0].parse().unwrap();
      for j in 0..8 {
        let CellValue::Float(actual) = table.rows[i][4 + j] else {
          panic!("missing {i},{j}")
        };
        let expected: f64 = fields[1 + j].parse().unwrap();
        assert!(
          (actual - expected).abs() < 2e-8,
          "{model} row {i} field {j}: {actual} vs {expected}"
        );
      }
    }
    execute(&mut s, "replace x = 0");
    execute(&mut s, "drop y");
    execute(&mut s, "predict new_xb, xb");
    execute(&mut s, "predict new_mean, n");
    let ExecutionResult::Head(changed) = execute(&mut s, "head 1") else {
      panic!("current")
    };
    assert_ne!(changed.rows[0][11], table.rows[0][4]);
    assert_ne!(changed.rows[0][12], table.rows[0][5]);
    assert_eq!(s.state().estimation, fit);
    assert_eq!(execute(&mut s, "estat gof"), gof);
    let saved = s.state();
    fail(&mut s, "predict failure, residuals");
    assert_eq!(s.state(), saved);
  }
}

#[test]
fn prediction_errors_preserve_the_dataset_and_missingness_is_local() {
  let mut s = loaded();
  execute(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER () AS i,* FROM active
    UNION ALL SELECT 0,1,.2,1,NULL,1
    UNION ALL SELECT 481,NULL,.1,0,-.3,2
    ) ORDER BY i""" into missing"#,
  );
  execute(&mut s, "zinb y x w, inflate(z x) robust");
  execute(&mut s, "predict fitted, n");
  execute(&mut s, "predict residual, residuals");
  let ExecutionResult::Head(table) = execute(&mut s, "head 500") else {
    panic!("rows")
  };
  assert_eq!(table.rows[0][6..], [CellValue::Null, CellValue::Null]);
  assert!(matches!(table.rows[481][6], CellValue::Float(_)));
  assert_eq!(table.rows[481][7], CellValue::Null);
  let saved = s.state();
  for line in [
    "predict FITTED, n",
    "predict bad, deviance",
    "predict bad, pmf(2) se",
    "predict bad, n interval",
    "predict bad, pmf(x)",
    "predict bad, pr se",
    "estat margins",
    "estat gof, group(10)",
    "test x = 0",
    "lincom x",
  ] {
    fail(&mut s, line);
    assert_eq!(s.state(), saved, "{line}");
  }
  execute(&mut s, "replace y = -1");
  let saved = s.state();
  assert!(
    fail(&mut s, "predict invalid, pearson")
      .to_string()
      .contains("current outcome")
  );
  assert_eq!(s.state(), saved);
  execute(&mut s, "replace z = 10000");
  let saved = s.state();
  assert!(
    fail(&mut s, "predict overflow, n")
      .to_string()
      .contains("unrepresentable")
  );
  assert_eq!(s.state(), saved);
}

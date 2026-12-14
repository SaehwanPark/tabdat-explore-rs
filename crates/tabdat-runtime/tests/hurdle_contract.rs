mod zero_inflated;
use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_runtime::{RuntimeError, Session};
use zero_inflated::{execute, fail, loaded};

#[test]
fn hurdle_selects_the_joint_sample_and_separates_the_two_estimation_families() {
  let mut empty = Session::new();
  assert_eq!(
    fail(&mut empty, "hurdle y x, positive(z)"),
    RuntimeError::NoActiveDataset { command: "hurdle" }
  );
  assert!(empty.initialized_capabilities().is_empty());
  for (law, family, parameters) in [
    ("", EstimationFamily::HurdlePoisson, 6),
    (" nb2", EstimationFamily::HurdleNegativeBinomial, 7),
  ] {
    let mut s = loaded();
    execute(
      &mut s,
      r#"sql """SELECT * FROM (
      SELECT row_number() OVER () AS i,y,x,w,z,
      CAST('9007199254740993.' || lpad(unit::VARCHAR,2,'0') AS DECIMAL(38,2)) AS g
      FROM active
      UNION ALL SELECT 0,-1,.2,1,NULL,NULL
      UNION ALL SELECT 481,NULL,.5,0,-.2,NULL
      UNION ALL SELECT 482,1,'NaN'::DOUBLE,1,.8,NULL
      ) ORDER BY i""" into cohort"#,
    );
    execute(&mut s, "label variable z \"Participation\"");
    let mut before = s.state();
    let ExecutionResult::Hurdle(fit) = execute(
      &mut s,
      &format!("hurdle y x w, positive(z x){law} cluster(g)"),
    ) else {
      panic!("fit")
    };
    assert!(fit.is_hurdle());
    assert!(fit.inflate_predictors.is_empty());
    assert_eq!(fit.positive_predictors, ["z", "x"]);
    assert_eq!(fit.cluster.as_ref().unwrap().group_count, 60);
    let sample = fit.sample.as_ref().unwrap();
    assert_eq!(sample.retained_indices, (1..=480).collect::<Vec<usize>>());
    assert_eq!(
      (sample.total_observations, sample.dropped_observations),
      (483, 3)
    );
    assert_eq!(s.state().estimation.as_ref().unwrap().family(), family);
    before.estimation = Some(EstimationState::HurdleFit(fit.clone()));
    let ExecutionResult::Table(gof) = execute(&mut s, "estat gof") else {
      panic!("gof")
    };
    assert_eq!(gof.rows.len(), parameters + 3);
    assert_eq!(s.state(), before);
    for line in [
      "predict expected, n",
      "predict number, positive",
      "predict err, residuals",
    ] {
      execute(&mut s, line);
    }
    let ExecutionResult::Head(rows) = execute(&mut s, "head 500") else {
      panic!("rows")
    };
    assert!(rows.rows[0][6..].iter().all(|c| *c == CellValue::Null));
    assert!(rows.rows[482][6..].iter().all(|c| *c == CellValue::Null));
    assert!(matches!(
      rows.rows[481][6..],
      [CellValue::Float(_), CellValue::Float(_), CellValue::Null]
    ));
    let ExecutionResult::Hurdle(other) = execute(
      &mut s,
      &format!("hurdle y x w, positive(z x){law} robust noconstant"),
    ) else {
      panic!("robust")
    };
    assert!(other.robust && !other.include_intercept);
    assert_eq!(other.coefficients.len(), parameters - 2);
    assert_eq!(other.log_likelihood_null, None);
  }
}

#[test]
fn hurdle_prediction_on_current_rows_matches_r_and_retains_diagnostics() {
  for (law, reference) in [
    (
      "",
      include_str!("../../tabdat-stats/tests/fixtures/hurdle/poisson_pred.csv"),
    ),
    (
      " nb2",
      include_str!("../../tabdat-stats/tests/fixtures/hurdle/negbin_pred.csv"),
    ),
  ] {
    let mut s = loaded();
    execute(
      &mut s,
      &format!("hurdle y x w, positive(z x){law} cluster(unit)"),
    );
    let fit = s.state().estimation;
    let gof = execute(&mut s, "estat gof");
    execute(&mut s, "drop unit");
    for (i, kind) in [
      "",
      ", n",
      ", pr",
      ", positive",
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
      for j in 0..9 {
        let CellValue::Float(actual) = table.rows[i][4 + j] else {
          panic!("missing {i} {j}")
        };
        let expected: f64 = fields[j + 1].parse().unwrap();
        assert!(
          (actual - expected).abs() < 2e-8,
          "{law} {i} {j} {actual} {expected}"
        );
      }
    }
    execute(&mut s, "drop y");
    execute(&mut s, "replace z = 0");
    execute(&mut s, "predict new_pr, pr");
    execute(&mut s, "predict new_pos, positive");
    let ExecutionResult::Head(changed) = execute(&mut s, "head 1") else {
      panic!("current")
    };
    assert_ne!(changed.rows[0][12], table.rows[0][6]);
    assert_eq!(changed.rows[0][13], table.rows[0][7]);
    assert_eq!(s.state().estimation, fit);
    assert_eq!(execute(&mut s, "estat gof"), gof);
  }
}

#[test]
fn failed_hurdle_estimation_clears_only_active_inference() {
  let mut s = loaded();
  execute(
    &mut s,
    r#"sql """SELECT *,CASE WHEN row_number() OVER () = 1 THEN NULL ELSE unit END AS missing_key,
    CAST('1.000000000000000001' AS DECIMAL(38,18)) AS fractional, 1 AS single_group,
    CASE WHEN y>0 THEN 0 ELSE w END AS only_zero FROM active""" into inputs"#,
  );
  execute(&mut s, "regress y x w");
  execute(&mut s, "estimates store baseline");
  for (line, message) in [
    (
      "hurdle y x, positive(z) cluster(missing_key)",
      "complete finite cluster",
    ),
    (
      "hurdle y x, positive(z) cluster(single_group)",
      "two clusters",
    ),
    ("hurdle y y, positive(z)", "outcome"),
    ("hurdle y x, positive(z y)", "outcome"),
    (
      "hurdle fractional x, positive(z)",
      "exact nonnegative integer",
    ),
    ("hurdle y x, positive(z z)", "duplicate parameter"),
    ("hurdle y only_zero, positive(z)", "rank"),
  ] {
    execute(&mut s, "hurdle y x w, positive(z x)");
    let mut before = s.state();
    before.estimation = None;
    let error = fail(&mut s, line).to_string();
    assert!(error.contains(message), "{line}: {error}");
    assert_eq!(s.state(), before);
  }
}

#[test]
fn positive_predictions_require_hurdle_and_all_prediction_errors_are_atomic() {
  let mut s = loaded();
  for line in ["regress y x w", "zip y x w, inflate(z x)"] {
    execute(&mut s, line);
    let before = s.state();
    assert!(
      fail(&mut s, "predict conditional, positive")
        .to_string()
        .contains("requires")
    );
    assert_eq!(s.state(), before);
  }
  execute(&mut s, "hurdle y x w, positive(z x)");
  let before = s.state();
  for line in [
    "predict X, positive",
    "predict bad, deviance",
    "predict bad, pmf(2) se",
    "predict bad, n interval",
    "predict bad, cdf(x)",
    "predict bad, pr se",
    "estat gof, group(10)",
    "test x = 0",
    "lincom x",
  ] {
    fail(&mut s, line);
    assert_eq!(s.state(), before, "{line}");
  }
  execute(&mut s, "replace y = -1");
  let before = s.state();
  assert!(
    fail(&mut s, "predict invalid, pearson")
      .to_string()
      .contains("current outcome")
  );
  assert_eq!(s.state(), before);
  execute(&mut s, "replace z = 10000");
  let before = s.state();
  assert!(
    fail(&mut s, "predict underflow, n")
      .to_string()
      .contains("unrepresentable")
  );
  assert_eq!(s.state(), before);
}

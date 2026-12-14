mod zero_inflated;
use tabdat_domain::{EstimationFamily, EstimationState, ExecutionResult};
use tabdat_runtime::{RuntimeError, Session};
use zero_inflated::{execute, fail, loaded};

#[test]
fn both_inflated_families_require_data_before_engine_initialization() {
  let mut s = Session::new();
  for command in ["zip", "zinb"] {
    assert_eq!(
      fail(&mut s, &format!("{command} y x, inflate(z)")),
      RuntimeError::NoActiveDataset { command }
    );
    assert!(s.initialized_capabilities().is_empty());
    assert!(s.state().estimation.is_none());
  }
}

#[test]
fn exact_groups_and_joint_complete_cases_retain_order_and_independent_equation_names() {
  for (cmd, family) in [
    ("zip", EstimationFamily::ZeroInflatedPoisson),
    ("zinb", EstimationFamily::ZeroInflatedNegativeBinomial),
  ] {
    let mut s = loaded();
    execute(
      &mut s,
      r#"sql """SELECT * FROM (
      SELECT row_number() OVER () AS i,y,x,w,z,
        CAST('9007199254740993.' || lpad(unit::VARCHAR,2,'0') AS DECIMAL(38,2)) AS g
      FROM active
      UNION ALL SELECT 0,1,.2,1,NULL,NULL
      UNION ALL SELECT 481,NULL,.5,0,-.2,NULL
      UNION ALL SELECT 482,1,'NaN'::DOUBLE,1,.8,NULL
      UNION ALL SELECT 483,1,NULL,0,1,NULL
      ) ORDER BY i""" into cohort"#,
    );
    execute(&mut s, "regress y x w");
    execute(&mut s, "estimates store base");
    execute(&mut s, "label variable z \"Inflation variable\"");
    let mut before = s.state();
    let ExecutionResult::ZeroInflated(result) =
      execute(&mut s, &format!("{cmd} y x w, inflate(z x) cluster(g)"))
    else {
      panic!("fit")
    };
    assert_eq!(result.cluster.as_ref().unwrap().group_count, 60);
    assert_eq!(result.predictors, ["x", "w"]);
    assert_eq!(result.inflate_predictors, ["z", "x"]);
    let sample = result.sample.as_ref().unwrap();
    assert_eq!(sample.retained_indices, (1..=480).collect::<Vec<usize>>());
    assert_eq!(
      (sample.total_observations, sample.dropped_observations),
      (484, 4)
    );
    assert_eq!(s.state().estimation.as_ref().unwrap().family(), family);
    before.estimation = Some(EstimationState::ZeroInflatedFit(result.clone()));
    assert_eq!(s.state(), before);
    let ExecutionResult::Table(gof) = execute(&mut s, "estat gof") else {
      panic!("gof")
    };
    assert_eq!(gof.headers, ["Metric", "Value"]);
    assert_eq!(gof.rows.len(), if cmd == "zip" { 9 } else { 10 });
    assert_eq!(s.state(), before);
    let ExecutionResult::ZeroInflated(other) = execute(
      &mut s,
      &format!("{cmd} y x w, inflate(z x) robust noconstant"),
    ) else {
      panic!("robust")
    };
    assert!(!other.include_intercept && other.robust);
    assert_eq!(other.log_likelihood_null, None);
    assert_eq!(other.coefficients.len(), result.coefficients.len() - 2);
  }
}

#[test]
fn invalid_design_count_and_missing_key_fail_before_publishing_a_new_fit() {
  let mut s = loaded();
  execute(
    &mut s,
    r#"sql """SELECT *, CASE WHEN row_number() OVER () = 1 THEN NULL ELSE unit END AS missing_key,
    CAST('1.000000000000000001' AS DECIMAL(38,18)) AS fractional, DATE '2021-01-01' AS bad,
    1 AS singleton FROM active""" into bad_cases"#,
  );
  execute(&mut s, "regress y x w");
  execute(&mut s, "estimates store base");
  execute(&mut s, "label variable x \"Original x\"");
  for (command, message) in [
    (
      "zip y x, inflate(z) cluster(missing_key)",
      "complete finite cluster",
    ),
    ("zinb y x, inflate(absent)", "unknown variable"),
    ("zip y x, inflate(bad)", "numeric variable"),
    (
      "zinb y x, inflate(z) cluster(bad)",
      "numeric, text or boolean",
    ),
    ("zip y x, inflate(z) cluster(singleton)", "two clusters"),
    ("zinb fractional x, inflate(z)", "exact nonnegative integer"),
    ("zip y x, inflate(z z)", "duplicate parameter"),
  ] {
    execute(&mut s, "zip y x w, inflate(z x)");
    let mut expected = s.state();
    expected.estimation = None;
    let error = fail(&mut s, command).to_string();
    assert!(error.contains(message), "{command} {error}");
    assert_eq!(s.state(), expected);
  }
}

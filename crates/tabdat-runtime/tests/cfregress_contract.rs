use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::{CfRegressCommand, Command, parse_command};
use tabdat_runtime::{RuntimeError, Session};

#[test]
fn parsed_cfregress_requires_an_active_dataset() {
  let command = parse_command("cfregress cost age bmi, endog(hours) iv(distance policy)")
    .expect("cfregress parser contract");

  assert_eq!(
    command,
    Command::CfRegress {
      command: CfRegressCommand {
        outcome: "cost".to_string(),
        exogenous: vec!["age".to_string(), "bmi".to_string()],
        endogenous: "hours".to_string(),
        instruments: vec!["distance".to_string(), "policy".to_string()],
        robust: false,
        cluster_variable: None,
        include_intercept: true,
      },
    }
  );

  let mut session = Session::new();

  assert_eq!(
    session.execute(command).unwrap_err(),
    RuntimeError::NoActiveDataset {
      command: "cfregress"
    }
  );
}

#[test]
fn parsed_cfregress_with_cluster_and_noconstant_requires_an_active_dataset() {
  let command =
    parse_command("cfregress cost, endog(hours) iv(distance) cluster(group_id) noconstant")
      .expect("cfregress parser contract");

  assert_eq!(
    command,
    Command::CfRegress {
      command: CfRegressCommand {
        outcome: "cost".to_string(),
        exogenous: vec![],
        endogenous: "hours".to_string(),
        instruments: vec!["distance".to_string()],
        robust: false,
        cluster_variable: Some("group_id".to_string()),
        include_intercept: false,
      },
    }
  );

  let mut session = Session::new();

  assert_eq!(
    session.execute(command).unwrap_err(),
    RuntimeError::NoActiveDataset {
      command: "cfregress"
    }
  );
}

fn execute(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn fail(s: &mut Session, line: &str) -> RuntimeError {
  s.execute(parse_command(line).unwrap()).unwrap_err()
}

fn loaded() -> Session {
  let mut s = Session::new();
  let file = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/control_function/inputs.csv"
  );
  execute(&mut s, &format!("use \"{file}\""));
  s
}

#[test]
fn cfregress_two_retained_equations_use_one_sample_and_exact_groups() {
  let mut s = loaded();
  execute(
    &mut s,
    r#"sql """SELECT * FROM (
    SELECT row_number() OVER () AS i,y,w AS cf_residual,x,z,q,
      CAST('9007199254740993.' || lpad(id::VARCHAR,2,'0') AS DECIMAL(38,2)) AS g
    FROM active
    UNION ALL SELECT 0,NULL,0.1,1,0.5,1,NULL
    UNION ALL SELECT 121,3,0.1,1,NULL,1,NULL
    UNION ALL SELECT 122,3,0.1,'NaN'::DOUBLE,0.5,1,NULL
    ) ORDER BY i""" into cohort"#,
  );
  execute(&mut s, "regress y x");
  execute(&mut s, "estimates store base");
  execute(&mut s, "label variable cf_residual \"Program covariate\"");
  let mut expected = s.state();
  let ExecutionResult::ControlFunction(r) = execute(
    &mut s,
    "cfregress y cf_residual, endog(x) iv(z q) cluster(g)",
  ) else {
    panic!("fit")
  };
  assert_eq!(
    r.sample.as_ref().unwrap().retained_indices,
    (1..=120).collect::<Vec<_>>()
  );
  assert_eq!(r.sample.as_ref().unwrap().dropped_observations, 3);
  assert_eq!(r.cluster.as_ref().unwrap().group_count, 24);
  assert_eq!(r.coefficients[3].name, "cf_residual_2");
  assert!((r.coefficients[3].standard_error - 0.121546783598783).abs() < 1e-11);
  assert_eq!(
    s.state().estimation.as_ref().unwrap().family(),
    EstimationFamily::ControlFunction
  );
  expected.estimation = Some(EstimationState::ControlFunctionFit(r.clone()));
  let first = execute(&mut s, "estat firststage");
  let endogenous = execute(&mut s, "estat endogenous");
  assert_eq!(s.state(), expected);
  let ExecutionResult::Table(f) = &first else {
    panic!("first stage")
  };
  assert_eq!(f.headers, ["Variable", "Metric", "Value"]);
  assert_eq!(f.rows.len(), 18);
  assert_eq!(
    f.rows[1][2],
    CellValue::Float(r.first_stage_coefficients[0].standard_error)
  );
  assert_eq!(f.rows[16][2], CellValue::SignedInteger(120));
  let ExecutionResult::Table(e) = &endogenous else {
    panic!("residual test")
  };
  assert_eq!(e.headers, ["Test", "Metric", "Value"]);
  assert_eq!(e.rows[0][2], CellValue::Text("cf_residual_2".into()));
  assert_eq!(
    e.rows[2][2],
    CellValue::Float(r.coefficients[3].standard_error)
  );
  assert_eq!(e.rows[8][2], CellValue::Text("normal".into()));
  assert_eq!(e.rows[9][2], CellValue::Text("not_available".into()));
  execute(&mut s, "drop g");
  execute(&mut s, "predict fitted");
  execute(&mut s, "predict resid, residuals");
  let ExecutionResult::Head(table) = execute(&mut s, "head 123") else {
    panic!("rows")
  };
  assert!(matches!(table.rows[0][6], CellValue::Float(_)));
  assert_eq!(table.rows[0][7], CellValue::Null);
  for row in &table.rows[121..] {
    assert_eq!(row[6..], [CellValue::Null, CellValue::Null]);
  }
  for (line, row) in
    include_str!("../../tabdat-stats/tests/fixtures/control_function/included_pred.csv")
      .lines()
      .skip(1)
      .zip(&table.rows[1..121])
  {
    for (value, cell) in line.split(',').zip(&row[6..]) {
      let CellValue::Float(actual) = cell else {
        panic!("missing prediction")
      };
      assert!((actual - value.parse::<f64>().unwrap()).abs() < 1e-11);
    }
  }
  execute(&mut s, "replace z = 0");
  execute(&mut s, "drop y");
  execute(&mut s, "predict now, xb");
  let ExecutionResult::Head(changed) = execute(&mut s, "head 2") else {
    panic!("current rows")
  };
  assert_ne!(changed.rows[1][7], table.rows[1][6]);
  assert_eq!(execute(&mut s, "estat firststage"), first);
  assert_eq!(execute(&mut s, "estat endogenous"), endogenous);
  for invalid in [
    "predict bad, residuals",
    "predict bad, pr",
    "predict NOW, xb",
    "estat overid",
  ] {
    let expected = s.state();
    fail(&mut s, invalid);
    assert_eq!(s.state(), expected);
  }
}

#[test]
fn cfregress_failure_clears_last_fit_only_and_preserves_saved_models() {
  let mut s = loaded();
  execute(
    &mut s,
    r#"sql """SELECT *, CASE WHEN id=2 THEN NULL ELSE id END AS bad,
    'a' AS singleton, x AS perfect FROM active""" into bad_cases"#,
  );
  execute(&mut s, "regress y x w");
  execute(&mut s, "estimates store ols");
  for (cmd, msg) in [
    (
      "cfregress y w, endog(x) iv(z) cluster(bad)",
      "complete cluster",
    ),
    (
      "cfregress y w, endog(x) iv(z) cluster(singleton)",
      "two clusters",
    ),
    (
      "cfregress y missing, endog(x) iv(absent)",
      "missing, absent",
    ),
    ("cfregress y, endog(x) iv(singleton)", "numeric"),
    ("cfregress y w, endog(x) iv(perfect)", "perfect"),
    ("cfregress y w, endog(x) iv(z w)", "repeated"),
  ] {
    let ExecutionResult::ControlFunction(fit) =
      execute(&mut s, "cfregress y w, endog(x) iv(z q) robust noconstant")
    else {
      panic!("no constant")
    };
    assert!(fit.robust && !fit.include_intercept);
    let mut expected = s.state();
    expected.estimation = None;
    let e = fail(&mut s, cmd).to_string();
    assert!(e.contains(msg), "{e}");
    assert_eq!(s.state(), expected);
    fail(&mut s, "estat endogenous");
  }
  execute(&mut s, "ivregress 2sls y w, endog(x) iv(z)");
  assert!(matches!(
    execute(&mut s, "estat firststage"),
    ExecutionResult::FirstStage(_)
  ));
  assert!(matches!(
    execute(&mut s, "estat endogenous"),
    ExecutionResult::WuHausman(_)
  ));
}

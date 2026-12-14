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

fn error(s: &mut Session, line: &str) -> String {
  s.execute(parse_command(line).unwrap())
    .unwrap_err()
    .to_string()
}

#[test]
fn regularized_models_require_an_active_dataset() {
  let mut s = Session::new();
  for command in ["lasso", "ridge", "elasticnet", "postlasso"] {
    assert_eq!(
      s.execute(parse_command(&format!("{command} linear y x")).unwrap())
        .unwrap_err(),
      RuntimeError::NoActiveDataset { command }
    );
  }
}

#[test]
fn current_row_prediction_uses_every_candidate_but_the_refit_uses_selected_columns() {
  for (kind, family) in [
    ("lasso", EstimationFamily::Lasso),
    ("ridge", EstimationFamily::Ridge),
    ("elasticnet", EstimationFamily::Elasticnet),
    ("postlasso", EstimationFamily::Postlasso),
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
    run(&mut s, "regress y x");
    run(&mut s, "estimates store reference");
    run(&mut s, "label variable x \"X column\"");
    let mut before = s.state();
    let ExecutionResult::Regularized(fit) =
      run(&mut s, &format!("{kind} linear y x z w, alpha(0.55)"))
    else {
      panic!()
    };
    assert_eq!(s.state().estimation.as_ref().unwrap().family(), family);
    let sample = fit.sample.as_ref().unwrap();
    assert_eq!(
      (sample.total_observations, sample.dropped_observations),
      (20, 4)
    );
    assert_eq!(sample.retained_indices, (1..=16).collect::<Vec<_>>());
    before.estimation = Some(EstimationState::RegularizedFit(fit.clone()));
    assert_eq!(s.state(), before);
    run(&mut s, "predict fitted");
    run(&mut s, "predict resid, residuals");
    let ExecutionResult::Head(t) = run(&mut s, "head 20") else {
      panic!()
    };
    let row = &t.rows[0];
    let CellValue::Float(estimate) = row[5] else {
      panic!()
    };
    let expected = fit
      .coefficients
      .iter()
      .map(|c| {
        c.value
          * match c.name.as_str() {
            "intercept" | "w" => 1.,
            "x" => 2.,
            "z" => 5.,
            _ => panic!(),
          }
      })
      .sum::<f64>();
    assert!((estimate - expected).abs() < 1e-11);
    assert_eq!(row[6], CellValue::Null);
    assert_eq!(t.rows[17][5], CellValue::Null);
    assert_eq!(t.rows[19][6], CellValue::Null);
    assert_eq!(t.rows[18][5] == CellValue::Null, kind != "postlasso");
    let before = s.state();
    for line in [
      "predict fitted",
      "predict bad, pr",
      "predict bad, pr interval",
    ] {
      error(&mut s, line);
      assert_eq!(s.state(), before);
    }
    run(&mut s, "drop y");
    run(&mut s, "replace x = 100");
    run(&mut s, "predict current, xb");
    let ExecutionResult::Head(t) = run(&mut s, "head 1") else {
      panic!()
    };
    let CellValue::Float(xb) = t.rows[0].last().unwrap() else {
      panic!()
    };
    assert!((xb - estimate - 98. * fit.coefficients[1].value).abs() < 1e-10);
    error(&mut s, "predict no_response, residuals");
    run(&mut s, "drop z");
    if kind == "postlasso" {
      assert_eq!(fit.selected_predictors, ["x", "w"]);
      run(&mut s, "predict after_drop");
    } else {
      error(&mut s, "predict also_missing");
    }
    assert_eq!(s.state().estimation.as_ref().unwrap().family(), family);
  }
}

#[test]
fn intercept_only_refit_keeps_the_original_complete_case_sample() {
  let mut s = sample();
  run(
    &mut s,
    "sql SELECT y,CASE WHEN x=2 THEN NULL ELSE x END AS x FROM active into incomplete",
  );
  let ExecutionResult::Regularized(fit) = run(&mut s, "postlasso linear y x, robust alpha(1000)")
  else {
    panic!()
  };
  assert!(fit.selected_predictors.is_empty());
  assert_eq!(fit.observation_count, 15);
  assert_eq!(fit.residual_df, Some(14));
  run(&mut s, "drop x");
  run(&mut s, "predict intercept_prediction");
  let ExecutionResult::Head(t) = run(&mut s, "head 16") else {
    panic!()
  };
  assert_eq!(t.rows.len(), 16);
  for row in t.rows {
    let CellValue::Float(v) = row[1] else {
      panic!()
    };
    assert!((v - fit.coefficients[0].value).abs() < 1e-13);
  }
}

#[test]
fn failed_refits_clear_active_inference_without_changing_data_or_saved_reports() {
  let mut s = sample();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store reference");
  for line in [
    "lasso linear y missing_column",
    "lasso linear y x x",
    "ridge linear y y",
    "elasticnet linear y x, alpha(1e500)",
    "postlasso linear y x, noconstant alpha(1000)",
  ] {
    run(&mut s, "ridge linear y x z, noconstant");
    let mut before = s.state();
    before.estimation = None;
    error(&mut s, line);
    assert_eq!(s.state(), before);
    error(&mut s, "predict no_model");
  }
}

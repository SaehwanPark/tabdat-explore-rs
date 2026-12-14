use tabdat_domain::{CellValue, EstimationFamily, EstimationState, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

const CLUSTER: &str = "sqreg y x z, quantiles(.25 .5 .75) seed(918273) reps(8) cluster(group)";

fn run(s: &mut Session, command: &str) -> ExecutionResult {
  s.execute(parse_command(command).unwrap()).unwrap()
}

fn session() -> Session {
  let mut s = Session::new();
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/cluster-quantile-bootstrap/inputs.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  run(&mut s, "label variable x \"scaled predictor\"");
  s
}

#[test]
fn common_rows_are_retained_until_replaced_and_inference_errors_are_read_only() {
  let mut s = session();
  run(&mut s, "regress y x z");
  let data = s.state();
  let ExecutionResult::JointQuantile(report) = run(&mut s, CLUSTER) else {
    panic!("missing quantile report")
  };
  assert!(s.last_regression().is_none());
  let fitted = s.state();
  assert_eq!(fitted.active_dataset, data.active_dataset);
  assert_eq!(fitted.labels, data.labels);
  let model = fitted.estimation.as_ref().unwrap();
  assert_eq!(model.family(), EstimationFamily::Quantile);
  let EstimationState::JointQuantileFit(fit) = model else {
    panic!("missing retained fit")
  };
  assert_eq!(fit.report, *report);
  let sample = report.bootstrap.sample.as_ref().unwrap();
  assert_eq!(sample.retained_indices, (0..100).collect::<Vec<_>>());
  assert_eq!(sample.dropped_observations, 3);
  assert_eq!(sample.total_observations, 103);
  let groups = sample.cluster_groups.as_ref().unwrap();
  assert_eq!(groups.len(), 100);
  assert_eq!(
    groups
      .iter()
      .collect::<std::collections::HashSet<_>>()
      .len(),
    20
  );
  let sizes = groups
    .chunk_by(|a, b| a == b)
    .map(<[_]>::len)
    .collect::<Vec<_>>();
  assert_eq!(sizes, [4, 5, 6, 5].repeat(5));

  for command in [
    "test q25__x = q75__x",
    "lincom q75__x - q25__x + 1",
    "bootstrap y x z, quantiles(.25 .75) reps(4) seed(7) contrast(x)",
  ] {
    run(&mut s, command);
    assert_eq!(s.state(), fitted, "{command}");
  }
  for command in [
    "test (q25__x = q75__x) (q25__x = q75__x)",
    "test q10__x = 0",
    "lincom q25__x - q25__x",
    "lincom x",
    "lincom q50__x, hr",
    "predict nope",
    "predict nope, equation(q10) xb",
    "predict x, equation(q50) xb",
    "predict nope, equation(q50) posterior_predictive interval",
  ] {
    assert!(
      s.execute(parse_command(command).unwrap()).is_err(),
      "{command}"
    );
    assert_eq!(s.state(), fitted, "{command}");
  }
  run(&mut s, "drop group y");
  run(&mut s, "replace x = 2");
  run(&mut s, "replace z = 0");
  run(&mut s, "predict m, equation(q25) xb interval");
  let ExecutionResult::Head(h) = run(&mut s, "head 200") else {
    panic!()
  };
  let b = &report.bootstrap.coefficients;
  assert_eq!(h.rows.len(), 103);
  for row in h.rows {
    let CellValue::Float(xb) = row[3] else {
      panic!()
    };
    assert!((xb - b[0].estimate - 2. * b[1].estimate).abs() < 1e-12);
  }
  assert_eq!(s.state().estimation, fitted.estimation);
  let before = s.state();
  for cmd in [
    "predict m2, equation(q25) residuals",
    "predict m, equation(q50) xb interval",
  ] {
    assert!(s.execute(parse_command(cmd).unwrap()).is_err());
    assert_eq!(s.state(), before);
  }
}

#[test]
fn no_constant_obeys_current_x_and_failed_fit_clears_equations() {
  let mut s = session();
  let ExecutionResult::JointQuantile(fit) = run(
    &mut s,
    "sqreg y x z, quantiles(.25 .75) seed(7) reps(4) noconstant",
  ) else {
    panic!()
  };
  assert_eq!(fit.inference_df, 99);
  assert_eq!(
    fit.bootstrap.covariance_parameter_names,
    ["q25__x", "q25__z", "q75__x", "q75__z"]
  );
  let mut kept = (0..100).collect::<Vec<_>>();
  kept.push(102);
  assert_eq!(
    fit.bootstrap.sample.as_ref().unwrap().retained_indices,
    kept
  );
  run(&mut s, "replace z = 0");
  run(&mut s, "predict p, equation(q75) xb");
  run(&mut s, "predict se, equation(q75) xb se");
  let ExecutionResult::Head(h) = run(&mut s, "head 200") else {
    panic!()
  };
  let bx = &fit.bootstrap.coefficients[2];
  for row in h.rows {
    if row[2] == CellValue::Null {
      assert_eq!(row[5..], [CellValue::Null, CellValue::Null]);
      continue;
    }
    let (CellValue::Float(x), CellValue::Float(p), CellValue::Float(se)) =
      (&row[2], &row[5], &row[6])
    else {
      panic!()
    };
    assert!((p - x * bx.estimate).abs() < 1e-12);
    assert!((se - x.abs() * bx.standard_error).abs() < 1e-12);
  }
  let before = s.state();
  assert!(s.execute(parse_command(CLUSTER).unwrap()).is_err());
  assert!(s.state().estimation.is_none());
  assert_eq!(s.state().active_dataset, before.active_dataset);
  assert_eq!(s.state().labels, before.labels);
  assert!(s.execute(parse_command("lincom q25__x").unwrap()).is_err());
  run(&mut s, "qreg y x");
  assert!(matches!(
    s.state().estimation,
    Some(EstimationState::QuantileFit(_))
  ));
}

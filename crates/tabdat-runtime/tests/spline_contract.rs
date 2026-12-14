use tabdat_domain::{CellValue, ExecutionResult};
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
    "/../tabdat-stats/tests/fixtures/linear_prediction/design.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}
fn fail(s: &mut Session, line: &str) -> RuntimeError {
  let before = s.state();
  let signature = run(s, "datasignature");
  let error = s.execute(parse_command(line).unwrap()).unwrap_err();
  assert_eq!(s.state(), before);
  assert_eq!(run(s, "datasignature"), signature);
  error
}
fn rows(s: &mut Session) -> Vec<Vec<CellValue>> {
  let ExecutionResult::Head(h) = run(s, "head 50") else {
    panic!()
  };
  h.rows
}
fn value(cell: &CellValue) -> f64 {
  let CellValue::Float(x) = cell else {
    panic!("expected DOUBLE, received {cell:?}")
  };
  *x
}

#[test]
fn multi_column_basis_tracks_order_missingness_keys_labels_and_named_table() {
  let mut s = sample();
  run(&mut s, "regress y w");
  run(
    &mut s,
    r#"sql """
    SELECT g,id,CAST(CASE WHEN id=1 THEN NULL WHEN id=2 THEN 'Inf'::DOUBLE
      WHEN id=3 THEN 'NaN'::DOUBLE WHEN id=4 THEN '-Inf'::DOUBLE
      ELSE id%9-4 END AS DOUBLE) AS "school years"
    FROM active ORDER BY id DESC""" into spline_data"#,
  );
  run(&mut s, "panel g id");
  run(&mut s, "label variable id \"Original key\"");
  let before = s.state();
  assert!(before.estimation.is_some() && before.panel.is_some());
  let ExecutionResult::Mkspline(result) = run(
    &mut s,
    "mkspline b = `school years`, cubic knots(-3 -2 -1 0 1 2 3)",
  ) else {
    panic!()
  };
  assert_eq!(result.dataset, *s.active_dataset().unwrap());
  assert_eq!(result.source, "school years");
  assert_eq!(result.generated, ["b1", "b2", "b3", "b4", "b5", "b6"]);
  assert_eq!(result.knots, [-3., -2., -1., 0., 1., 2., 3.]);
  assert_eq!(
    (
      result.finite_rows,
      result.missing_rows,
      result.below_first,
      result.above_last
    ),
    (44, 4, 5, 5)
  );
  assert_eq!(s.state().estimation, before.estimation);
  assert_eq!(s.state().panel, before.panel);
  assert_eq!(s.state().labels, before.labels);
  assert!(
    result.dataset.columns[3..]
      .iter()
      .all(|c| c.data_type == "DOUBLE")
  );
  run(&mut s, r#"sql """SELECT id FROM active""" into ids"#);
  run(&mut s, "use spline_data");
  assert_eq!(s.state().panel, before.panel);
  let data = rows(&mut s);
  assert_eq!(data.len(), 48);
  for (i, row) in data.iter().enumerate() {
    let id = 48 - i;
    assert_eq!(row[1], CellValue::SignedInteger(id as i128));
    if id <= 4 {
      assert_eq!(row[3..], vec![CellValue::Null; 6]);
    } else {
      let x = (id % 9) as f64 - 4.;
      assert_eq!(value(&row[3]), x);
      let cube = |c: f64| (x - c).max(0.).powi(3);
      for (j, c) in [-3., -2., -1., 0., 1.].into_iter().enumerate() {
        let expected = (cube(c) - (3. - c) * cube(2.) + (2. - c) * cube(3.)) / 36.;
        assert!((value(&row[j + 4]) - expected).abs() < 1e-14);
      }
    }
  }
}

#[test]
fn regenerate_at_new_values_before_scoring_without_a_refit() {
  let mut s = sample();
  let basis = "mkspline f = id, cubic knots(8 16 24 32 40)";
  run(&mut s, basis);
  run(&mut s, "regress y f1 f2 f3 f4, robust");
  run(&mut s, "test f2 f3 f4");
  run(&mut s, "predict fit, xb interval");
  let fit = s.state().estimation;
  let data = rows(&mut s);
  run(
    &mut s,
    r#"sql """SELECT id FROM active WHERE id IN (1,4,12,32,42,48) ORDER BY id DESC""" into new_points"#,
  );
  run(&mut s, basis);
  run(&mut s, "predict mean, xb interval");
  assert_eq!(s.state().estimation, fit);
  let current = rows(&mut s);
  assert_eq!(current.len(), 6);
  for (row, id) in current.iter().zip([48, 42, 32, 12, 4, 1]) {
    assert_eq!(&row[1..], &data[id - 1][9..]);
  }
  run(&mut s, "drop if id > 0");
  let ExecutionResult::Mkspline(empty) = run(&mut s, "mkspline e = id, cubic knots(1 2 3)") else {
    panic!()
  };
  assert_eq!(empty.dataset.row_count, 0);
  assert_eq!(empty.finite_rows + empty.missing_rows, 0);
  assert_eq!(empty.generated, ["e1", "e2"]);
}

#[test]
fn invalid_sources_last_name_conflict_and_late_overflow_leave_no_partial_columns() {
  let mut s = sample();
  run(&mut s, "generate B6 = 1");
  run(&mut s, "label variable id \"key\"");
  run(&mut s, "regress y w");
  for cmd in [
    "mkspline b = x, cubic knots(-3 -2 -1 0 1 2 3)",
    "mkspline g = site, cubic knots(0 1 2)",
    "mkspline g = absent, cubic knots(0 1 2)",
  ] {
    assert!(matches!(fail(&mut s, cmd), RuntimeError::MksplineFailed(_)));
  }
  run(
    &mut s,
    r#"sql """SELECT id, CASE WHEN id=48 THEN 1.79e308 ELSE x END AS huge FROM active ORDER BY id""" into problem"#,
  );
  assert!(matches!(
    fail(&mut s, "mkspline g = huge, cubic knots(0 1 2)"),
    RuntimeError::MksplineFailed(_)
  ));
  run(&mut s, "drop if id == 48");
  run(&mut s, "mkspline g = huge, cubic knots(0 1 2)");
}

#[test]
fn bound_work_before_allocating_and_validate_wire_commands() {
  let mut s = Session::new();
  let line = "mkspline s = id, cubic knots(0 1 2)";
  let mut cmd = parse_command(line).unwrap();
  assert!(matches!(
    s.execute(cmd.clone()),
    Err(RuntimeError::NoActiveDataset {
      command: "mkspline"
    })
  ));
  s = sample();
  let tabdat_domain::Command::Mkspline { ref mut command } = cmd else {
    panic!()
  };
  command.knots[1] = "0".into();
  let before = s.state();
  assert!(matches!(
    s.execute(cmd),
    Err(RuntimeError::MksplineFailed(_))
  ));
  assert_eq!(s.state(), before);
  run(
    &mut s,
    r#"sql """SELECT i AS id FROM range(64517) r(i)""" into many_rows"#,
  );
  let knots = (0..32).map(|i| i.to_string()).collect::<Vec<_>>().join(" ");
  let RuntimeError::MksplineFailed(reason) =
    fail(&mut s, &format!("mkspline s = id, cubic knots({knots})"))
  else {
    panic!()
  };
  assert!(reason.contains("2000000"));
}

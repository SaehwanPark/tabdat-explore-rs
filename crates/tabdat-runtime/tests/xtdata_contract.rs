mod panel_support;
use panel_support::{fail, fixture, run};
use tabdat_domain::{CellValue, ExecutionResult};
use tabdat_runtime::{RuntimeError, Session};

#[test]
fn xtdata_requires_data_and_a_declaration_and_keeps_errors_atomic() {
  let mut s = Session::new();
  assert_eq!(
    fail(&mut s, "xtdata wage, within"),
    RuntimeError::NoActiveDataset { command: "xtdata" }
  );
  let mut s = fixture();
  assert!(
    fail(&mut s, "xtdata y, within")
      .to_string()
      .contains("requires panel")
  );
  run(
    &mut s,
    r#"sql """SELECT *, 0 AS X_WITHIN, 'Inf'::DOUBLE AS large,
    NULL::DOUBLE AS empty FROM active""" into named"#,
  );
  run(&mut s, "regress y x");
  run(&mut s, "label variable y \"Response\"");
  run(&mut s, "panel id year");
  let before = s.state();
  let signature = run(&mut s, "datasignature");
  for (cmd, message) in [
    ("xtdata y missing, between", "unknown variable"),
    ("xtdata y id, between", "numeric"),
    ("xtdata y x, within", "target already exists"),
    ("xtdata z z, within", "target already exists"),
    ("xtdata z large, between", "nonfinite"),
  ] {
    let e = fail(&mut s, cmd);
    assert!(e.to_string().contains(message), "{cmd}: {e}");
    assert_eq!(s.state(), before);
    assert_eq!(run(&mut s, "datasignature"), signature);
  }
  run(&mut s, "xtdata y empty, between");
  assert_eq!(s.state().labels, before.labels);
  assert_eq!(s.state().estimation, before.estimation);
  assert_eq!(s.state().panel, before.panel);
  run(&mut s, "use named");
  let ExecutionResult::Head(preview) = run(&mut s, "head 18") else {
    panic!()
  };
  assert!(
    preview
      .rows
      .iter()
      .all(|row| row.last() == Some(&CellValue::Null))
  );
  assert_eq!(preview.rows[2][8], CellValue::Float(7.0));
  let signature = run(&mut s, "datasignature");
  fail(&mut s, "xtdata y, between");
  assert_eq!(run(&mut s, "datasignature"), signature);
}

#[test]
fn xtdata_keeps_each_column_sample_and_ignores_current_sort_direction() {
  let mut s = fixture();
  run(&mut s, "panel id year");
  run(&mut s, "generate original = year");
  run(&mut s, "gsort -year id");
  let ExecutionResult::Head(before) = run(&mut s, "head 18") else {
    panic!()
  };
  let ExecutionResult::XtData(result) = run(&mut s, "xtdata x y, within") else {
    panic!()
  };
  assert_eq!(result.variables, ["x", "y"]);
  assert_eq!(result.dataset.columns[6].name, "x_within");
  run(&mut s, "xtdata x y, between");
  let ExecutionResult::Head(after) = run(&mut s, "head 18") else {
    panic!()
  };
  assert_eq!(after.rows.len(), 18);
  for (source, current) in before.rows.iter().zip(&after.rows) {
    assert_eq!(source, current[..6].as_ref());
    for (k, j) in [(0, 3), (1, 2)] {
      let values = before
        .rows
        .iter()
        .filter(|r| r[0] == source[0])
        .filter_map(|r| match r[j] {
          CellValue::SignedInteger(i) => Some(i as f64),
          CellValue::Null => None,
          _ => panic!(),
        })
        .collect::<Vec<_>>();
      let mean = values.iter().sum::<f64>() / values.len() as f64;
      assert_eq!(current[8 + k], CellValue::Float(mean));
      match source[j] {
        CellValue::Null => assert_eq!(current[6 + k], CellValue::Null),
        CellValue::SignedInteger(i) => {
          assert_eq!(current[6 + k], CellValue::Float(i as f64 - mean))
        }
        _ => panic!(),
      }
    }
  }
}

#[test]
fn xtdata_quoted_keys_and_empty_selection_keep_shape() {
  let mut s = fixture();
  run(
    &mut s,
    r#"sql """SELECT id AS "firm id",year AS "t""1",x AS "wage rate" FROM active""" into quoted"#,
  );
  run(&mut s, "panel `firm id` `t\"1`");
  run(&mut s, "xtdata `wage rate`, within");
  run(&mut s, "keep if `t\"1` > 2050");
  let ExecutionResult::Panel(report) = run(&mut s, "panel") else {
    panic!()
  };
  assert_eq!(report.summary.unwrap().observation_count, 0);
  let ExecutionResult::XtData(result) = run(&mut s, "xtdata `wage rate`, between") else {
    panic!()
  };
  assert_eq!(result.dataset.row_count, 0);
  assert_eq!(result.dataset.columns[4].name, "wage rate_between");
}

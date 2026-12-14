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

#[test]
fn exact_periods_on_named_tables_respect_gaps_nulls_and_active_order() {
  let mut s = fixture();
  run(
    &mut s,
    r#"sql """SELECT *,row_number() OVER () AS original FROM active""" into work"#,
  );
  run(&mut s, "panel id year");
  run(&mut s, "label variable y \"Outcome\"");
  run(&mut s, "regress y x");
  let before = s.state();
  for line in [
    "xtdata x y, lag(1)",
    "xtdata y, lead(1)",
    "xtdata x y, diff(1)",
    "xtdata y, lag(2)",
  ] {
    run(&mut s, line);
  }
  assert_eq!(s.state().panel, before.panel);
  assert_eq!(s.state().estimation, before.estimation);
  assert_eq!(s.state().labels, before.labels);
  run(&mut s, "use work");
  let ExecutionResult::Head(preview) = run(&mut s, "head 18") else {
    panic!()
  };
  let rows = &preview.rows;
  use CellValue::{Float as F, Null as N, SignedInteger as I};
  for (j, row) in rows.iter().enumerate() {
    assert_eq!(row[5], I(j as i128 + 1));
  }
  // (m,2002) is first in input order, its prior values occur much later.
  assert_eq!(&rows[0][6..], &[I(3), I(6), N, F(-1.), F(-1.), I(7)]);
  assert_eq!(&rows[1][6..], &[N, N, I(3), N, N, N]);
  // x missing now, valid one year earlier. y missing earlier, valid now.
  assert_eq!(&rows[15][6..], &[I(98), N, N, N, N, N]);
  // z has no 2001. Retain the 2000 endpoint only for k=2.
  assert_eq!(&rows[17][6..], &[N, N, N, N, N, I(8)]);
  let old = s.state();
  fail(&mut s, "xtdata z y, lag(2)");
  assert_eq!(s.state(), old);
  assert_eq!(run(&mut s, "head 18"), ExecutionResult::Head(preview));
}

#[test]
fn panel_shift_rejects_invalid_time_without_disrupting_other_transforms() {
  for expression in [
    "CAST(year AS VARCHAR)",
    "year+0.25",
    "year::DECIMAL(38,18)+0.000000000000000001",
    "CAST(year AS HUGEINT)+9223372036854775808",
    "CAST(year*4 AS DOUBLE)+9007199254740992",
  ] {
    let mut s = fixture();
    run(
      &mut s,
      &format!(r#"sql """SELECT *,{expression} AS t FROM active""" into invalid"#),
    );
    run(&mut s, "panel id t");
    let before = s.state();
    let signature = run(&mut s, "datasignature");
    let error = fail(&mut s, "xtdata y, lag(1)");
    assert!(
      error.to_string().contains("integer-valued"),
      "{expression} {error}"
    );
    assert_eq!(s.state(), before);
    assert_eq!(run(&mut s, "datasignature"), signature);
    run(&mut s, "xtdata y, within");
  }
}

#[test]
fn exact_periods_use_the_current_filtered_table_without_compressing_time() {
  let mut s = fixture();
  run(&mut s, "panel id year");
  run(&mut s, "keep if year != 2001");
  run(&mut s, "xtdata y, diff(1)");
  run(&mut s, "xtdata y, diff(2)");
  let ExecutionResult::Head(preview) = run(&mut s, "head 1") else {
    panic!()
  };
  assert_eq!(
    &preview.rows[0][5..],
    &[CellValue::Null, CellValue::Float(-2.)]
  );
  run(&mut s, "keep if year == 999");
  run(&mut s, "xtdata z, lead(1)");
  let ExecutionResult::Head(preview) = run(&mut s, "head 1") else {
    panic!()
  };
  assert!(preview.rows.is_empty());
}

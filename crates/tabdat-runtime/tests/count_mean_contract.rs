use tabdat_domain::{CellValue, ExecutionResult};
use tabdat_language::parse_command;
use tabdat_runtime::Session;

fn run(s: &mut Session, line: &str) -> ExecutionResult {
  s.execute(parse_command(line).unwrap())
    .unwrap_or_else(|e| panic!("{line}: {e}"))
}
fn sample() -> Session {
  let mut s = Session::new();
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/poisson-offset/poisson_offset.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  run(
    &mut s,
    r#"sql """SELECT *, exp(log_time) AS exposure FROM active ORDER BY id""" into observed"#,
  );
  s
}
fn close(v: f64, e: f64) {
  // Independent R score solutions, CSV rounding and normal quantiles.
  assert!((v - e).abs() <= 3e-9 * (1. + e.abs()), "{v} vs {e}");
}
fn number(cell: &CellValue) -> f64 {
  let CellValue::Float(v) = cell else {
    panic!("expected double: {cell:?}")
  };
  *v
}
fn fail(s: &mut Session, line: &str) {
  let before = s.state();
  let signature = run(s, "datasignature");
  assert!(s.execute(parse_command(line).unwrap()).is_err(), "{line}");
  assert_eq!(before, s.state());
  assert_eq!(signature, run(s, "datasignature"));
}

#[test]
fn mean_and_index_limits_match_independent_r_on_all_fixed_term_and_covariance_combinations() {
  let mut s = sample();
  let mut checked = 0;
  let mut lines = include_str!("../../tabdat-stats/tests/fixtures/count_mean.csv")
    .lines()
    .skip(1);
  for (family, estimator) in [("poisson", "poisson"), ("nb2", "nbreg")] {
    for (source, fixed) in [
      ("", "offset(log_time)"),
      ("_exposure", "exposure(exposure)"),
    ] {
      for (design, vars, flag) in [
        ("multiple", "x z", ""),
        ("noconstant", "x z", "noconstant"),
        ("intercept", "", ""),
      ] {
        for (vce, cov) in [
          ("model", ""),
          ("robust", "robust"),
          ("cluster", "cluster(person)"),
        ] {
          let key = format!("{design}{source}_{vce}");
          run(
            &mut s,
            &format!("{estimator} y {vars}, {fixed} {flag} {cov}"),
          );
          let state = s.state().estimation;
          for line in [
            "predict index, xb interval level(90)",
            "predict index_se, stdp",
            "predict average, mu interval level(90)",
            "predict average_se, mu se",
          ] {
            run(&mut s, line);
          }
          let ExecutionResult::Head(rows) = run(&mut s, "head 36") else {
            panic!()
          };
          for id in [1, 14, 36] {
            let row = &rows.rows[id - 1];
            let fields = lines.next().unwrap().split(',').collect::<Vec<_>>();
            assert_eq!((fields[0], fields[1]), (family, key.as_str()));
            assert_eq!(fields[2].parse::<usize>().unwrap(), id);
            assert_eq!(fields.len(), 11);
            for (cell, text) in row[row.len() - 8..].iter().zip(&fields[3..]) {
              close(number(cell), text.parse().unwrap());
              checked += 1;
            }
          }
          assert_eq!(state, s.state().estimation);
          run(
            &mut s,
            "drop index index_lower index_upper index_se average average_lower average_upper average_se",
          );
        }
      }
    }
  }
  assert!(lines.next().is_none());
  assert_eq!(checked, 864);
}

#[test]
fn fixed_terms_shift_the_current_index_without_adding_estimated_parameters() {
  for cmd in ["poisson", "nbreg"] {
    let mut s = sample();
    run(
      &mut s,
      &format!("{cmd} y x z, exposure(exposure) cluster(person)"),
    );
    let fit = s.state().estimation;
    run(&mut s, "drop person y");
    run(&mut s, "predict initial, mu interval");
    run(&mut s, "predict first_se, mu se");
    run(&mut s, "predict first_index_se, xb se");
    run(&mut s, "replace exposure = 2 * exposure");
    run(&mut s, "replace exposure = 0 if id == 2");
    run(&mut s, "replace x = NULL if id == 3");
    run(&mut s, "predict shifted, mu interval");
    run(&mut s, "predict next_se, mu se");
    run(&mut s, "predict next_index_se, stdp");
    run(&mut s, "predict average, mu");
    run(&mut s, "predict alias, n");
    let ExecutionResult::Head(rows) = run(&mut s, "head 36") else {
      panic!()
    };
    for (i, row) in rows.rows.iter().enumerate() {
      let v = &row[row.len() - 12..];
      if i == 1 || i == 2 {
        assert!(v[5..].iter().all(|cell| *cell == CellValue::Null));
      } else {
        for j in 0..4 {
          close(number(&v[j]) * 2., number(&v[5 + j]));
        }
        close(number(&v[4]), number(&v[9]));
        close(number(&v[5]), number(&v[10]));
        close(number(&v[10]), number(&v[11]));
      }
    }
    assert_eq!(s.state().estimation, fit);
    run(&mut s, "test x z");
    run(&mut s, "drop exposure");
    fail(&mut s, "predict absent, mu interval");
  }
}

#[test]
fn no_partial_mean_columns_after_overflow_and_count_prediction_limits_stay_discrete() {
  let mut s = sample();
  run(&mut s, "poisson y x z, offset(log_time)");
  run(&mut s, "predict future, n interval");
  run(&mut s, "predict fitted, mu interval");
  let ExecutionResult::Head(rows) = run(&mut s, "head 1") else {
    panic!()
  };
  let r = &rows.rows[0];
  let values = &r[r.len() - 6..];
  close(number(&values[0]), number(&values[3]));
  for c in &values[1..3] {
    assert_eq!(number(c).fract(), 0.);
  }
  assert!(number(&values[4]) > 0. && number(&values[4]).fract() != 0.);
  run(&mut s, "generate occupied_upper = 0");
  fail(&mut s, "predict occupied, mu interval");
  fail(&mut s, "predict occupied, xb interval");
  fail(&mut s, "predict z, stdp");
  run(&mut s, "replace log_time = 1000 if id == 36");
  fail(&mut s, "predict overload, mu interval");
  fail(&mut s, "predict overload, mu se");
  run(&mut s, "predict still_ok, xb interval");
  run(&mut s, "replace log_time = 0 if id == 36");
  run(&mut s, "predict overload, mu interval");
  run(&mut s, "drop if id > 0");
  run(&mut s, "predict empty_mean, mu interval");
  run(&mut s, "predict empty_index_se, stdp");
}

#[test]
fn a_regressor_can_also_supply_exposure_without_entering_the_covariance_twice() {
  let mut s = sample();
  let ExecutionResult::Poisson(fit) =
    run(&mut s, "poisson y x exposure, exposure(exposure) robust")
  else {
    panic!()
  };
  run(&mut s, "replace exposure = 2 if id == 1");
  run(&mut s, "predict expected, mu interval");
  run(&mut s, "predict log_se, stdp");
  let ExecutionResult::Head(head) = run(&mut s, "head 1") else {
    panic!()
  };
  let row = &head.rows[0];
  let x = [1., -2., 2.];
  let beta_x: f64 = fit
    .coefficients
    .iter()
    .zip(x)
    .map(|(b, t)| b.value * t)
    .sum();
  let var: f64 = fit
    .covariance
    .iter()
    .zip(x)
    .map(|(v, a)| a * v.iter().zip(x).map(|(c, b)| c * b).sum::<f64>())
    .sum();
  close(number(&row[row.len() - 4]), 2. * beta_x.exp());
  close(number(row.last().unwrap()), var.sqrt());
  run(
    &mut s,
    r#"sql """SELECT *, CAST(exposure AS VARCHAR) AS text_e FROM active ORDER BY id""" into edited"#,
  );
  run(&mut s, "drop exposure");
  run(&mut s, "rename text_e exposure");
  fail(&mut s, "predict fail, mu interval");
}

#[test]
fn intercept_only_without_fixed_term_predicts_all_current_rows() {
  for cmd in ["poisson", "nbreg"] {
    let mut s = sample();
    run(&mut s, &format!("{cmd} y, robust"));
    run(&mut s, "drop y x z person log_time exposure");
    run(&mut s, "predict average, mu interval");
    run(&mut s, "predict index_se, stdp");
    let ExecutionResult::Head(head) = run(&mut s, "head 36") else {
      panic!()
    };
    assert_eq!(head.rows.len(), 36);
    for row in &head.rows {
      assert_eq!(&row[1..], &head.rows[0][1..]);
      assert!(number(&row[4]) > 0.);
    }
  }
}

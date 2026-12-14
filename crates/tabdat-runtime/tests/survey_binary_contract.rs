use tabdat_domain::{CellValue, ExecutionResult, SurveyGlm};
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
    "/../tabdat-stats/tests/fixtures/survey/binary_sample.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}
const SET: &str = "svyset u [pweight=w], strata(h)";
const DOMAIN: &str = "svy, subpop(member): logistic y a b";
fn close(v: f64, e: f64) {
  // Matches the R working-weight, QR and Student quantile budget in stats.
  assert!((v - e).abs() <= 3e-10 * (1. + e.abs()), "{v} vs {e}");
}

#[test]
fn current_row_probability_and_link_inference_match_svyglm_with_missing_rows_and_empty_psus() {
  let expected = include_str!("../../tabdat-stats/tests/fixtures/survey/binary_expected.csv");
  let mut count = 0;
  for (index, cmd) in [
    "svy: logistic y a b",
    "svy: probit y a b",
    DOMAIN,
    "svy, subpop(member): probit y a b",
  ]
  .iter()
  .enumerate()
  {
    let sub = index > 1;
    let mut s = sample();
    run(&mut s, SET);
    let ExecutionResult::SurveyRegression(result) = run(&mut s, cmd) else {
      panic!()
    };
    assert_eq!(result.fit.summary.design_df, 8);
    assert_eq!(
      result.fit.glm.as_ref().unwrap().model,
      if index % 2 == 0 {
        SurveyGlm::Logistic
      } else {
        SurveyGlm::Probit
      }
    );
    let omitted = if sub { vec![2, 3] } else { vec![2, 3, 17, 21] };
    assert_eq!(
      result.sample.retained_indices,
      (0..96).filter(|i| !omitted.contains(i)).collect::<Vec<_>>()
    );
    assert_eq!(result.fit.domain_count, if sub { 46 } else { 92 });
    assert_eq!(result.fit.domain_psus, if sub { 8 } else { 12 });
    assert_eq!(
      result.domain_indices.as_ref().map(Vec::len),
      sub.then_some(46)
    );
    let retained = s.state().estimation;
    run(&mut s, "svy: mean w");
    let ExecutionResult::Lincom(lc) = run(&mut s, "lincom a - 2 * b") else {
      panic!()
    };
    assert_eq!(lc.df_residual, Some(8));
    let b = &result.fit.coefficients;
    close(lc.estimate, b[1].value - 2. * b[2].value);
    let ExecutionResult::Test(t) = run(&mut s, "test a b") else {
      panic!()
    };
    assert_eq!((t.df, t.df_residual, t.is_chi2), (2, Some(7), false));
    close(
      t.statistic,
      result.fit.glm.unwrap().slope_test.unwrap().test.f_statistic,
    );
    run(&mut s, "svyset, clear");
    run(&mut s, "drop h u w y member");
    for cmd in [
      "predict x, xb interval",
      "predict sx, stdp",
      "predict p, pr interval",
      "predict sp, pr se",
      "predict same",
      "predict point, pr",
    ] {
      run(&mut s, cmd);
    }
    let ExecutionResult::Head(rows) = run(&mut s, "head 96") else {
      panic!()
    };
    assert_eq!(rows.rows.len(), 96);
    for (row, refrow) in rows.rows.iter().zip(expected.lines().skip(1)) {
      let fields = refrow
        .split(',')
        .skip(1 + 8 * index)
        .take(8)
        .collect::<Vec<_>>();
      let tail = &row[row.len() - 10..];
      for (v, j) in tail.iter().zip([0, 2, 3, 1, 4, 6, 7, 5, 0, 4]) {
        if fields[j].is_empty() {
          assert_eq!(*v, CellValue::Null)
        } else {
          let CellValue::Float(actual) = v else {
            panic!("{v:?}")
          };
          close(*actual, fields[j].parse().unwrap());
        }
        count += 1;
      }
    }
    assert_eq!(s.state().estimation, retained);
  }
  assert_eq!(count, 3840);
}

#[test]
fn invalid_fit_clears_old_model_and_does_not_mutate_design_or_data() {
  let mut s = sample();
  for cmd in [
    "svy: logit y a",
    "svy: probit a y",
    "svy: logistic y absent",
    "svy: logit y a duplicate",
    "svy: logit y perfect",
    "svy, subpop(a): probit y b",
  ] {
    run(&mut s, "regress y a b");
    let sig = run(&mut s, "datasignature");
    let before = s.state().survey;
    let error = s.execute(parse_command(cmd).unwrap()).unwrap_err();
    assert!(
      matches!(error, RuntimeError::SurveyFailed(_)),
      "{cmd}: {error}"
    );
    assert!(s.state().estimation.is_none());
    assert_eq!(s.state().survey, before);
    assert_eq!(sig, run(&mut s, "datasignature"));
    if before.is_none() {
      run(&mut s, SET);
      run(&mut s, "generate duplicate = a * 2");
      run(&mut s, "generate perfect = 3 * y - 1");
    }
  }
}

#[test]
fn exact_decimal_binary_checks_respect_membership_and_joint_complete_cases() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,
    CASE WHEN i IN (1,3) THEN '1.00000000000000000001'::DECIMAL(38,20) ELSE y::DECIMAL(38,20) END AS flagged,
    CASE WHEN i=1 THEN '0.99999999999999999999'::DECIMAL(38,20) ELSE member::DECIMAL(38,20) END AS bad
    FROM active ORDER BY i""" into coded"#,
  );
  run(&mut s, SET);
  let ExecutionResult::SurveyRegression(f) = run(&mut s, "svy, subpop(member): logit flagged a b")
  else {
    panic!()
  };
  assert_eq!(f.fit.domain_count, 46);
  for cmd in [
    "svy: logit flagged a b",
    "svy, subpop(member): probit flagged b",
    "svy, subpop(bad): logit y b",
    "svy, subpop(bad): mean a",
  ] {
    let err = s.execute(parse_command(cmd).unwrap()).unwrap_err();
    assert!(matches!(err, RuntimeError::SurveyFailed(_)), "{err:?}");
  }
}

#[test]
fn failed_predictions_keep_data_labels_and_fit_and_new_rows_use_current_x() {
  let mut s = sample();
  run(&mut s, SET);
  run(&mut s, "label variable a \"First regressor\"");
  run(&mut s, DOMAIN);
  run(&mut s, "generate target_lower = 1");
  for cmd in [
    "predict target, pr interval",
    "predict a, pr se",
    "predict u2, residuals",
    "predict x, hazjump",
  ] {
    let before = s.state();
    let sig = run(&mut s, "datasignature");
    assert!(s.execute(parse_command(cmd).unwrap()).is_err(), "{cmd}");
    assert_eq!(before, s.state());
    assert_eq!(sig, run(&mut s, "datasignature"));
  }
  run(&mut s, "replace a = 0 if i == 1");
  run(&mut s, "replace b = 0 if i == 1");
  run(&mut s, "predict alt, pr interval level(90)");
  let ExecutionResult::Lincom(lc) = run(&mut s, "lincom _cons") else {
    panic!()
  };
  let ExecutionResult::Head(head) = run(&mut s, "head 1") else {
    panic!()
  };
  let row = &head.rows[0];
  let half = 1.8595480375308966 * lc.standard_error; // R qt(.95,8)
  for (v, x) in
    row[row.len() - 3..]
      .iter()
      .zip([lc.estimate, lc.estimate - half, lc.estimate + half])
  {
    let CellValue::Float(value) = v else { panic!() };
    close(*value, 1. / (1. + (-x).exp()));
  }
  run(&mut s, "drop a");
  assert!(
    s.execute(parse_command("predict missing, pr").unwrap())
      .is_err()
  );
  run(&mut s, "test a b");
}

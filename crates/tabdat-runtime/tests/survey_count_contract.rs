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
    "/../tabdat-stats/tests/fixtures/survey/count_sample.csv"
  );
  run(&mut s, &format!("use \"{file}\""));
  s
}
const SET: &str = "svyset u [pweight=w], strata(h)";
const DOMAIN: &str = "svy, subpop(member): poisson count a b";
fn close(v: f64, e: f64) {
  // Same independent R and weighted QR comparison as in survey_glm.
  assert!((v - e).abs() <= 3e-10 * (1. + e.abs()), "{v} vs {e}");
}

#[test]
fn survey_poisson_matches_svyglm_on_current_covariates_even_outside_the_domain() {
  let expected = include_str!("../../tabdat-stats/tests/fixtures/survey/count_expected.csv");
  let mut checked = 0;
  for (idx, cmd) in ["svy: poisson count a b", DOMAIN].iter().enumerate() {
    let sub = idx == 1;
    let mut s = sample();
    run(&mut s, SET);
    let ExecutionResult::SurveyRegression(result) = run(&mut s, cmd) else {
      panic!()
    };
    let glm = result.fit.glm.unwrap();
    assert_eq!(glm.model, SurveyGlm::Poisson);
    assert!(glm.count.is_some() && glm.odds_ratios.is_none());
    assert_eq!(result.fit.summary.design_df, 8);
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
    run(&mut s, "svy: total w");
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
    close(t.statistic, glm.slope_test.unwrap().test.f_statistic);
    run(&mut s, "svyset, clear");
    run(&mut s, "drop h u w count member");
    for cmd in [
      "predict x, xb interval",
      "predict sx, stdp",
      "predict m, mu interval",
      "predict sm, mu se",
      "predict same",
      "predict point, mu",
      "predict alias, n",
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
        .skip(1 + 8 * idx)
        .take(8)
        .collect::<Vec<_>>();
      let tail = &row[row.len() - 11..];
      for (v, j) in tail.iter().zip([0, 2, 3, 1, 4, 6, 7, 5, 0, 4, 4]) {
        if fields[j].is_empty() {
          assert_eq!(*v, CellValue::Null)
        } else {
          let CellValue::Float(actual) = v else {
            panic!("{v:?}")
          };
          close(*actual, fields[j].parse().unwrap());
        }
        checked += 1;
      }
    }
    assert_eq!(s.state().estimation, retained);
  }
  assert_eq!(checked, 2112);
}

#[test]
fn count_domain_is_exact_after_listwise_deletion_and_failed_estimation_clears_only_the_fit() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT *,
    CASE WHEN i IN (1,3) THEN '1.00000000000000000001'::DECIMAL(38,20) ELSE count::DECIMAL(38,20) END AS flagged,
    CASE WHEN i=2 THEN -1 ELSE count END AS negative,
    CASE WHEN i=2 THEN 100001 ELSE count END AS excessive,
    0 AS zeros, 2*a AS duplicate
    FROM active ORDER BY i""" into coded"#,
  );
  run(&mut s, SET);
  let ExecutionResult::SurveyRegression(f) =
    run(&mut s, "svy, subpop(member): poisson flagged a b")
  else {
    panic!()
  };
  assert_eq!(f.fit.domain_count, 46);
  for cmd in [
    "svy: poisson flagged a b",
    "svy, subpop(member): poisson flagged b",
    "svy: poisson negative a",
    "svy: poisson excessive a",
    "svy: poisson zeros a",
    "svy: poisson count duplicate a",
  ] {
    run(&mut s, DOMAIN);
    let before = s.state().survey;
    let sig = run(&mut s, "datasignature");
    let err = s.execute(parse_command(cmd).unwrap()).unwrap_err();
    assert!(matches!(err, RuntimeError::SurveyFailed(_)), "{err:?}");
    assert!(s.state().estimation.is_none());
    assert_eq!(s.state().survey, before);
    assert_eq!(sig, run(&mut s, "datasignature"));
  }
}

fn atomic_failure(s: &mut Session, cmd: &str) {
  let before = s.state();
  let sig = run(s, "datasignature");
  assert!(s.execute(parse_command(cmd).unwrap()).is_err(), "{cmd}");
  assert_eq!(before, s.state());
  assert_eq!(sig, run(s, "datasignature"));
}

#[test]
fn wrong_targets_and_overflow_leave_no_partial_mean_or_bounds() {
  let mut s = sample();
  run(&mut s, SET);
  for cmd in [
    "svy: regress count a b",
    "svy: logit member a b",
    "regress count a b",
  ] {
    run(&mut s, cmd);
    atomic_failure(&mut s, "predict wrong, mu");
    atomic_failure(&mut s, "predict wrong, mu se");
  }
  run(&mut s, DOMAIN);
  run(&mut s, "generate target_upper = 1");
  for cmd in [
    "predict target, mu interval",
    "predict a, mu se",
    "predict prob, pr",
    "predict prob, pr se",
    "predict wrong, n interval",
    "predict wrong, pmf(1)",
  ] {
    atomic_failure(&mut s, cmd);
  }
  run(&mut s, "replace a = 100000000 if i == 2");
  atomic_failure(&mut s, "predict overflow, mu interval");
  run(&mut s, "replace a = 0 if i == 2");
  run(&mut s, "replace b = 0 if i == 2");
  run(&mut s, "predict overflow, mu interval level(90)");
  let ExecutionResult::Lincom(lc) = run(&mut s, "lincom _cons") else {
    panic!()
  };
  let ExecutionResult::Head(res) = run(&mut s, "head 2") else {
    panic!()
  };
  let row = &res.rows[1];
  let half = 1.8595480375308966 * lc.standard_error; // R qt(.95,8)
  for (v, x) in
    row[row.len() - 3..]
      .iter()
      .zip([lc.estimate, lc.estimate - half, lc.estimate + half])
  {
    let CellValue::Float(value) = v else { panic!() };
    close(*value, x.exp());
  }
}

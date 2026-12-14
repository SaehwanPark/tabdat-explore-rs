use tabdat_domain::ExecutionResult;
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
    "/../tabdat-stats/tests/fixtures/survey/sample.csv"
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
const SET: &str = "svyset unit [pweight=w], strata(h)";
#[test]
fn sample_design_joint_inference_and_subpopulations_preserve_model_and_panel() {
  let mut s = sample();
  run(&mut s, "panel h id");
  run(&mut s, "label variable a \"measured A\"");
  run(&mut s, "regress a b");
  let before = s.state();
  let ExecutionResult::Svyset(result) = run(&mut s, SET) else {
    panic!()
  };
  let summary = result.summary.unwrap();
  assert_eq!((summary.strata, summary.psus, summary.design_df), (3, 9, 6));
  let state = s.state();
  assert_eq!(state.estimation, before.estimation);
  assert_eq!(state.panel, before.panel);
  assert_eq!(state.labels, before.labels);
  let ExecutionResult::Status(status) = run(&mut s, "status") else {
    panic!()
  };
  assert_eq!(status.survey_metadata, state.survey);
  let mut reference = include_str!("../../tabdat-stats/tests/fixtures/survey/reference.csv")
    .lines()
    .skip(1);
  for prefix in ["svy:", "svy, subpop(domain):"] {
    for mode in ["mean", "total"] {
      let ExecutionResult::Svy(fit) = run(&mut s, &format!("{prefix} {mode} a b x")) else {
        panic!()
      };
      assert_eq!(fit.sample.retained_indices, (0..27).collect::<Vec<_>>());
      assert_eq!(fit.sample.weights.as_ref().unwrap().len(), 27);
      assert_eq!(
        fit.domain_indices.as_ref().map(Vec::len),
        if prefix == "svy:" { None } else { Some(16) }
      );
      let r = fit.estimates;
      for (j, v) in fit.variables.iter().enumerate() {
        let fields = reference.next().unwrap().split(',').collect::<Vec<_>>();
        assert_eq!(fields[1], mode);
        assert_eq!(&fields[2], v);
        for (x, y) in [
          r.estimates[j],
          r.standard_errors[j],
          r.lower[j],
          r.upper[j],
          r.covariance_matrix[j][0],
          r.covariance_matrix[j][1],
          r.covariance_matrix[j][2],
          r.domain_size,
        ]
        .iter()
        .zip(&fields[3..])
        {
          let y = y.parse::<f64>().unwrap();
          assert!((*x - y).abs() < 3e-12 * (1. + y.abs()));
        }
      }
      assert_eq!(s.state(), state);
    }
  }
  assert!(reference.next().is_none());
  run(&mut s, "predict fitted, xb interval");
  assert_eq!(s.state().survey, state.survey);
}

#[test]
fn named_declarations_track_renames_table_switches_projections_and_new_loads() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT * FROM active""" into first_sample"#,
  );
  run(&mut s, SET);
  run(&mut s, "rename w finalwgt");
  run(&mut s, "rename unit u");
  run(&mut s, "sort id");
  assert_eq!(s.state().survey.as_ref().unwrap().weight, "finalwgt");
  run(&mut s, r#"sql """SELECT * FROM active""" into copy_sample"#);
  assert!(s.state().survey.is_none());
  assert!(matches!(
    fail(&mut s, "svy: mean a"),
    RuntimeError::SurveyFailed(_)
  ));
  run(&mut s, "svyset id [pweight=finalwgt]");
  let ExecutionResult::Svyset(result) = run(&mut s, "svyset") else {
    panic!()
  };
  assert_eq!(result.summary.unwrap().design_df, 26);
  assert_eq!(s.state().named_surveys.len(), 2);
  run(&mut s, "use first_sample");
  let ExecutionResult::Svy(r) = run(&mut s, "svy: mean a") else {
    panic!()
  };
  assert_eq!(r.design.psu, "u");
  assert_eq!(r.estimates.summary.design_df, 6);
  run(&mut s, "drop h");
  assert!(s.state().survey.is_none());
  run(&mut s, "use copy_sample");
  assert_eq!(s.state().survey.unwrap().psu, "id");
  run(&mut s, "svyset, clear");
  assert!(s.state().survey.is_none() && s.state().named_surveys.is_empty());
  let mut s = sample();
  run(&mut s, SET);
  let path = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tabdat-stats/tests/fixtures/survey/sample.csv"
  );
  run(&mut s, &format!("use \"{path}\""));
  assert!(s.state().survey.is_none());
}

#[test]
fn member_missingness_is_listwise_and_nonmembers_stay_in_the_design() {
  let mut s = sample();
  run(&mut s, SET);
  run(&mut s, "replace a = NULL if domain == 0");
  run(&mut s, "replace b = NULL if id == 2");
  let ExecutionResult::Svy(r) = run(&mut s, "svy, subpop(domain): mean a b") else {
    panic!()
  };
  assert_eq!(r.sample.total_observations, 27);
  assert_eq!(r.sample.dropped_observations, 1);
  assert!(!r.sample.retained_indices.contains(&1));
  assert!(r.sample.retained_indices.contains(&0));
  assert_eq!(r.estimates.domain_count, 15);
  assert_eq!(r.estimates.domain_psus, 8);
  assert_eq!(r.estimates.summary.psus, 9);
  assert_eq!(r.estimates.summary.design_df, 6);
  run(&mut s, "replace b = NULL if id <= 3");
  assert!(matches!(
    fail(&mut s, "svy: mean b"),
    RuntimeError::SurveyFailed(_)
  ));
}

#[test]
fn invalid_redeclaration_stale_data_and_empty_domains_fail_atomically() {
  let mut s = sample();
  run(&mut s, "regress a b");
  run(&mut s, SET);
  for cmd in [
    "svyset unit [pweight=a], strata(h)",
    "svyset unit [pweight=w], strata(id)",
    "svyset unit [pweight=absent]",
    "svy: mean absent",
    "svy, subpop(a): mean b",
  ] {
    assert!(matches!(fail(&mut s, cmd), RuntimeError::SurveyFailed(_)));
  }
  run(&mut s, "generate empty = 0");
  assert!(matches!(
    fail(&mut s, "svy, subpop(empty): mean b"),
    RuntimeError::SurveyFailed(_)
  ));
  run(&mut s, "replace w = 0 if id == 1");
  for cmd in ["svyset", "svy: mean a", "svy, subpop(domain): total b"] {
    assert!(matches!(fail(&mut s, cmd), RuntimeError::SurveyFailed(_)));
  }
  run(&mut s, "replace w = 1 if id == 1");
  run(&mut s, "replace h = NULL if id == 1");
  assert!(matches!(
    fail(&mut s, "svy: total b"),
    RuntimeError::SurveyFailed(_)
  ));
  run(&mut s, "svyset, clear");
}

#[test]
fn wide_psu_keys_are_exact_and_text_strata_are_supported() {
  let mut s = sample();
  run(
    &mut s,
    r#"sql """SELECT 18446744073709551500::UBIGINT + unit::UBIGINT AS wide, 'region '||h AS region, w, b FROM active ORDER BY id""" into wide_units"#,
  );
  run(&mut s, "svyset wide [pweight=w], strata(region)");
  let ExecutionResult::Svy(r) = run(&mut s, "svy: mean b") else {
    panic!()
  };
  assert_eq!(r.estimates.summary.psus, 9);
  assert_eq!(r.estimates.summary.strata, 3);
}

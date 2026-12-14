mod panel_support;
use panel_support::{FILE, fail, fixture, run};
use tabdat_domain::{ExecutionResult, PanelMetadata};
use tabdat_runtime::{RuntimeError, Session};

#[test]
fn panel_set_report_and_clear_require_data_and_preserve_other_state() {
  let mut s = Session::new();
  for line in ["panel", "panel id year", "panel clear"] {
    assert_eq!(
      fail(&mut s, line),
      RuntimeError::NoActiveDataset { command: "panel" }
    );
    assert!(s.initialized_capabilities().is_empty());
  }
  let mut s = fixture();
  run(&mut s, "regress y x");
  run(&mut s, "estimates store baseline");
  run(&mut s, "label variable year \"Calendar year\"");
  let original = s.state();
  let ExecutionResult::Panel(none) = run(&mut s, "panel") else {
    panic!()
  };
  assert_eq!((none.metadata, none.summary), (None, None));
  let ExecutionResult::Panel(declared) = run(&mut s, "panel id year") else {
    panic!()
  };
  assert_eq!(
    declared.metadata,
    Some(PanelMetadata::new("id", "year").unwrap())
  );
  assert!(declared.summary.is_none());
  let mut expected = original.clone();
  expected.panel = declared.metadata.clone();
  let ExecutionResult::Status(status) = run(&mut s, "status") else {
    panic!()
  };
  assert_eq!(status.panel_metadata, expected.panel);
  let ExecutionResult::Panel(report) = run(&mut s, "panel") else {
    panic!()
  };
  assert_eq!(report.metadata, declared.metadata);
  let summary = report.summary.unwrap();
  assert_eq!(
    (
      summary.observation_count,
      summary.entity_count,
      summary.time_count
    ),
    (18, 9, 5)
  );
  assert_eq!(
    (
      summary.min_observations_per_entity,
      summary.max_observations_per_entity
    ),
    (1, 3)
  );
  assert!(!summary.is_balanced());
  assert_eq!(s.state(), expected);
  assert!(
    fail(&mut s, "panel absent year")
      .to_string()
      .contains("absent")
  );
  assert!(fail(&mut s, "panel x year").to_string().contains("missing"));
  assert_eq!(s.state(), expected);
  run(&mut s, "panel clear");
  run(&mut s, "panel clear");
  assert_eq!(s.state(), original);
}

#[test]
fn panel_rename_filter_project_and_reopen_follow_the_owning_relation() {
  let mut s = fixture();
  run(&mut s, r#"sql """SELECT * FROM active""" into base"#);
  run(&mut s, "panel id year");
  run(&mut s, "rename year wave");
  run(&mut s, "sort wave id");
  run(&mut s, "keep if wave < 2003");
  let ExecutionResult::Panel(report) = run(&mut s, "panel") else {
    panic!()
  };
  assert_eq!(report.summary.unwrap().observation_count, 16);
  let keys = PanelMetadata::new("id", "wave").unwrap();
  assert_eq!(s.state().panel, Some(keys.clone()));
  run(&mut s, r#"sql """SELECT * FROM active""" into child"#);
  assert!(s.state().panel.is_none());
  run(&mut s, "panel wave id");
  run(&mut s, "use base");
  assert_eq!(s.state().panel, Some(keys));
  assert_eq!(s.state().named_panels.len(), 2);
  run(&mut s, "drop x");
  assert!(s.state().panel.is_some());
  run(&mut s, "keep y id");
  assert!(s.state().panel.is_none());
  run(&mut s, "use child");
  assert_eq!(
    s.state().panel,
    Some(PanelMetadata::new("wave", "id").unwrap())
  );
  run(&mut s, &format!("use \"{FILE}\""));
  assert!(s.state().panel.is_none());
  run(&mut s, "panel id year");
  run(&mut s, &format!("use \"{FILE}\""));
  assert!(s.state().panel.is_none());
  run(&mut s, "use child");
  assert!(s.state().panel.is_some());
  run(&mut s, r#"sql """SELECT * FROM active""" into child"#);
  assert!(s.state().panel.is_none());
  assert!(s.state().named_panels.is_empty());
}

#[test]
fn panel_key_replacement_and_recode_validate_before_publishing_the_named_table() {
  let mut s = fixture();
  run(
    &mut s,
    r#"sql """SELECT *, 1 AS constant, 'NaN'::DOUBLE AS bad FROM active""" into named"#,
  );
  run(&mut s, "panel id year");
  run(&mut s, "label variable year \"Wave\"");
  run(&mut s, "regress y x");
  let before = s.state();
  let signature = run(&mut s, "datasignature");
  for line in [
    "panel id constant",
    "panel bad year",
    "replace year = 0",
    "replace year = null if year == 2000",
    "recode year (2000 = 2001), replace",
    "recode id ('m' = 'a'), replace",
  ] {
    let err = fail(&mut s, line);
    assert!(matches!(err, RuntimeError::PanelFailed(_)), "{line} {err}");
    assert_eq!(before, s.state());
    assert_eq!(signature, run(&mut s, "datasignature"));
  }
  run(&mut s, "use named");
  assert_eq!(signature, run(&mut s, "datasignature"));
  run(&mut s, "replace year = year + 10");
  run(&mut s, "recode id ('m' = 'moved'), replace");
  assert_eq!(s.state().panel, before.panel);
  assert_ne!(signature, run(&mut s, "datasignature"));
  let ExecutionResult::Panel(after) = run(&mut s, "panel") else {
    panic!()
  };
  assert_eq!(after.summary.unwrap().observation_count, 18);
}

#[test]
fn panel_clears_on_append_and_keeps_the_original_named_declaration() {
  let mut s = fixture();
  run(&mut s, r#"sql """SELECT * FROM active""" into base"#);
  run(&mut s, "panel id year");
  run(&mut s, r#"sql """SELECT * FROM active""" into extra"#);
  run(&mut s, "use base");
  run(&mut s, "append extra");
  assert!(s.state().panel.is_none());
  assert!(fail(&mut s, "panel id year").to_string().contains("unique"));
  run(&mut s, "use base");
  assert_eq!(
    s.state().panel,
    Some(PanelMetadata::new("id", "year").unwrap())
  );
}

#[test]
fn panel_resets_on_successful_changes_of_observation_unit_only() {
  let mut s = fixture();
  run(
    &mut s,
    r#"sql """SELECT DISTINCT id,1 AS flag FROM active""" into lookup"#,
  );
  run(&mut s, &format!("use \"{FILE}\""));
  run(&mut s, "panel id year");
  let before = s.state();
  for cmd in [
    "join absent on id",
    "append absent",
    "reshape wide missing, i(id) j(year)",
    "collapse mean missing, by(id)",
  ] {
    fail(&mut s, cmd);
    assert_eq!(s.state(), before);
  }
  run(&mut s, "join lookup on id");
  assert!(s.state().panel.is_none());
  run(&mut s, "panel id year");
  run(&mut s, "collapse mean x, by(id year)");
  assert!(s.state().panel.is_none());
  run(&mut s, "panel id year");
  run(&mut s, "reshape wide mean_x, i(id) j(year)");
  assert!(s.state().panel.is_none());
}

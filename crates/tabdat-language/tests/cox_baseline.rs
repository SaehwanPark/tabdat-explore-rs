use tabdat_language::{Command, PredictKind::*, parse_command};

#[test]
fn cox_curve_options_parse_independently_of_position() {
  for (name, point, se) in [
    ("cumhaz", CumulativeHazard, CoxCumulativeHazardStandardError),
    ("survival", Survival, CoxSurvivalStandardError),
    ("kpsurvival", KpSurvival, CoxKpSurvivalStandardError),
  ] {
    let Command::Predict { command } =
      parse_command(&format!("predict out, level(92.5) {name} interval")).unwrap()
    else {
      panic!()
    };
    assert_eq!(command.kind, point);
    assert!(command.interval);
    assert_eq!(command.level, "92.5");
    let Command::Predict { command } = parse_command(&format!("predict out, se {name}")).unwrap()
    else {
      panic!()
    };
    assert_eq!(command.kind, se);
    assert!(!command.interval);
  }
  assert!(matches!(parse_command("predict j, hazjump").unwrap(),
    Command::Predict {command} if command.kind==CoxHazardJump));
}

#[test]
fn reject_mixed_se_interval_and_unsupported_jump_options() {
  for opts in [
    "HAZJUMP",
    "hazjump se",
    "hazjump interval",
    "hazjump hazjump",
    "hazjump hazard",
    "hazjump xb",
    "hazjump(1)",
    "cumhaz se interval",
    "survival interval interval",
    "kpsurvival se pr",
    "kpsurvival se se",
    "cumhaz level(90)",
    "survival interval level(100)",
    "kpsurvival interval level(0)",
    "cumhaz interval level(90) level(91)",
    "hazard interval",
    "hazard se",
    "kpsurvival saving(x)",
    "survival std",
    "cumhaz interval outcome(1)",
  ] {
    assert!(
      parse_command(&format!("predict out, {opts}")).is_err(),
      "{opts}"
    );
  }
}

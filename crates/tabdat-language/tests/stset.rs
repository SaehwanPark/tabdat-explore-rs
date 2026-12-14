use tabdat_language::{Command, CommandEffect, StsetCommand, parse_command};
#[test]
fn source_declarations_all_failures_and_table_controls_have_stable_roles() {
  for line in [
    "stset duration, fail(failed=1)",
    "STSET duration, FAILURE(failed)",
    "stset duration, failure(failed = 1)",
  ] {
    let cmd = parse_command(line).unwrap();
    let Command::Stset {
      command: StsetCommand::Set { declaration },
    } = &cmd
    else {
      panic!()
    };
    assert_eq!(declaration.time_variable, "duration");
    assert_eq!(declaration.failure_variable.as_deref(), Some("failed"));
    assert_eq!(cmd.name(), "stset");
    assert_eq!(
      cmd.effects(),
      &[CommandEffect::Read, CommandEffect::Control]
    );
    assert_eq!(
      cmd,
      serde_json::from_value::<Command>(serde_json::to_value(&cmd).unwrap()).unwrap()
    );
  }
  let Command::Stset {
    command: StsetCommand::Set { declaration },
  } = parse_command("stset dur").unwrap()
  else {
    panic!()
  };
  assert_eq!(declaration.failure_variable, None);
  let Command::Stset {
    command: StsetCommand::Set { declaration },
  } = parse_command("stset `last day`, ID(`case id`) enter(`first day`) fail(d)").unwrap()
  else {
    panic!()
  };
  assert_eq!(
    declaration.columns().collect::<Vec<_>>(),
    ["last day", "d", "first day", "case id"]
  );
  assert!(matches!(
    parse_command("stset").unwrap(),
    Command::Stset {
      command: StsetCommand::Show
    }
  ));
  assert!(matches!(
    parse_command("stset, clear").unwrap(),
    Command::Stset {
      command: StsetCommand::Clear
    }
  ));
}

#[test]
fn no_implicit_mixing_of_declared_and_explicit_roles() {
  for line in [
    "stcox",
    "stcox, kp",
    "stcox x z, cluster(id)",
    "streg x, dist(gompertz)",
    "streg age wage, dist(weibull) robust",
  ] {
    let cmd = parse_command(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    assert!(matches!(
      cmd,
      Command::DeclaredStcox { .. } | Command::DeclaredStreg { .. }
    ));
    assert_eq!(cmd.name(), &line[..5]);
    assert_eq!(cmd.effects(), &[CommandEffect::Read]);
    assert_eq!(
      cmd,
      serde_json::from_value::<Command>(serde_json::to_value(&cmd).unwrap()).unwrap()
    );
  }
  assert!(matches!(
    parse_command("stcox t, failure(d)").unwrap(),
    Command::Stcox { .. }
  ));
  assert!(matches!(
    parse_command("streg t age, dist(weibull) failure(d)").unwrap(),
    Command::Streg { .. }
  ));
  for line in [
    "stset t,",
    "stset t x",
    "stset t, fail(d) failure(e)",
    "stset t, fail(t)",
    "stset t, failure(d=2)",
    "stset t, fail(d==1)",
    "stset t, fail(d=`1`)",
    "stset t, fail(d=0)",
    "stset t, enter(a=1)",
    "stset t, enter(T)",
    "stset t, id(a) enter(a)",
    "stset t, id(a) id(a)",
    "stset t, clear",
    "stset t, fail(d) robust",
    "stset t, id()",
    "stset,clear more",
    "stcox, failure(d)",
    "stcox age, enter(a)",
    "stcox, kp kp",
    "streg, dist(weibull)",
    "streg t, failure(d) dist(weibull)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

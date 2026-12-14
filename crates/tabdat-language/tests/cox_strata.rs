use tabdat_language::{Command, parse_command};

#[test]
fn strata_preserve_explicit_and_declared_designs_and_old_command_shapes() {
  for line in [
    "stcox time x, enter(a) failure(d) Strata(G) cluster(id) kp hr",
    "stcox x, strata(G) cluster(id) kp hr",
    "stcox, strata(G)",
  ] {
    let parsed = parse_command(line).unwrap();
    let value = serde_json::to_value(&parsed).unwrap();
    assert_eq!(serde_json::from_value::<Command>(value).unwrap(), parsed);
    match parsed {
      Command::Stcox { command } => {
        assert_eq!(command.strata_variable.as_deref(), Some("G"));
        assert_eq!(command.cluster_variable.as_deref(), Some("id"));
        assert_eq!(command.entry_variable.as_deref(), Some("a"));
        assert!(command.kp && command.hazard_ratios);
      }
      Command::DeclaredStcox { command } => {
        assert_eq!(command.strata_variable.as_deref(), Some("G"))
      }
      _ => panic!(),
    }
  }
  for line in ["stcox t x, failure(d)", "stcox x, robust"] {
    let c = parse_command(line).unwrap();
    let s = serde_json::to_string(&c).unwrap();
    assert!(!s.contains("strata"));
    assert_eq!(serde_json::from_str::<Command>(&s).unwrap(), c);
  }
  for bad in [
    "strata",
    "strata()",
    "strata(x y)",
    "strata(x) STRATA(y)",
    "strata=1",
    "strata(x) strata(x)",
  ] {
    for prefix in ["stcox, ", "stcox t, failure(d) "] {
      assert!(
        parse_command(&format!("{prefix}{bad}")).is_err(),
        "{prefix}{bad}"
      );
    }
  }
}

#[test]
fn numeric_matching_strata_and_cox_identifiers_are_distinct() {
  for prefix in [
    "psmatch y d score, ",
    "bootstrap y d x, model(psmatch) seed(33) ",
  ] {
    assert!(
      parse_command(&format!("{prefix}strata(4)")).is_ok(),
      "{prefix}"
    );
    assert!(
      parse_command(&format!("{prefix}strata(group)")).is_err(),
      "{prefix}"
    );
  }
  assert!(parse_command("stcox x, strata(4)").is_err());
  assert!(parse_command("stcox x, strata(group)").is_ok());
}

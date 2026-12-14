use tabdat_language::{Command, parse_command};

#[test]
fn efron_and_breslow_are_exclusive_flags_in_both_forms() {
  for prefix in ["stcox t x, failure(d) enter(a)", "stcox x, kp"] {
    let ordinary = parse_command(prefix).unwrap();
    assert_eq!(
      ordinary,
      parse_command(&format!("{prefix} Breslow")).unwrap()
    );
    assert!(!serde_json::to_string(&ordinary).unwrap().contains("efron"));
    let parsed = parse_command(&format!("{prefix} EfRoN strata(g) cluster(id) hr")).unwrap();
    assert_eq!(
      parsed,
      serde_json::from_value::<Command>(serde_json::to_value(&parsed).unwrap()).unwrap()
    );
    match parsed {
      Command::Stcox { command } => assert!(command.efron && command.hazard_ratios),
      Command::DeclaredStcox { command } => assert!(command.efron && command.hazard_ratios),
      _ => panic!(),
    }
    for option in [
      "efron efron",
      "breslow breslow",
      "Efron Breslow",
      "breslow EFRON",
      "efron(g)",
      "efron=1",
      "breslow(x)",
      "ties(efron)",
      "exactm",
    ] {
      assert!(
        parse_command(&format!("{prefix} {option}")).is_err(),
        "{prefix} {option}"
      );
    }
  }
  assert!(parse_command("streg x, dist(weibull) efron").is_err());
}

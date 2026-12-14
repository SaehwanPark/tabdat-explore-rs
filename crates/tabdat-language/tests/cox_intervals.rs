use tabdat_language::{Command, parse_command};

#[test]
fn preserve_default_wire_and_parse_entry_and_cluster_names() {
  let default = parse_command("stcox t x, failure(d)").unwrap();
  let v = serde_json::to_value(&default).unwrap();
  assert!(v["payload"]["command"].get("entry_variable").is_none());
  assert!(v["payload"]["command"].get("cluster_variable").is_none());
  assert_eq!(serde_json::from_value::<Command>(v).unwrap(), default);
  let cmd =
    parse_command("STCOX t x z, CLUSTER(`person id`) KP ENTER(`begin day`) FAILURE(d)").unwrap();
  let Command::Stcox { command } = &cmd else {
    panic!()
  };
  assert_eq!(command.entry_variable.as_deref(), Some("begin day"));
  assert_eq!(command.cluster_variable.as_deref(), Some("person id"));
  assert_eq!(command.predictors, ["x", "z"]);
  assert!(!command.robust && command.kp);
  let v = serde_json::to_value(&cmd).unwrap();
  assert_eq!(v["payload"]["command"]["cluster_variable"], "person id");
  assert_eq!(cmd, serde_json::from_value::<Command>(v).unwrap());
}

#[test]
fn martingale_is_a_single_flag_with_no_uncertainty_modifiers() {
  let parsed = parse_command("predict m, martingale").unwrap();
  assert!(
    matches!(parsed,Command::Predict{command} if command.kind==tabdat_language::PredictKind::CoxMartingale)
  );
  for extra in [
    "se",
    "interval",
    "martingale",
    "hazjump",
    "survival",
    "xb",
    "level(90)",
  ] {
    let text = format!("predict m, martingale {extra}");
    assert!(parse_command(&text).is_err(), "{text}");
  }
  assert!(parse_command("predict m, martingale(d)").is_err());
}

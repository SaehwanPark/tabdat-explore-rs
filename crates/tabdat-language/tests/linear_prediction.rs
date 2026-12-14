use tabdat_language::{Command, PredictKind, parse_command};

#[test]
fn linear_intervals_require_explicit_index_and_se_has_one_canonical_kind() {
  for opts in ["stdp", "xb se", "se xb"] {
    let Command::Predict { command } = parse_command(&format!("predict s, {opts}")).unwrap() else {
      panic!()
    };
    assert_eq!(command.kind, PredictKind::LinearIndexStandardError);
    assert!(!command.interval);
    assert_eq!(command.target_variable, "s");
  }
  for (opts, level) in [("xb interval", "95.0"), ("level(92.5) interval xb", "92.5")] {
    let Command::Predict { command } = parse_command(&format!("predict p, {opts}")).unwrap() else {
      panic!()
    };
    assert_eq!(command.kind, PredictKind::Xb);
    assert!(command.interval);
    assert_eq!(command.level, level);
  }
}

#[test]
fn interval_options_cannot_reinterpret_existing_prediction_kinds() {
  for opts in [
    "stdp stdp",
    "stdp(x)",
    "stdp xb",
    "stdp interval",
    "stdp level(90)",
    "stdp se",
    "stdp n",
    "xb se interval",
    "xb interval interval",
    "xb xb se",
    "xb se level(90)",
    "xb std",
    "xb interval outcome(1) outcome(2)",
    "xb interval level(0)",
    "xb interval level(100)",
    "xb interval level(NaN)",
    "xb interval level(80) level(90)",
    "xb interval pr",
    "xb interval residuals",
    "interval",
    "interval level(95)",
    "se",
    "residuals se",
    "pr stdp",
    "firststage se",
    "stdp saving(x)",
  ] {
    assert!(
      parse_command(&format!("predict p, {opts}")).is_err(),
      "{opts}"
    );
  }
}

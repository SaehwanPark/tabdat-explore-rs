use tabdat_language::{Capability, Command, CommandEffect, StsAction, StsCurve, parse_command};

#[test]
fn historical_graph_options_and_explicit_file_effects_are_distinct() {
  for (line, curve, ci) in [
    ("sts graph", StsCurve::Survival, false),
    ("sts graph, gwood", StsCurve::Survival, true),
    ("sts graph, cna", StsCurve::CumulativeHazard, true),
    ("sts graph, na cna by(ui)", StsCurve::CumulativeHazard, true),
    ("sts graph, by(ui)", StsCurve::Survival, false),
    ("STS GRAPH, NA BY(ui)", StsCurve::CumulativeHazard, false),
    ("sts graph, failure ci level(90)", StsCurve::Failure, true),
    (
      r#"sts graph, cumhaz ci title("Day & time") xtitle("time") ytitle("H") saving("path here.svg") noopen"#,
      StsCurve::CumulativeHazard,
      true,
    ),
  ] {
    let cmd = parse_command(line).unwrap_or_else(|e| panic!("{line} {e}"));
    assert_eq!(cmd.effects(), &[CommandEffect::Read, CommandEffect::Plot]);
    assert!(cmd.requirements().contains(&Capability::Plotting));
    assert_eq!(
      cmd.requirements().contains(&Capability::FileIo),
      line.contains("saving")
    );
    let Command::Sts { command } = &cmd else {
      panic!()
    };
    let StsAction::Graph { options } = &command.action else {
      panic!()
    };
    assert_eq!((options.curve, options.confidence), (curve, ci));
    if line.contains("saving") {
      assert_eq!(options.saving.as_deref(), Some("path here.svg"));
      assert_eq!(options.title.as_deref(), Some("Day & time"));
    }
    assert_eq!(
      cmd,
      serde_json::from_value::<Command>(serde_json::to_value(&cmd).unwrap()).unwrap()
    );
  }
}
#[test]
fn misplaced_actions_and_conflicting_band_options_fail() {
  for line in [
    "sts graph x",
    "sts graph, ci gwood",
    "sts graph, cna survival",
    "sts graph, na gwood",
    "sts graph, failure cna",
    "sts graph, level(90)",
    "sts graph, noopen",
    r#"sts graph, saving("x.svg")"#,
    "sts graph, gwood gwood",
    "sts graph, title(q)",
    r#"sts graph, title("")"#,
    "sts graph, by(a b)",
    "sts graph, gwood ci",
    "sts graph, hazard",
    "sts list, ci",
    "sts gen v=s, cna",
    r#"sts graph, saving("a.svg") noopen saving("b.svg")"#,
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

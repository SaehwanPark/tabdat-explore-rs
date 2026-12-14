use tabdat_language::{
  Capability, Command, CommandEffect, StsAction, SurvivalTestMethod::*, parse_command,
};
#[test]
fn tests_are_read_only_and_keyed_by_one_variable() {
  for (line, m, strata) in [
    ("sts test ui", Logrank, None),
    ("Sts Test ui, logrank", Logrank, None),
    ("sts test ui, WILCOXON strata(g)", Wilcoxon, Some("g")),
    ("sts test ui, strata(block) tware", Tware, Some("block")),
    ("sts test ui, peto", Peto, None),
    ("sts test ui, strata(`my group`)", Logrank, Some("my group")),
  ] {
    let cmd = parse_command(line).unwrap_or_else(|e| panic!("{line} {e}"));
    assert_eq!(cmd.effects(), &[CommandEffect::Read]);
    assert!(!cmd.requirements().contains(&Capability::Plotting));
    assert!(
      cmd
        .requirements()
        .contains(&Capability::ClassicalStatistics)
    );
    let Command::Sts { command } = &cmd else {
      panic!()
    };
    assert_eq!(command.by.as_deref(), Some("ui"));
    assert_eq!(
      command.action,
      StsAction::Test {
        method: m,
        strata: strata.map(String::from)
      }
    );
    assert_eq!(
      cmd,
      serde_json::from_value::<Command>(serde_json::to_value(&cmd).unwrap()).unwrap()
    );
  }
}
#[test]
fn reject_unsupported_or_conflicting_options() {
  for line in [
    "sts test",
    "sts test x y",
    "sts test x,",
    "sts test x, level(90)",
    "sts test x, strata(x)",
    "sts test x, strata()",
    "sts test x, strata(a b)",
    "sts test x, strata(a) strata(b)",
    "sts test x, logrank logrank",
    "sts test x, peto wilcoxon",
    "sts test x, trend",
    "sts test x, by(y)",
    "sts test x, na",
    "sts test x, ci",
    "sts test x, cox",
    "sts list, logrank",
    "sts graph, strata(g)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

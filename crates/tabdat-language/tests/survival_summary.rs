use tabdat_language::{Command, CommandEffect, parse_command};
#[test]
fn summaries_are_read_only_with_one_optional_fixed_group() {
  for line in ["stdes", "stdescribe", "STDESCRIBE"] {
    let c = parse_command(line).unwrap();
    assert_eq!(c, Command::Stdescribe);
    assert_eq!(c.name(), "stdescribe");
    assert_eq!(c.effects(), &[CommandEffect::Read]);
  }
  for (line, by) in [
    ("stsum", None),
    ("STSUM, BY(ui)", Some("ui")),
    ("stsum , by(`code key`)", Some("code key")),
  ] {
    let c = parse_command(line).unwrap_or_else(|e| panic!("{line} {e}"));
    assert_eq!(
      c,
      Command::Stsum {
        by: by.map(str::to_owned)
      }
    );
    assert_eq!(c.name(), "stsum");
    assert_eq!(c.effects(), &[CommandEffect::Read]);
    assert_eq!(
      c,
      serde_json::from_value::<Command>(serde_json::to_value(&c).unwrap()).unwrap()
    );
  }
  for line in [
    "stdes t",
    "stdescribe, weight",
    "stsum,",
    "stsum x",
    "stsum, by()",
    "stsum, by(x y)",
    "stsum, by(x) by(y)",
    "stsum, by(g) extra",
    "stsum, by(2)",
    "stsum by(g)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

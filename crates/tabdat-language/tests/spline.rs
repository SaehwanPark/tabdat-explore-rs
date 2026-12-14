use tabdat_language::{Command, CommandEffect, MAX_SPLINE_KNOTS, MksplineCommand, parse_command};

#[test]
fn restricted_basis_requires_named_inputs_and_an_ordered_numeric_knot_list() {
  let command =
    parse_command("mkspline Basis = `years of school`, cubic knots(-2.5 0 1.25E1 18)").unwrap();
  assert_eq!(command.name(), "mkspline");
  assert_eq!(
    command.effects(),
    &[CommandEffect::Read, CommandEffect::Write]
  );
  assert_eq!(
    command,
    Command::Mkspline {
      command: MksplineCommand {
        stub: "Basis".into(),
        source: "years of school".into(),
        knots: vec!["-2.5".into(), "0".into(), "1.25E1".into(), "18".into()]
      }
    }
  );
  let value = serde_json::to_value(&command).unwrap();
  assert_eq!(value["kind"], "mkspline");
  assert_eq!(serde_json::from_value::<Command>(value).unwrap(), command);
  assert!(parse_command("MKSPLINE abc=x, KNOTS(-5 -2 0 2 5) CUBIC").is_ok());
}

#[test]
fn reject_omitted_repeated_unsorted_rounded_and_extra_specs() {
  for line in [
    "mkspline",
    "mkspline x, cubic knots(0 1 2)",
    "mkspline 7 = x, cubic knots(0 1 2)",
    "mkspline `a b` = x, cubic knots(0 1 2)",
    "mkspline p == x, cubic knots(0 1 2)",
    "mkspline p = x y, cubic knots(0 1 2)",
    "mkspline p = x if ok, cubic knots(0 1 2)",
    "mkspline p = x, cubic",
    "mkspline p = x, knots(0 1 2)",
    "mkspline p = x, cubic knots(1 2)",
    "mkspline p = x, cubic knots(1 1 2)",
    "mkspline p = x, cubic knots(1 3 2)",
    "mkspline p = x, cubic knots(1 2 1e999)",
    "mkspline p = x, cubic knots(0,1,2)",
    "mkspline p = x, cubic knots(0 '1' 2)",
    "mkspline p = x, cubic cubic knots(0 1 2)",
    "mkspline p = x, cubic knots(0 1 2) knots(0 2 4)",
    "mkspline p = x, cubic knots(0 1 2) robust",
    "mkspline p = x, cubic knots(0 9007199254740992 9007199254740993)",
    "mkspline p = x, cubic knots(-1.7e308 0 1.7e308)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
  let long = (0..=MAX_SPLINE_KNOTS)
    .map(|i| i.to_string())
    .collect::<Vec<_>>()
    .join(" ");
  assert!(parse_command(&format!("mkspline a = x, cubic knots({long})")).is_err());
}

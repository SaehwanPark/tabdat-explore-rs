use tabdat_language::{Command, CommandEffect, StsAction, StsCurve, parse_command};

#[test]
fn parse_and_round_trip_source_forms_and_modern_aliases() {
  for line in [
    "sts list",
    "sts list, na",
    "STS LIST, BY(g) LEVEL(90.5) cumhaz",
    "sts list, failure by(`group name`)",
    "sts gen surv = s",
    "sts gen lbsurv = lb(s)",
    "sts gen ubsurv = ub(s)",
    "sts gen cumhaz = na",
    "sts gen haz = h",
    "sts generate risk=f, by(a)",
    "sts generate k=se(f)",
    "sts gen y = ub(na), level(80) by(g)",
    "sts gen `new var` = lb ( f )",
  ] {
    let c = parse_command(line).unwrap_or_else(|e| panic!("{line} {e}"));
    assert_eq!(c.name(), "sts");
    let Command::Sts { command } = &c else {
      panic!()
    };
    if line.to_ascii_lowercase().starts_with("sts list") {
      assert_eq!(c.effects(), &[CommandEffect::Read]);
      if line.ends_with("cumhaz") {
        assert!(matches!(
          command.action,
          StsAction::List {
            curve: StsCurve::CumulativeHazard
          }
        ));
        assert_eq!(command.checked_level().unwrap(), 90.5);
        assert_eq!(command.by.as_deref(), Some("g"));
      }
    } else {
      assert!(matches!(command.action, StsAction::Generate { .. }));
      assert_eq!(c.effects(), &[CommandEffect::Read, CommandEffect::Write]);
    }
    assert_eq!(
      c,
      serde_json::from_value::<Command>(serde_json::to_value(&c).unwrap()).unwrap()
    );
  }
}

#[test]
fn incomplete_forms_and_conflicting_options_do_not_parse() {
  for line in [
    "sts",
    "sts, list",
    "sts list,",
    "sts list other",
    "sts list, na failure",
    "sts list, cumhaz na",
    "sts list, level(0)",
    "sts list, level(100)",
    "sts list, level(80) level(70)",
    "sts list, by(g y)",
    "sts list, by()",
    "sts list, by(x) by(y)",
    "sts list, adjustfor(x)",
    "sts list, failure failure",
    "sts generate",
    "sts gen x s",
    "sts gen = s",
    "sts gen x =",
    "sts gen x = s, na",
    "sts gen x = lb(h)",
    "sts gen x = se(na) if ok",
    "sts gen x = x",
    "sts gen x = s, level(`99`)",
    "sts gen x = ub(na, g)",
    "sts gen x = se(lb(s))",
    "sts gen x == h",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

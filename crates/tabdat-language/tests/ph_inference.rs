use tabdat_language::{Command, parse_command};

#[test]
fn ratio_suffix_is_case_insensitive_and_only_follows_an_expression() {
  for spec in [
    "ui + 0.5 * rr_ui + 0.1 * dr_ui",
    "x - z",
    "`x,hr`",
    "(x + y) * 3",
  ] {
    let ordinary = parse_command(&format!("lincom {spec}")).unwrap();
    assert!(
      !serde_json::to_string(&ordinary)
        .unwrap()
        .contains("hazard_ratio")
    );
    let parsed = parse_command(&format!("lincom {spec}, HR")).unwrap();
    let Command::Lincom { mut command } = parsed.clone() else {
      panic!()
    };
    assert!(command.hazard_ratio);
    command.hazard_ratio = false;
    assert_eq!(ordinary, Command::Lincom { command });
    assert_eq!(
      parsed,
      serde_json::from_value::<Command>(serde_json::to_value(&parsed).unwrap()).unwrap()
    );
  }
  for bad in [
    "lincom ,hr",
    "lincom x,hr hr",
    "lincom x, hr nohr",
    "lincom x,hr(y)",
    "lincom x, hr, robust",
    "lincom x, robust",
    "lincom x, hr if z",
  ] {
    assert!(parse_command(bad).is_err(), "{bad}");
  }
}

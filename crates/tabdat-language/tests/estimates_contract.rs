use tabdat_language::{Command, EstimatesCommand, parse_command};

#[test]
fn explicit_report_requests_parse_and_roundtrip() {
  for (text, request) in [
    ("estimates store M1", EstimatesCommand::Store("M1".into())),
    (
      "ESTIMATES TABLE M1 m1",
      EstimatesCommand::Table(vec!["M1".into(), "m1".into()]),
    ),
    (
      "estimates table M1 m1, CRITERIA",
      EstimatesCommand::TableCriteria(vec!["M1".into(), "m1".into()]),
    ),
    (
      "estimates drop M1 m1",
      EstimatesCommand::Drop(vec!["M1".into(), "m1".into()]),
    ),
  ] {
    let command = parse_command(text).unwrap();
    assert_eq!(command, Command::Estimates { command: request });
    assert_eq!(
      serde_json::from_str::<Command>(&serde_json::to_string(&command).unwrap()).unwrap(),
      command
    );
    assert!(command.requirements().is_empty());
  }
}

#[test]
fn gaussian_gee_report_covariance_is_explicit_and_roundtrips() {
  use tabdat_domain::{CommandEffect, GaussianGeeReportCovariance as C};
  for (text, covariance) in [
    ("estimates store pa, covariance(working)", C::Working),
    ("ESTIMATES STORE pa,COVARIANCE(SANDWICH)", C::Sandwich),
  ] {
    let command = parse_command(text).unwrap();
    assert_eq!(
      command,
      Command::Estimates {
        command: EstimatesCommand::StoreGaussianGee {
          name: "pa".into(),
          covariance
        }
      }
    );
    assert_eq!(
      serde_json::from_str::<Command>(&serde_json::to_string(&command).unwrap()).unwrap(),
      command
    );
    assert!(command.requirements().is_empty());
    assert_eq!(command.effects(), &[CommandEffect::Control]);
  }
}

#[test]
fn invalid_implicit_and_unsupported_requests_do_not_parse() {
  for text in [
    "estimates",
    "estimates store",
    "estimates store a b",
    "estimates table",
    "estimates table a a",
    "estimates drop",
    "estimates drop a a",
    "estimates table *",
    "estimates store 1name",
    "estimates store Δ",
    "estimates store \"quoted\"",
    "estimates store a, replace",
    "estimates table a, criteria criteria",
    "estimates table a, criteria, criteria",
    "estimates table a, criteria()",
    "estimates table a a, criteria",
    "estimates table a b c d e f g h i, criteria",
    "estimates drop a, criteria",
    "estimates store a, criteria",
    "estimates store a, covariance(robust)",
    "estimates store a, covariance()",
    "estimates store a, covariance(working) covariance(sandwich)",
    "estimates store a, covariance(working), covariance(working)",
    "estimates store a b, covariance(working)",
    "estimates table a, covariance(working)",
    "estimates drop a, covariance(working)",
    "estimates store 1bad, covariance(sandwich)",
    "estimates restore a",
    "estimates table a, b",
    "estimates table a b c d e f g h i",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
}

#[test]
fn into_preserves_explicit_report_and_target_case_and_requires_data_access() {
  use tabdat_domain::{Capability, CommandEffect};
  let command = parse_command("ESTIMATES TABLE M1 m1, InTo(결과_1)").unwrap();
  assert_eq!(
    command,
    Command::Estimates {
      command: EstimatesCommand::TableInto {
        reports: vec!["M1".into(), "m1".into()],
        table_name: "결과_1".into(),
      }
    }
  );
  assert_eq!(
    command.effects(),
    &[CommandEffect::Read, CommandEffect::Write]
  );
  assert_eq!(command.requirements(), vec![Capability::Data]);
  assert_eq!(
    serde_json::from_value::<Command>(serde_json::to_value(&command).unwrap()).unwrap(),
    command
  );
  for target in [
    "active",
    "AcTiVe",
    "__TABDAT_X",
    "",
    "2x",
    "a b",
    "a, b",
    "a) into(b",
    "x.csv",
    "x)",
  ] {
    assert!(
      parse_command(&format!("estimates table m, into({target})")).is_err(),
      "{target}"
    );
    assert!(
      EstimatesCommand::TableInto {
        reports: vec!["m".into()],
        table_name: target.into()
      }
      .validate()
      .is_err()
    );
  }
  for invalid in [
    "store a, into(b)",
    "drop a, into(b)",
    "table a, criteria into(b)",
    "table a, into(b) criteria",
    "table a, into(b),into(c)",
    "table a a, into(q)",
    "table a b c d e f g h i, into(q)",
    "table, into(q)",
    "table a, into(q",
    "table a, into",
    "table a, into(q) trailing",
    "table a, xxx(q)",
  ] {
    assert!(
      parse_command(&format!("estimates {invalid}")).is_err(),
      "{invalid}"
    );
  }
}

use tabdat_language::{
  Command, CommandEffect, EstatCommand, EstatSubcommand, HetMethod, parse_command,
};

#[test]
fn hettest_has_two_spellings_and_mutually_exclusive_references() {
  for (options, rhs, method) in [
    ("", false, HetMethod::Normal),
    (", rhs", true, HetMethod::Normal),
    (", iid", false, HetMethod::Iid),
    (", fstat rhs", true, HetMethod::Fstat),
  ] {
    let cmd = parse_command(&format!("HETTEST{options}")).unwrap();
    assert_eq!(cmd.effects(), &[CommandEffect::Read]);
    assert_eq!(cmd, Command::HetTest { rhs, method });
    assert_eq!(
      parse_command(&format!("estat hettest{options}")).unwrap(),
      Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::HetTest { rhs, method }
        }
      }
    );
  }
  for prefix in ["hettest", "estat hettest"] {
    for tail in [
      " x",
      " if x == 1",
      ",",
      ", robust",
      ", rhs rhs",
      ", iid fstat",
      ", iid iid",
      ", fstat(1)",
      ", rhs(x)",
      " = x",
    ] {
      let text = format!("{prefix}{tail}");
      assert!(parse_command(&text).is_err(), "{text}");
    }
  }
}

#[test]
fn sktest_has_one_marginal_read_per_distinct_variable() {
  let cmd = parse_command("sktest `log outcome` e if useme, noadjust").unwrap();
  assert_eq!(cmd.effects(), &[CommandEffect::Read]);
  let Command::SkTest {
    variables,
    condition,
    adjust,
  } = cmd
  else {
    panic!()
  };
  assert_eq!(variables, ["log outcome", "e"]);
  assert!(condition.is_some() && !adjust);
  assert!(matches!(
    parse_command("sktest y").unwrap(),
    Command::SkTest {
      condition: None,
      adjust: true,
      ..
    }
  ));
  for text in [
    "sktest",
    "sktest x x",
    "sktest x if",
    "sktest x,",
    "sktest x, noadjust noadjust",
    "sktest x, noadjust(1)",
    "sktest x, weights(w)",
    "sktest y=x",
  ] {
    assert!(parse_command(text).is_err(), "{text}");
  }
  let xs = (0..65)
    .map(|i| format!("v{i}"))
    .collect::<Vec<_>>()
    .join(" ");
  assert!(parse_command(&format!("sktest {xs}")).is_err());
}

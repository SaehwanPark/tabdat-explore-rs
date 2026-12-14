use tabdat_domain::{Capability, Command, CommandEffect, EstatCommand, EstatSubcommand};
use tabdat_language::parse_command;

#[test]
fn gmm_comparison_distinguishes_read_and_named_output() {
  for (text, name) in [
    ("estat gmmcompare", None),
    ("ESTAT GmmCompare, Into(Gmm_2)", Some("Gmm_2")),
    ("estat gmmcompare, into(비교)", Some("비교")),
  ] {
    let command = parse_command(text).unwrap();
    assert_eq!(
      command,
      Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::GmmCompare {
            table_name: name.map(str::to_owned),
          },
        },
      }
    );
    assert_eq!(command.requirements(), [Capability::Data]);
    let effects: &[CommandEffect] = if name.is_some() {
      &[CommandEffect::Read, CommandEffect::Write]
    } else {
      &[CommandEffect::Read]
    };
    assert_eq!(command.effects(), effects);
    let wire = serde_json::to_string(&command).unwrap();
    assert_eq!(serde_json::from_str::<Command>(&wire).unwrap(), command);
  }
}

#[test]
fn gmm_comparison_rejects_malformed_or_ambiguous_targets() {
  for tail in [
    " extra",
    " if x",
    ",",
    ", into",
    ", into()",
    ", into(0)",
    ", into(a b)",
    ", into(a) into(b)",
    ", into(a), into(b)",
    ", into(Active)",
    ", into(__TABDAT_bad)",
    ", into(x.csv)",
    ", into(x) overwrite",
    ", using(x)",
    ", into(x",
    ", into('x')",
    ", into(x))",
    ", robust",
    ", into(x),",
  ] {
    assert!(
      parse_command(&format!("estat gmmcompare{tail}")).is_err(),
      "{tail}"
    );
  }
  assert!(parse_command("estat overid, into(q)").is_err());
}

use tabdat_language::{Command, EivLogitCommand, parse_command};

#[test]
fn eivlogit_requires_explicit_uniform_prior_and_known_error() {
  for (line, ratio, robust) in [
    ("eivlogit y w, uniform01 ratio(0)", "0", false),
    ("eivlogit y w, ratio(1.25) robust uniform01", "1.25", true),
    ("EIVLOGIT y w, UNIFORM01 RATIO(0.000001)", "0.000001", false),
    ("eivlogit y w, uniform01 ratio(100)", "100", false),
  ] {
    assert_eq!(
      parse_command(line).unwrap(),
      Command::EivLogit {
        command: EivLogitCommand {
          outcome: "y".into(),
          proxy: "w".into(),
          ratio: ratio.into(),
          robust
        }
      }
    );
  }
}

#[test]
fn eivlogit_rejects_incompatible_designs_and_unbounded_options() {
  for line in [
    "eivlogit",
    "eivlogit y w",
    "eivlogit y, uniform01 ratio(1)",
    "eivlogit y w x, uniform01 ratio(1)",
    "eivlogit y y, uniform01 ratio(1)",
    "eivlogit y w if id>2, uniform01 ratio(1)",
    "eivlogit y w, ratio(1)",
    "eivlogit y w, uniform01",
    "eivlogit y w, uniform01 ratio(0.0000001)",
    "eivlogit y w, uniform01 ratio(101)",
    "eivlogit y w, uniform01 ratio(-1)",
    "eivlogit y w, uniform01 ratio(1e500)",
    "eivlogit y w, uniform01 ratio(1e-999)",
    "eivlogit y w, uniform01 ratio(-1e-999)",
    "eivlogit y w, uniform01 ratio(1) ratio(4)",
    "eivlogit y w, uniform01 ratio(1) uniform01",
    "eivlogit y w, uniform01 ratio(1) robust robust",
    "eivlogit y w, uniform01 ratio(1) robust(0)",
    "eivlogit y w, uniform01 ratio(1) cluster(id)",
    "eivlogit y w, uniform01 ratio(1) noconstant",
    "eivlogit y w, normal ratio(1)",
    "eivlogit y w, uniform01(2) ratio(1)",
  ] {
    assert!(parse_command(line).is_err(), "{line}");
  }
}

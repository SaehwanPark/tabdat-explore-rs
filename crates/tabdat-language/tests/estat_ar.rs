use tabdat_language::{Command, EstatCommand, EstatSubcommand, parse_command};

#[test]
fn ar_preserves_finite_null_values_in_order() {
  for (input, values) in [
    ("estat ar, null(1.7 -0.6)", vec!["1.7", "-0.6"]),
    ("estat AR, null(0)", vec!["0"]),
    ("estat ar, null(1e-3)", vec!["1e-3"]),
  ] {
    assert_eq!(
      parse_command(input).unwrap(),
      Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::AndersonRubin {
            null_values: values.into_iter().map(String::from).collect(),
          }
        },
      }
    );
  }
}

#[test]
fn scalar_confidence_sets_require_explicit_ci_and_a_valid_optional_level() {
  for (input, level) in [
    ("estat ar, ci", "95"),
    ("estat ar, ci level(90)", "90"),
    ("estat ar, level(99) ci", "99"),
  ] {
    assert_eq!(
      parse_command(input).unwrap(),
      Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::AndersonRubinConfidenceSet {
            level: level.into()
          }
        },
      }
    );
  }
  for input in [
    "estat ar, level(95)",
    "estat ar, ci ci",
    "estat ar, ci(true)",
    "estat ar, ci null(0)",
    "estat ar, ci robust",
    "estat ar, ci level(100)",
    "estat ar, ci level(0)",
    "estat ar, ci level(NaN)",
    "estat ar, ci level(1e999)",
    "estat ar, ci level(90) level(95)",
    "estat ar, ci level(95) if x > 0",
  ] {
    assert!(parse_command(input).is_err(), "accepted {input}");
  }
}

#[test]
fn projected_confidence_sets_name_one_endogenous_coefficient() {
  for (input, coefficient, level) in [
    ("estat ar, ci coefficient(grade76)", "grade76", "95"),
    (
      "estat ar, level(90) ci coefficient(grade76)",
      "grade76",
      "90",
    ),
  ] {
    assert_eq!(
      parse_command(input).unwrap(),
      Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::AndersonRubinProjectedConfidenceSet {
            coefficient: coefficient.into(),
            level: level.into(),
          }
        },
      }
    );
  }
  for input in [
    "estat ar, coefficient(grade76)",
    "estat ar, ci coefficient()",
    "estat ar, ci coefficient(grade76 exp76)",
    "estat ar, ci coefficient(grade76) coefficient(exp76)",
    "estat ar, ci coefficient(grade76) null(0)",
  ] {
    assert!(parse_command(input).is_err(), "accepted {input}");
  }
}

#[test]
fn ar_requires_one_numeric_null_and_rejects_unimplemented_options() {
  for input in [
    "estat ar",
    "estat ar, null",
    "estat ar, null()",
    "estat ar, null(x)",
    "estat ar, null(NaN)",
    "estat ar, null(1e999)",
    "estat ar, null(0) null(1)",
    "estat ar, null(0) robust",
    "estat ar, null(0) level(95)",
    "estat ar, null(0) if x > 0",
    "estat ar x, null(0)",
    "estat ar, null(\"0\")",
  ] {
    assert!(parse_command(input).is_err(), "accepted {input}");
  }
}

#[test]
fn subset_ar_pairs_named_coefficients_and_null_values_and_inverts_one_name() {
  let expected = Command::Estat {
    command: EstatCommand {
      subcommand: EstatSubcommand::SubsetAndersonRubin {
        coefficients: vec!["x2".into(), "x1".into()],
        null_values: vec!["1".into(), "-0.25".into()],
      },
    },
  };
  assert_eq!(
    parse_command("estat ar, subset(x2 x1) null(1 -0.25)").unwrap(),
    expected
  );
  assert_eq!(
    parse_command("estat ar, null(1 -0.25) subset(x2 x1)").unwrap(),
    expected
  );
  for (text, level) in [
    ("estat ar, subset(x1) ci", "95"),
    ("estat ar, ci level(90) subset(x1)", "90"),
  ] {
    assert_eq!(
      parse_command(text).unwrap(),
      Command::Estat {
        command: EstatCommand {
          subcommand: EstatSubcommand::SubsetAndersonRubinConfidenceSet {
            coefficient: "x1".into(),
            level: level.into()
          }
        }
      }
    );
  }
  for options in [
    "subset(x1)",
    "subset() null(1)",
    "subset(x1) null(0 1)",
    "subset(x2 x1) null(0)",
    "subset(x1 x2) ci",
    "subset(x1) ci coefficient(x2)",
    "subset(x1) null(0) ci",
    "subset(x1) null(1e999)",
    "subset(x1 x1) null(0 1)",
    "subset(x1) ci level(100)",
    "ci subset(x1) subset(x2)",
    "subset(x1) null(0) robust",
  ] {
    assert!(
      parse_command(&format!("estat ar, {options}")).is_err(),
      "{options}"
    );
  }
}

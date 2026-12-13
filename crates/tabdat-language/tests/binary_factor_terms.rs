use tabdat_domain::Command;
use tabdat_language::parse_command;

#[test]
fn logit_and_probit_accept_the_bounded_factor_main_effect_syntax() {
  match parse_command("logit y x i.region ib(West).district, robust").unwrap() {
    Command::Logit { command } => {
      assert_eq!(command.predictors, ["x", "i.region", "ib(West).district"]);
      assert!(command.robust);
      assert!(command.include_intercept);
    }
    other => panic!("expected logit, got {other:?}"),
  }

  match parse_command("probit y ib(0).group x, noconstant").unwrap() {
    Command::Probit { command } => {
      assert_eq!(command.predictors, ["ib(0).group", "x"]);
      assert!(!command.include_intercept);
    }
    other => panic!("expected probit, got {other:?}"),
  }
}

#[test]
fn regression_and_binary_models_accept_typed_continuous_interaction_terms() {
  for input in [
    "regress y c.x#c.z x",
    "logit y c.x#c.z x",
    "probit y C.x#C.z c.x",
  ] {
    let command = parse_command(input).unwrap();
    let predictors = match command {
      Command::Regress { command } => command.predictors,
      Command::Logit { command } => command.predictors,
      Command::Probit { command } => command.predictors,
      other => panic!("expected a supported interaction fit, got {other:?}"),
    };
    assert_eq!(
      predictors,
      [
        input.split_whitespace().nth(2).unwrap(),
        input.split_whitespace().nth(3).unwrap()
      ]
    );
  }

  assert!(parse_command("regress y c.x#z").is_err());
  assert!(parse_command("logit y x#c.z").is_err());
}

#[test]
fn typed_two_way_interactions_are_limited_to_linear_and_binary_models() {
  assert!(parse_command("poisson y i.region").is_err());
  assert!(parse_command("nbreg y i.region").is_err());
  for term in [
    "i.region#i.year",
    "ib(North East).region##c.x",
    "c.x##ib(1).year",
    "c.x##c.z",
  ] {
    let Command::Logit { command } = parse_command(&format!("logit y {term}, robust")).unwrap()
    else {
      panic!("expected logit")
    };
    assert_eq!(command.predictors, [term]);
    assert!(command.robust);
  }
  for term in [
    "i.x##z",
    "i.x#i.y#i.z",
    "c.x###c.z",
    "i.x##",
    "i.x#ib().region",
  ] {
    assert!(
      parse_command(&format!("probit y {term}")).is_err(),
      "{term}"
    );
  }
}
